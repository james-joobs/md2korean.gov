//! Read the current body, including edits made after export. Never embed a second
//! copy of the user's Markdown in an HWPX.
use crate::render::rhwp;
use anyhow::{Context, Result, ensure};
use roxmltree::{Document, Node};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Write},
    path::Path,
};
use zip::ZipArchive;

pub struct Imported {
    pub text: String,
    pub warnings: Vec<String>,
}
pub fn save_md(path: &Path, text: &str) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown")),
        ".md 이름으로 저장하세요."
    );
    let mut f = tempfile::NamedTempFile::new_in(path.parent().context("폴더 없음")?)?;
    f.write_all(text.as_bytes())?;
    f.persist_noclobber(path)
        .context("기존 파일을 덮어쓰지 않습니다. 새 이름을 선택하세요.")?;
    Ok(())
}
pub fn read(path: &Path) -> Result<Imported> {
    ensure!(
        fs::metadata(path)?.len() <= 32_000_000,
        "한글 파일은 최대 32 MB입니다."
    );
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let hwpx = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("hwpx"));
    let name = if hwpx { "source.hwpx" } else { "source.hwp" };
    fs::copy(path, root.join(name))?;
    let scan = rhwp(&["threat-scan", name], root)?;
    ensure!(
        scan["clean"] == true,
        "rhwp 사전 검사에서 검토가 필요한 항목을 감지했습니다."
    );
    let info = rhwp(&["info", name], root)?;
    ensure!(
        info["pageCount"]
            .as_u64()
            .is_some_and(|n| n > 0 && n <= 500),
        "1~500쪽 문서를 선택하세요."
    );
    let mut warnings = vec![];
    let mut text = String::new();
    if hwpx {
        match structured(&root.join(name), &mut warnings) {
            Ok(s) => text = s,
            Err(e) => warnings.push(format!(
                "문단 구조 복원 실패({e}). 페이지별 추출 결과를 확인하세요."
            )),
        }
    }
    if text.trim().is_empty() {
        let m = rhwp(&["export-markdown", name, "-o", "pages"], root)?;
        let pages = m["pages"].as_array().context("페이지 목록 없음")?;
        for page in pages {
            let file = page["path"].as_str().context("본문 경로 누락")?;
            let name = Path::new(file).file_name().context("본문 파일 없음")?;
            text.push_str(&fs::read_to_string(root.join("pages").join(name))?);
            text.push_str("\n\n");
        }
        warnings.push("쪽별 텍스트·표 추출 모드입니다. 줄 바꿈과 그림 참조를 확인하세요.".into());
    }
    ensure!(!text.trim().is_empty(), "추출할 본문이 없습니다.");
    ensure!(
        text.len() <= 2_000_000,
        "추출된 Markdown이 2 MB를 초과합니다."
    );
    warnings.sort();
    warnings.dedup();
    Ok(Imported { text, warnings })
}

fn part(z: &mut ZipArchive<fs::File>, name: &str) -> Result<String> {
    let mut f = z.by_name(name)?.take(16_000_001);
    let mut s = String::new();
    f.read_to_string(&mut s)?;
    ensure!(s.len() <= 16_000_000, "XML 크기 제한");
    Ok(s)
}
fn is(node: Node, tag: &str) -> bool {
    node.tag_name().name() == tag
}
fn attr<'a>(n: Node<'a, 'a>, key: &str) -> &'a str {
    n.attribute(key).unwrap_or_default()
}
fn value(n: Node) -> String {
    let mut s = String::new();
    for tag in n.descendants().filter(|e| is(*e, "t")) {
        for c in tag.children() {
            if c.is_text() {
                s.push_str(c.text().unwrap_or(""))
            } else if is(c, "tab") {
                s.push('\t')
            } else if is(c, "lineBreak") {
                s.push_str("  \n")
            }
        }
    }
    s
}
fn table(t: Node, warnings: &mut Vec<String>) -> Result<String> {
    let count = |key| -> Result<usize> { Ok(attr(t, key).parse()?) };
    let (h, w) = (count("rowCnt")?, count("colCnt")?);
    ensure!(
        (1..=1000).contains(&h) && (1..=100).contains(&w),
        "비정상적인 표 크기"
    );
    let mut grid = vec![vec![String::new(); w]; h];
    let mut kind = "";
    for cell in t
        .children()
        .filter(|n| is(*n, "tr"))
        .flat_map(|r| r.children().filter(|n| is(*n, "tc")))
    {
        let addr = cell
            .children()
            .find(|n| is(*n, "cellAddr"))
            .context("셀 주소 누락")?;
        let i = attr(addr, "rowAddr").parse::<usize>()?;
        let j = attr(addr, "colAddr").parse::<usize>()?;
        ensure!(i < h && j < w, "셀 좌표 범위 오류");
        if i == 0 && j == 0 {
            kind = attr(cell, "name")
        }
        if cell.descendants().any(|n| {
            is(n, "tbl")
                || (is(n, "cellSpan") && (attr(n, "colSpan") != "1" || attr(n, "rowSpan") != "1"))
        }) {
            warnings.push("병합 셀은 첫 칸에, 중첩 표는 상위 셀의 텍스트로 표시합니다.".into());
        }
        let mut parts = vec![];
        for p in cell
            .descendants()
            .filter(|n| is(*n, "p") && n.ancestors().find(|a| is(*a, "tc")) == Some(cell))
        {
            parts.push(value(p).replace("  \n", "<br>"));
        }
        grid[i][j] = parts.join("<br>");
    }
    let a = &grid[0];
    let escape = |v: &String| v.replace('|', r"\|");
    match kind {
        "md2gov-summary" if h == 1 && w == 1 => {
            return Ok(format!(
                "요약: {}",
                a[0].trim_start_matches("◆ ").trim_start_matches("◈ ")
            ));
        }
        "md2gov-toc" if w == 1 => {
            warnings.push("자동 목차는 소제목을 기준으로 다시 만듭니다. 목차에 직접 입력한 문구를 확인하세요.".into());
            return Ok("[목차]".into());
        }
        "md2gov-note" if w == 1 => {
            return Ok(format!(
                "글상자: {}",
                grid.iter()
                    .map(|r| r[0].clone())
                    .collect::<Vec<_>>()
                    .join("<br>")
            ));
        }
        "md2gov-frame" if w == 1 => {
            return Ok(format!(
                "꺾쇠박스: {} | {}",
                a[0],
                grid[1..]
                    .iter()
                    .map(|r| r[0].trim_start_matches("○ "))
                    .collect::<Vec<_>>()
                    .join("<br>")
            ));
        }
        "md2gov-attach" if h == 1 && w == 2 => return Ok(format!("{}: {}", a[0], a[1])),
        "md2gov-band" if h == 1 && w == 2 => return Ok(format!("## {}  {}", a[0], a[1])),
        "md2gov-flow" if h >= 3 && (3..=5).contains(&w) => {
            let mut s = "[순서표]\n".to_string();
            for c in 0..w {
                let body = grid[1..h - 1]
                    .iter()
                    .map(|r| r[c].trim_start_matches("▪ ").replace('|', r"\|"))
                    .collect::<Vec<_>>()
                    .join("<br>");
                s += &format!("|{}|{}|{}|\n", escape(&a[c]), body, escape(&grid[h - 1][c]));
            }
            return Ok(s.trim_end().into());
        }
        _ => {}
    }
    let mut lines = grid
        .iter()
        .map(|r| {
            format!(
                "| {} |",
                r.iter().map(escape).collect::<Vec<_>>().join(" | ")
            )
        })
        .collect::<Vec<_>>();
    lines.insert(1, format!("|{}", " --- |".repeat(w)));
    Ok(lines.join("\n"))
}

fn structured(path: &Path, warnings: &mut Vec<String>) -> Result<String> {
    let mut z = ZipArchive::new(fs::File::open(path)?)?;
    if let Ok(Some(md)) = crate::forms::recover(&mut z) {
        return Ok(md);
    }
    let head = part(&mut z, "Contents/header.xml")?;
    let header = Document::parse(&head)?;
    let mut bold = HashSet::new();
    let mut sizes = HashMap::new();
    let mut levels = HashMap::new();
    let mut centered = HashSet::new();
    for n in header.descendants() {
        let id = attr(n, "id");
        if is(n, "charPr") {
            if n.children().any(|c| is(c, "bold")) {
                bold.insert(id);
            }
            sizes.insert(id, attr(n, "height").parse::<u32>().unwrap_or(0));
        }
        if is(n, "paraPr") {
            if n.descendants()
                .any(|c| is(c, "align") && attr(c, "horizontal") == "CENTER")
            {
                centered.insert(id);
            }
            if let Some(c) = n
                .descendants()
                .find(|c| is(*c, "heading") && attr(*c, "type") == "OUTLINE")
            {
                levels.insert(
                    id,
                    attr(c, "level").parse::<usize>().unwrap_or(0).min(4) + 2,
                );
            }
        }
    }
    let mut sections = z
        .file_names()
        .filter_map(|name| {
            name.strip_prefix("Contents/section")?
                .strip_suffix(".xml")?
                .parse::<u32>()
                .ok()
        })
        .collect::<Vec<_>>();
    sections.sort_unstable();
    ensure!(sections.len() <= 500, "구역 수 초과");
    let own = head.contains("md2gov-v2");
    let scaffold = own || head.contains(r#"<hh:charProperties itemCnt="4">"#);
    let mut blocks = vec![];
    let mut total = 0;
    for index in sections {
        let xml = part(&mut z, &format!("Contents/section{index}.xml"))?;
        total += xml.len();
        ensure!(total <= 64_000_000, "구역 크기 제한");
        let doc = Document::parse(&xml)?;
        if doc.descendants().any(|n| {
            matches!(
                n.tag_name().name(),
                "pic" | "equation" | "rect" | "header" | "footer" | "footNote" | "endNote"
            )
        }) {
            warnings.push("그림·수식·도형·머리말·각주는 제외될 수 있습니다.".into());
        }
        for p in doc.root_element().children().filter(|n| is(*n, "p")) {
            let para = attr(p, "paraPrIDRef");
            let mut line = String::new();
            let mut heading = levels.get(para).copied();
            for run in p.children().filter(|n| is(*n, "run")) {
                let ch = attr(run, "charPrIDRef");
                for child in run.children() {
                    if is(child, "tbl") {
                        if !line.is_empty() {
                            blocks.push(std::mem::take(&mut line));
                        }
                        blocks.push(table(child, warnings)?);
                    } else if is(child, "t") {
                        let t = value(child);
                        if t.is_empty() {
                            continue;
                        }
                        let size = sizes.get(ch).copied().unwrap_or(0);
                        if blocks.is_empty() && centered.contains(para) && size >= 1400 {
                            heading = Some(1)
                        } else if scaffold
                            && ch == "2"
                            && let Ok(n @ 2..=6) = para.parse::<usize>()
                        {
                            heading = Some(n)
                        }
                        if bold.contains(ch) && heading.is_none() && !t.trim().is_empty() {
                            line += &format!("**{t}**")
                        } else {
                            line += &t
                        }
                    }
                }
            }
            if line.trim().is_empty() {
                continue;
            }
            if !scaffold {
                line = line.trim().to_owned();
                // Korean notices often use bold literal numbers without outline metadata.
                if let Some(raw) = line.strip_prefix("**").and_then(|s| s.strip_suffix("**"))
                    && raw.chars().count() <= 60
                    && let Some((number, title)) = raw.split_once(". ")
                    && !title.is_empty()
                    && number.parse::<u16>().is_ok_and(|n| (1..=99).contains(&n))
                {
                    heading = Some(2);
                    line = raw.to_owned();
                }
            }
            if let Some(n) = heading {
                line = format!("{} {line}", "#".repeat(n));
            } else if let Some(rest) = line.strip_prefix("※ ") {
                line = format!("> {rest}")
            } else if let Some(rest) = ["○  ", "□  ", "◦  ", "•  ", "▪  "]
                .into_iter()
                .find_map(|x| line.strip_prefix(x))
            {
                line = format!("- {rest}")
            } else if let Some(rest) = line.strip_prefix("  -  ") {
                line = format!("  - {rest}")
            }
            blocks.push(line);
        }
    }
    Ok(blocks.join("\n\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rendered, parse, rules};
    #[test]
    #[ignore = "rhwp v0.8.6"]
    fn restores_structured_starters() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for rule in rules()
            .into_iter()
            .filter(|r| r.origin.is_none() && !r.starter.is_empty())
        {
            let doc = parse(&rule.starter, &rule)?;
            let file = dir.path().join(format!("{}.hwpx", rule.id));
            let rendered = Rendered::create(&doc, &rule)?;
            #[cfg(feature = "desktop")]
            ensure!(rendered.preview(0)?.starts_with(b"<svg"));
            rendered.save(&file)?;
            ensure!(
                rhwp(
                    &[
                        "layout-anomaly",
                        file.file_name().unwrap().to_str().unwrap()
                    ],
                    dir.path()
                )?["hasSignal"]
                    == false,
                "조판 오류 {}",
                rule.id
            );
            let restored = read(&file)?;
            let roundtrip = parse(&restored.text, &rule)?;
            assert_eq!(
                doc.spec(),
                roundtrip.spec(),
                "{} / {}",
                rule.id,
                restored.text
            );
        }
        Ok(())
    }
    #[test]
    #[ignore = "rhwp v0.8.6"]
    fn table_bold_and_hwp() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let rule = &rules()[2];
        let doc = parse(
            "# 안내\n\n**중요** 사항\n\n| 항목 | 값 |\n|---|---|\n| 수량 | 3 |",
            rule,
        )?;
        let file = dir.path().join("out.hwpx");
        Rendered::create(&doc, rule)?.save(&file)?;
        let md = read(&file)?.text;
        ensure!(
            md.contains("**중요**") && md.contains("| 수량 | 3 |"),
            "{md}"
        );
        let dest = dir.path().join("result.md");
        save_md(&dest, &md)?;
        ensure!(save_md(&dest, "nothing").is_err() && fs::read_to_string(&dest)? == md);
        rhwp(&["convert", "out.hwpx", "out.hwp", "--verify"], dir.path())?;
        ensure!(read(&dir.path().join("out.hwp"))?.text.contains("수량"));
        Ok(())
    }
}
