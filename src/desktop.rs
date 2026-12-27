use crate::{Rendered, parse, rules};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::mpsc};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
enum Request {
    Suggest {
        request: SuggestionRequest,
    },
    Init,
    Draft {
        ticket: u64,
        input: Box<crate::workflow::Input>,
        id: String,
        page: u64,
    },
    Pack,
    Exit,
    Open {
        #[serde(default)]
        hangul: bool,
    },
    Sample {
        ticket: u64,
        rule: Value,
        text: String,
    },
    Register {
        rule: Value,
        save: bool,
    },
    Save {
        rev: u64,
    },
    Markdown {
        text: String,
    },
    Preview {
        #[serde(default)]
        choice: crate::workflow::advice::Choice,
        #[serde(default)]
        overrides: crate::matching::Overrides,
        rev: u64,
        #[serde(default)]
        page: u64,
        displayed: Option<u64>,
        id: String,
        text: String,
    },
    Page {
        rev: u64,
        page: u64,
    },
}
enum Message {
    Dropped(Vec<PathBuf>),
    QuitRequested,
    Input(Request),
    Output(Value),
}
#[derive(Default)]
struct PreviewOptions {
    choice: crate::workflow::advice::Choice,
    overrides: crate::matching::Overrides,
}
enum Work {
    Import(PathBuf),
    Draft(u64, Box<crate::workflow::Input>, crate::markdown::Rule, u64),
    Sample(u64, Value, String),
    Render(
        u64,
        u64,
        Option<u64>,
        crate::markdown::Rule,
        String,
        PreviewOptions,
    ),
    Page(u64, u64),
    Save(u64, PathBuf),
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn menu(window: &tao::window::Window) -> Result<muda::Menu> {
    use muda::{Menu, Submenu};
    let m = Menu::new();
    #[cfg(target_os = "macos")]
    {
        use muda::PredefinedMenuItem as Item;
        let app = Submenu::new("문서로", true);
        // NSApplication.terminate bypasses the editor's unsaved-document check.
        use muda::accelerator::{Accelerator, CMD_OR_CTRL, Code};
        app.append(&muda::MenuItem::with_id(
            "quit",
            "문서로 종료",
            true,
            Some(Accelerator::new(CMD_OR_CTRL, Code::KeyQ)),
        ))?;
        let edit = Submenu::new("편집", true);
        edit.append_items(&[
            &Item::undo(Some("실행 취소")),
            &Item::redo(Some("다시 실행")),
            &Item::separator(),
            &Item::cut(Some("오려두기")),
            &Item::copy(Some("복사하기")),
            &Item::paste(Some("붙여넣기")),
            &Item::select_all(Some("전체 선택")),
        ])?;
        m.append_items(&[&app, &edit])?;
    }
    // Real OS menus keep secondary actions off the main command bar.
    for (name, actions) in [
        (
            "파일",
            &[
                ("clear", "새 문서"),
                ("open", "파일 열기…"),
                ("extract", "한글 → Markdown…"),
                ("md", "원고 MD 저장…"),
                ("save", "HWPX 저장…"),
            ][..],
        ),
        (
            "서식",
            &[
                ("gallery", "서식 갤러리…"),
                ("quickOpen", "간편 작성…"),
                ("design", "서식 만들기…"),
                ("pack", "서식 불러오기…"),
                ("library", "수집 현황…"),
            ][..],
        ),
        (
            "보기",
            &[
                ("guide", "서식 정보 및 권장 항목…"),
                ("minus", "축소"),
                ("plus", "확대"),
                ("zoom", "창 너비에 맞춤"),
            ][..],
        ),
    ] {
        let submenu = Submenu::new(name, true);
        for &(id, label) in actions {
            submenu.append(&muda::MenuItem::with_id(id, label, true, None))?;
        }
        #[cfg(target_os = "windows")]
        if name == "파일" {
            submenu.append(&muda::PredefinedMenuItem::separator())?;
            submenu.append(&muda::MenuItem::with_id("quit", "종료", true, None))?;
        }
        m.append(&submenu)?;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = window;
        m.init_for_nsapp();
    }
    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowExtWindows;
        // The event loop owns this HWND and keeps the menu alive until exit.
        unsafe {
            m.init_for_hwnd(window.hwnd())?;
        }
    }
    Ok(m)
}

struct CachedPreview {
    rev: u64,
    file: Rendered,
    page: u64,
    svg: Vec<u8>,
}

// Classify only headings and the filename. Examples in code blocks or body
// references to other notices must not change a document's style.
fn suggest(text: &str, name: &str) -> &'static str {
    use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
    let mut title = String::new();
    let mut headings = String::new();
    let mut level = None;
    for e in Parser::new(text.trim_start_matches('\u{feff}')) {
        match e {
            Event::Start(Tag::Heading { level: l, .. }) => level = Some(l),
            Event::End(TagEnd::Heading(_)) => {
                level = None;
                headings.push('\n');
            }
            Event::Text(s) | Event::Code(s) if level.is_some() => {
                let dest = if level == Some(HeadingLevel::H1) {
                    &mut title
                } else {
                    &mut headings
                };
                dest.extend(s.chars().filter(|c| !c.is_whitespace()));
            }
            _ => {}
        }
        if title.len() + headings.len() > 32_000 {
            break;
        }
    }
    if title.is_empty() {
        title = name.split_whitespace().collect()
    }
    let has = |s: &str| title.contains(s);
    let section = |s: &str| headings.contains(s);
    match () {
        _ if has("입법예고") || has("행정예고") || section("개정이유") && section("의견제출") => {
            "mcst-law"
        }
        _ if has("포상") || section("추천대상") => "mcst-award",
        _ if has("채용") && has("공고") || section("응시자격") || section("원서접수") => {
            "mcst-job"
        }
        _ if has("입찰") => "notice",
        _ if has("교육") && has("결과") => "gov-education",
        _ if has("교육") && has("터널") => "ex-tunnel",
        _ if has("교육") || section("교육개요") => "ex-training",
        _ if has("점검") || section("점검개요") => "ex-safety",
        _ if has("참여기업") => "mss-recruit",
        _ if has("지원사업") || section("지원대상") && section("지원내용") => {
            "mss-support"
        }
        _ if has("공모") => "mcst-call",
        _ if has("공고") || section("공고내용") => "notice",
        _ if has("시행계획") || section("성과지표") => "gov-action",
        _ if has("추진계획") || section("추진절차") => "ex-plan",
        _ => "report",
    }
}

fn read_source(path: PathBuf) -> Result<Value> {
    ensure!(path.is_file(), "파일 한 개를 선택하세요.");
    let extension = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let imported = matches!(extension.as_str(), "hwp" | "hwpx");
    let (path, text, warnings) = if imported {
        let md = crate::import::read(&path)?;
        (path.with_extension("md"), md.text, md.warnings)
    } else {
        ensure!(
            matches!(extension.as_str(), "md" | "markdown" | "txt"),
            "MD, Markdown, TXT, HWP, HWPX 파일만 열 수 있습니다."
        );
        ensure!(
            fs::metadata(&path)?.len() <= 2_000_000,
            "입력 파일은 2 MB 이하여야 합니다."
        );
        let text = fs::read_to_string(&path).context("UTF-8 텍스트 파일을 선택하세요.")?;
        ensure!(!text.contains('\0'), "텍스트 파일의 인코딩을 확인하세요.");
        (path, text, vec![])
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let style = suggest(&text, &name);
    Ok(
        json!({"type":"opened","imported":imported,"name":name,"text":text,"warnings":warnings,"style":style}),
    )
}

fn process(work: Work, cache: &mut Option<CachedPreview>) -> Result<Value> {
    match work {
        Work::Draft(ticket, input, rule, page) => {
            let make = || -> Result<Value> {
                let draft = crate::workflow::assemble(&input)?;
                let doc = parse(&draft.text, &rule)?;
                let (file, svg) = Rendered::compose(&doc, &rule, Some(page))?;
                Ok(
                    json!({"type":"draft","ticket":ticket,"id":rule.id,"draft":draft,"svg":STANDARD.encode(svg),"pages":file.pages,"page":page.min(file.pages.saturating_sub(1))}),
                )
            };
            Ok(make().unwrap_or_else(
                |e| json!({"type":"draft","ticket":ticket,"error":format!("{e:#}")}),
            ))
        }
        Work::Import(path) => Ok(read_source(path)
            .unwrap_or_else(|e| json!({"type":"openError","text":format!("{e:#}")}))),
        Work::Sample(ticket, raw, text) => {
            let preview = || -> Result<String> {
                let r = crate::markdown::read_pack(&json!([raw]).to_string())?.remove(0);
                let doc = parse(&text, &r)?;
                Ok(STANDARD.encode(Rendered::compose(&doc, &r, Some(0))?.1))
            };
            Ok(match preview() {
                Ok(svg) => json!({"type":"sample","ticket":ticket,"svg":svg}),
                Err(e) => json!({"type":"sample","ticket":ticket,"error":format!("{e:#}")}),
            })
        }
        Work::Render(rev, page, displayed, rule, text, options) => {
            let previous = cache.take();
            let mapping = rule
                .origin
                .as_ref()
                .map(|_| crate::matching::analyze(&text, &rule, &options.overrides))
                .transpose()?;
            let doc = parse(mapping.as_ref().map_or(&text, |m| &m.text), &rule)?;
            let (file, svg) = match Rendered::compose(&doc, &rule, Some(page)) {
                Ok(out) => out,
                Err(e) if mapping.is_some() => {
                    return Ok(
                        json!({"type":"error","rev":rev,"text":format!("{e:#}"),"mapping":mapping}),
                    );
                }
                Err(e) => return Err(e),
            };
            let page = page.min(file.pages.saturating_sub(1));
            // A response that the editor discarded cannot be used as a base.
            // Compare bytes rather than relying on a content hash.
            let unchanged = previous.as_ref().is_some_and(|prior| {
                displayed == Some(prior.rev) && prior.page == page && prior.svg == svg
            });
            let mut result = json!({"type":"preview","rev":rev,"page":page,"pages":file.pages,"unchanged":unchanged,"missing":doc.missing,"tables":doc.table_count(&rule),"warnings":doc.warnings});
            if let Some(mapping) = mapping {
                result["mapping"] = serde_json::to_value(mapping)?;
            } else {
                result["review"] = serde_json::to_value(crate::workflow::advice::analyze(
                    &text,
                    &rule,
                    &options.choice,
                ))?;
            }
            if !unchanged {
                result["svg"] = Value::String(STANDARD.encode(&svg));
            }
            *cache = Some(CachedPreview {
                rev,
                file,
                page,
                svg,
            });
            Ok(result)
        }
        Work::Page(rev, page) => {
            let current = cache
                .as_mut()
                .filter(|item| item.rev == rev)
                .context("미리보기를 새로 고치세요.")?;
            if current.page != page {
                current.svg = current.file.preview(page)?;
                current.page = page;
            }
            Ok(json!({"type":"page","rev":rev,"page":page,"svg":STANDARD.encode(&current.svg)}))
        }
        Work::Save(rev, path) => {
            let current = cache
                .as_ref()
                .filter(|item| item.rev == rev)
                .context("미리보기 갱신이 필요합니다.")?;
            current.file.save(&path)?;
            Ok(json!({"type":"saved","path":path,"rev":rev}))
        }
    }
}

#[derive(Deserialize)]
struct SuggestionRequest {
    ticket: u64,
    text: String,
    #[serde(default)]
    edits: std::collections::BTreeMap<String, crate::matching::Overrides>,
}

// Use the normal HWPX renderer with a disposable cache. A candidate must
// never replace the revision the user can save or page through.
fn suggestions(req: &SuggestionRequest, mut obsolete: impl FnMut() -> bool) -> Option<Value> {
    let mut items = Vec::new();
    if req.text.len() <= 2_000_000 {
        for pick in crate::matching::recommend::rank(&req.text)
            .into_iter()
            .take(6)
        {
            if obsolete() {
                return None;
            }
            let options = PreviewOptions {
                overrides: req.edits.get(pick.id).cloned().unwrap_or_default(),
                ..Default::default()
            };
            let work = Work::Render(0, 0, None, pick.rule.clone(), req.text.clone(), options);
            let Ok(mut result) = process(work, &mut None) else {
                continue;
            };
            if result["type"] != "preview" {
                continue;
            }
            let svg = result["svg"].take();
            items.push(json!({"id":pick.id,"reasons":pick.reasons,"pages":result["pages"],"filled":result["mapping"]["filled"],"svg":svg}));
            if items.len() == 3 {
                break;
            }
        }
    }
    Some(json!({"type":"suggestions","ticket":req.ticket,"items":items}))
}

fn handle(
    req: Request,
    tx: &mpsc::Sender<Work>,
    rec_tx: &mpsc::Sender<SuggestionRequest>,
    current: &mut Vec<crate::markdown::Rule>,
) -> Result<Value> {
    match req {
        Request::Suggest { request } => rec_tx.send(request)?,
        Request::Init => {
            return Ok(
                json!({"type":"init","workflows":crate::workflow::catalog(),"language":crate::catalog::unpack::<Value>(include_bytes!(concat!(env!("OUT_DIR"),"/language.deflate")))?,"rules":current,"road":crate::catalog::unpack::<Value>(include_bytes!(concat!(env!("OUT_DIR"),"/road.deflate")))?,"catalog":crate::catalog::unpack::<Value>(include_bytes!(concat!(env!("OUT_DIR"),"/summary.deflate")))?}),
            );
        }
        Request::Exit => return Ok(Value::Null),
        Request::Draft {
            ticket,
            input,
            id,
            page,
        } => {
            let Some(rule) = current.iter().find(|r| r.id == id && r.origin.is_none()) else {
                return Ok(
                    json!({"type":"draft","ticket":ticket,"error":"일반 문서용 서식을 선택하세요."}),
                );
            };
            tx.send(Work::Draft(ticket, input, rule.clone(), page))?;
        }
        Request::Pack => {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("서식 목록", &["json"])
                .pick_file()
            {
                ensure!(
                    fs::metadata(&path)?.len() <= 1_000_000,
                    "서식 목록은 1 MB 이하여야 합니다."
                );
                let pack = crate::markdown::read_pack(&fs::read_to_string(path)?)?;
                ensure!(
                    pack.iter()
                        .all(|r| r.origin.is_none() && !r.id.starts_with("form-")),
                    "내장 원본 서식은 외부 목록으로 대체할 수 없습니다."
                );
                let first = pack[0].id.clone();
                let merged = &mut *current;
                merged.retain(|r| !pack.iter().any(|p| p.id == r.id));
                merged.extend(pack);

                return Ok(json!({"type":"pack","rules":current,"id":first}));
            }
        }
        Request::Sample { ticket, rule, text } => tx.send(Work::Sample(ticket, rule, text))?,
        Request::Register { rule, save } => {
            let pack = crate::markdown::read_pack(&json!([rule]).to_string())?;
            let r = &pack[0];
            ensure!(
                r.origin.is_none() && !r.id.starts_with("form-"),
                "예약된 원본 ID입니다."
            );
            parse(&r.starter, r)?;
            ensure!(
                !current.iter().any(|item| item.id == r.id),
                "이미 등록된 서식 ID입니다."
            );
            if save {
                use std::io::Write;
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("서식 목록", &["json"])
                    .set_file_name("나의서식.json")
                    .save_file()
                else {
                    return Ok(Value::Null);
                };
                ensure!(
                    path.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("json")),
                    ".json 이름으로 저장하세요."
                );
                let mut f = tempfile::NamedTempFile::new_in(path.parent().context("폴더 없음")?)?;
                f.write_all(serde_json::to_string_pretty(&pack)?.as_bytes())?;
                f.persist_noclobber(&path)
                    .context("새 파일 이름을 선택하세요.")?;
            }
            current.push(r.clone());
            return Ok(json!({"type":"registered","rules":current,"id":r.id,"saved":save}));
        }
        Request::Open { hangul } => {
            let dialog = rfd::FileDialog::new();
            let dialog = if hangul {
                dialog.add_filter("한글 문서", &["hwpx", "hwp"])
            } else {
                dialog.add_filter(
                    "원고 및 한글 문서",
                    &["md", "markdown", "txt", "hwpx", "hwp"],
                )
            };
            if let Some(path) = dialog.pick_file() {
                tx.send(Work::Import(path))?;
                return Ok(json!({"type":"reading"}));
            }
        }
        Request::Save { rev } => {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("한글 문서", &["hwpx"])
                .set_file_name("공문서.hwpx")
                .save_file()
            {
                tx.send(Work::Save(rev, path))?;
            }
        }
        Request::Markdown { text } => {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Markdown", &["md"])
                .set_file_name("원고.md")
                .save_file()
            {
                crate::import::save_md(&path, &text)?;
                return Ok(json!({"type":"saved","path":path,"markdown":true,"text":text}));
            }
        }
        Request::Preview {
            choice,
            overrides,
            rev,
            page,
            displayed,
            id,
            text,
        } => {
            let rule = current
                .iter()
                .find(|r| r.id == id)
                .context("서식을 확인하세요.")?;
            tx.send(Work::Render(
                rev,
                page,
                displayed,
                rule.clone(),
                text,
                PreviewOptions { choice, overrides },
            ))?
        }
        Request::Page { rev, page } => tx.send(Work::Page(rev, page))?,
    }
    Ok(Value::Null)
}

pub fn run() -> Result<()> {
    let events = EventLoopBuilder::<Message>::with_user_event().build();
    let builder = WindowBuilder::new();
    #[cfg(target_os = "windows")]
    let builder = {
        use tao::{
            platform::windows::{IconExtWindows, WindowBuilderExtWindows},
            window::Icon,
        };
        let icon = Icon::from_resource(1, None).ok();
        builder
            .with_taskbar_icon(icon.clone())
            .with_window_icon(icon)
    };
    let window = builder
        .with_title("문서로  ·  공문서 편집기")
        .with_inner_size(LogicalSize::new(1280., 840.))
        .with_min_inner_size(LogicalSize::new(960., 640.))
        .build(&events)?;
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let _menu = {
        let proxy = events.create_proxy();
        muda::MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {
            let id: &str = event.id.as_ref();
            let _ = proxy.send_event(if id == "quit" {
                Message::QuitRequested
            } else {
                Message::Output(json!({"type":"command","id":id}))
            });
        })));
        menu(&window)?
    };
    let proxy = events.create_proxy();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut cache = None;
        while let Ok(work) = rx.recv() {
            let rev = match &work {
                Work::Render(r, ..) | Work::Page(r, _) => Some(*r),
                _ => None,
            };
            let result = process(work, &mut cache)
                .unwrap_or_else(|e| json!({"type":"error","rev":rev,"text":format!("{e:#}")}));
            if proxy.send_event(Message::Output(result)).is_err() {
                break;
            }
        }
    });
    let proxy = events.create_proxy();
    let (rec_tx, rec_rx) = mpsc::channel::<SuggestionRequest>();
    std::thread::spawn(move || {
        let mut pending = None;
        while let Some(mut request) = pending.take().or_else(|| rec_rx.recv().ok()) {
            while let Ok(next) = rec_rx.try_recv() {
                request = next
            }
            if let Some(result) = suggestions(&request, || {
                pending = rec_rx.try_recv().ok();
                pending.is_some()
            }) && proxy.send_event(Message::Output(result)).is_err()
            {
                break;
            }
        }
    });
    let proxy = events.create_proxy();
    let html = include_str!("../ui/index.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace("/*SCRIPT*/", include_str!("../ui/app.js"))
        .replace("/*QUICK*/", include_str!("../ui/quick.js"))
        .replace("/*PICKS*/", include_str!("../ui/picks.js"))
        .replace("/*FORMS*/", include_str!("../ui/forms.js"))
        .replace("/*ADVICE*/", include_str!("../ui/advice.js"))
        .replace("/*SECTIONS*/", include_str!("../ui/sections.js"));
    let drag = events.create_proxy();
    let web = WebViewBuilder::new()
        .with_drag_drop_handler(move |event| {
            use wry::DragDropEvent::*;
            let msg = match event {
                Enter { .. } => Message::Output(json!({"type":"drag","active":true})),
                Leave => Message::Output(json!({"type":"drag","active":false})),
                Drop { paths, .. } => Message::Dropped(paths),
                _ => return true,
            };
            let _ = drag.send_event(msg);
            true
        })
        .with_html(html)
        .with_incognito(true)
        .with_navigation_handler(|url| url == "about:blank" || url.starts_with("data:text/html"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_ipc_handler(move |req| {
            if let Ok(r) = serde_json::from_str(req.body()) {
                let _ = proxy.send_event(Message::Input(r));
            }
        })
        .build(&window)?;
    let mut current = rules();
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _keep_alive = &window;
        let result = match event {
            Event::UserEvent(Message::QuitRequested) => {
                if web.evaluate_script("window.requestClose()").is_err() {
                    *flow = ControlFlow::Exit;
                }
                return;
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if web.evaluate_script("window.requestClose()").is_err() {
                    *flow = ControlFlow::Exit;
                }
                return;
            }
            Event::UserEvent(Message::Input(Request::Exit)) => {
                *flow = ControlFlow::Exit;
                return;
            }
            Event::UserEvent(Message::Input(req)) => handle(req, &tx, &rec_tx, &mut current)
                .unwrap_or_else(|e| json!({"type":"error","text":format!("{e:#}")})),
            Event::UserEvent(Message::Dropped(mut paths)) => {
                if paths.len() != 1 {
                    json!({"type":"dropError","text":"원본 파일을 한 번에 하나씩 놓아 주세요."})
                } else if tx.send(Work::Import(paths.remove(0))).is_ok() {
                    json!({"type":"reading","dropped":true})
                } else {
                    json!({"type":"dropError","text":"파일을 읽을 수 없습니다."})
                }
            }
            Event::UserEvent(Message::Output(v)) => v,
            _ => return,
        };
        if !result.is_null() {
            let _ = web.evaluate_script(&format!("window.receive({result})"));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    // Optional end-to-end audit. Only fixture indices and selected rule IDs
    // appear in the output, never the input documents or field contents.
    #[test]
    #[ignore = "tools/evaluate_forms.py --desktop"]
    fn audit_form_previews() -> Result<()> {
        let Some(path) = std::env::var_os("MD2GOV_AUDIT_INPUT") else {
            return Ok(());
        };
        let cases: Vec<String> = serde_json::from_slice(&fs::read(path)?)?;
        let mut previews = vec![vec![]; cases.len()];
        std::thread::scope(|scope| {
            let chunk = cases.len().div_ceil(4).max(1);
            for (texts, rows) in cases.chunks(chunk).zip(previews.chunks_mut(chunk)) {
                scope.spawn(move || {
                    for (text, row) in texts.iter().zip(rows) {
                        let request = SuggestionRequest {
                            ticket: 1,
                            text: text.clone(),
                            edits: Default::default(),
                        };
                        let result = suggestions(&request, || false).unwrap();
                        for item in result["items"].as_array().unwrap() {
                            assert!(item["svg"].as_str().is_some_and(|s| !s.is_empty()));
                            row.push(item["id"].as_str().unwrap().to_owned());
                        }
                    }
                });
            }
        });
        println!("MD2GOV_PREVIEWS={}", serde_json::to_string(&previews)?);
        Ok(())
    }

    #[test]
    #[ignore = "rhwp v0.8.6"]
    fn candidate_matches_applied_page() -> Result<()> {
        let text = include_str!("../examples/본문추천-원고.md").to_owned();
        let id = "form-6c1eff438243562f";
        let overrides =
            crate::matching::Overrides::from([("선정기관".into(), "수정문화원".into())]);
        let req = SuggestionRequest {
            ticket: 12,
            text: text.clone(),
            edits: [(id.into(), overrides.clone())].into(),
        };
        assert!(suggestions(&req, || true).is_none());
        let result = suggestions(&req, || false).unwrap();
        assert_eq!(result["ticket"], 12);
        assert_eq!(result["items"].as_array().unwrap().len(), 3);
        let first = &result["items"][0];
        assert_eq!(first["id"], id);
        assert_eq!(first["filled"], 7);
        let rule = rules().into_iter().find(|r| r.id == id).unwrap();
        let applied = process(
            Work::Render(
                3,
                0,
                None,
                rule,
                text,
                PreviewOptions {
                    overrides,
                    ..Default::default()
                },
            ),
            &mut None,
        )?;
        assert_eq!(applied["mapping"]["fields"][4]["value"], "수정문화원");
        assert!(first["svg"] == applied["svg"]);
        Ok(())
    }

    #[test]
    #[ignore = "rhwp v0.8.6"]
    fn preview_maps_without_replacing_source() -> Result<()> {
        let mut cache = None;
        let file = PathBuf::from("examples/양식자동입력-원고.md");
        let opened = process(Work::Import(file.clone()), &mut cache)?;
        let text = opened["text"].as_str().unwrap().to_string();
        let rule = rules()
            .into_iter()
            .find(|r| r.id == "form-ca6b5598c9b81e11")
            .unwrap();
        let show = process(
            Work::Render(1, 0, None, rule.clone(), text.clone(), Default::default()),
            &mut cache,
        )?;
        assert_eq!(show["mapping"]["filled"], 7);
        assert_eq!(show["pages"], 1);
        assert_eq!(show["mapping"]["fields"][0]["value"], "김예시");
        let mut options = PreviewOptions::default();
        options.overrides.insert("성명".into(), "김수정".into());
        let change = process(
            Work::Render(2, 0, Some(1), rule, text.clone(), options),
            &mut cache,
        )?;
        assert_eq!(change["mapping"]["fields"][0]["value"], "김수정");
        let temp = tempfile::tempdir()?;
        let out = temp.path().join("test.hwpx");
        process(Work::Save(2, out.clone()), &mut cache)?;
        let recovered = crate::import::read(&out)?.text;
        assert!(recovered.contains("성명: 김수정"));
        assert!(!recovered.contains("내부 메모"));
        assert_eq!(text, fs::read_to_string(file)?);
        Ok(())
    }
    #[test]
    fn classify_originals_without_rewriting() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("원고.MD");
        let md = "\u{feff}# **청년인턴** 채용 공고\r\n## 응시 자격\r\n- 내용";
        fs::write(&file, md)?;
        let doc = read_source(file)?;
        assert_eq!(doc["style"], "mcst-job");
        assert_eq!(doc["text"], md);
        assert_eq!(
            suggest("# 일반 보고\n\n```\n# 입법예고\n```", "공고.md"),
            "report"
        );
        assert_eq!(suggest("# 현장 활동\n## 교육 개요", "x.md"), "ex-training");
        assert_eq!(suggest("# 지원사업 공고", "x.md"), "mss-support");
        assert!(read_source(dir.path().to_owned()).is_err());
        Ok(())
    }
    #[test]
    #[ignore = "rhwp v0.8.6"]
    fn preview_keeps_page_and_clamps_if_document_shrinks() -> Result<()> {
        let rule = rules().remove(0);
        let mut cache = None;
        let md = format!(
            "# 여러 쪽\n\n{}",
            "## 세부 내용\n\n조판 시험용 본문입니다.\n\n".repeat(50)
        );
        let preview = process(
            Work::Render(1, 1, None, rule.clone(), md.clone(), Default::default()),
            &mut cache,
        )?;
        assert_eq!(preview["page"], 1);
        let page = process(Work::Page(1, 1), &mut cache)?;
        assert_eq!(page["svg"], preview["svg"]);
        let same = process(
            Work::Render(2, 1, Some(1), rule.clone(), md.clone(), Default::default()),
            &mut cache,
        )?;
        assert_eq!(same["unchanged"], true);
        assert!(same.get("svg").is_none());
        let stale = process(
            Work::Render(3, 1, Some(1), rule.clone(), md, Default::default()),
            &mut cache,
        )?;
        assert_eq!(stale["svg"], preview["svg"]);
        let small = process(
            Work::Render(
                4,
                1,
                Some(3),
                rule,
                "# 제목\n\n짧은 원고".into(),
                Default::default(),
            ),
            &mut cache,
        )?;
        assert_eq!(small["pages"], 1);
        assert_eq!(small["page"], 0);
        assert!(process(Work::Page(1, 0), &mut cache).is_err());
        Ok(())
    }
    // Run in isolation so collecting timing samples doesn't overlap other tests.
    #[test]
    #[ignore = "set MD2GOV_BENCH=1 and run this test alone in release mode"]
    fn editor_timing() -> Result<()> {
        if std::env::var_os("MD2GOV_BENCH").is_none() {
            return Ok(());
        }
        let rules = rules();
        let page = rules.iter().find(|r| r.id == "ex-plan").unwrap();
        let form = rules
            .iter()
            .find(|r| r.id == "form-6c1eff438243562f")
            .unwrap();
        for (case, rule, md) in [
            ("plan", page, page.starter.clone()),
            (
                "long",
                page,
                format!(
                    "# 편집 테스트\n\n{}",
                    "## 검토 항목\n\n점검 결과를 기록합니다.\n\n".repeat(38)
                ),
            ),
            (
                "notice",
                form,
                include_str!("../examples/선정공고-예시.md").to_string(),
            ),
        ] {
            let mut cache = None;
            let mut times = vec![];
            let mut sizes = vec![];
            let mut pages = 0;
            for i in 1..=24 {
                let text = if case == "notice" {
                    md.replace("예시문화재단", &format!("문화재단{i:02}"))
                } else {
                    format!("{md}\n\n수정 사항 {i:02}")
                };
                let now = std::time::Instant::now();
                let result = process(
                    Work::Render(i, 0, Some(i - 1), rule.clone(), text, Default::default()),
                    &mut cache,
                )?;
                pages = result["pages"].as_u64().unwrap();
                let len = serde_json::to_vec(&result)?.len();
                if i > 3 {
                    times.push(now.elapsed().as_micros());
                    sizes.push(len);
                }
            }
            times.sort_unstable();
            eprintln!(
                "{case} pages={pages} median_us={} p95_us={} bytes={}",
                times[10],
                times[19],
                sizes.iter().sum::<usize>() / sizes.len()
            );
        }
        Ok(())
    }
}
