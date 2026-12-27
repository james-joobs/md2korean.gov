use crate::markdown::{BOLD_OFF, BOLD_ON, Document, Rule};
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(crate) fn rhwp(args: &[&str], cwd: &Path) -> Result<Value> {
    let mut tool = std::env::current_exe()?;
    tool.set_file_name(if cfg!(windows) { "rhwp.exe" } else { "rhwp" });
    if !tool.is_file() {
        tool = PathBuf::from("rhwp");
    }
    let mut cmd = Command::new(tool);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd
        .current_dir(cwd)
        .args(args)
        .arg("--json")
        .output()
        .context("rhwp 0.8.6 실행 파일을 앱과 같은 폴더 또는 PATH에 설치하세요.")?;
    if !out.status.success() {
        bail!(
            "rhwp {} 실패 · {}",
            args[0],
            String::from_utf8_lossy(&out.stderr)
                .chars()
                .take(350)
                .collect::<String>()
        );
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

// Only process XML produced by the pinned scaffold, never third-party documents.
fn header(mut xml: String, rule: &Rule) -> Result<String> {
    ensure!(
        xml.contains(r#"<hh:charPr id="0" height="1000""#) && xml.contains(r#"<hh:paraPr id="2""#),
        "rhwp scaffold 구조가 다릅니다. 0.8.6을 사용하세요."
    );
    xml = xml.replace(
        r#"<hh:heading type="OUTLINE""#,
        r#"<hh:heading type="NONE""#,
    );
    for (id, old, size) in [
        (0, 10, rule.body),
        (1, 18, rule.title),
        (2, 12, rule.body + 2),
    ] {
        let color = if id == 2 { &rule.color } else { "#000000" };
        xml = xml.replace(
            &format!(r##"<hh:charPr id="{id}" height="{old}00" textColor="#000000""##),
            &format!(r#"<hh:charPr id="{id}" height="{size}00" textColor="{color}""#),
        );
    }
    let body = xml
        .find(r#"<hh:charPr id="0""#)
        .context("본문 스타일 누락")?;
    let end = body
        + xml[body..]
            .find("</hh:charPr>")
            .context("본문 스타일 오류")?;
    let bold = xml[body..end]
        .replacen(r#"id="0""#, r#"id="3""#, 1)
        .replace("<hh:underline ", "<hh:bold/><hh:underline ")
        + "</hh:charPr>";
    xml = xml
        .replace(
            r#"<hh:charProperties itemCnt="3">"#,
            r#"<hh:charProperties itemCnt="4">"#,
        )
        .replace("</hh:charProperties>", &(bold + "</hh:charProperties>"));
    // Add space above section headings in both Hancom layout branches.
    let start = xml.find(r#"<hh:paraPr id="2""#).unwrap();
    let tail = xml.split_off(start);
    xml += &tail.replace(r#"<hc:prev value="0""#, r#"<hc:prev value="1500""#);
    let start = xml
        .find(r#"<hh:borderFill id="2""#)
        .context("표 테두리 정보 누락")?;
    let end = start
        + xml[start..]
            .find("</hh:borderFill>")
            .context("표 테두리 정보 오류")?;
    let fill = xml[start..end].replace(r#"id="2""#, r#"id="3""#)
        + r##"<hc:fillBrush><hc:winBrush faceColor="#E6EDF5" hatchColor="#000000" alpha="0"/></hc:fillBrush></hh:borderFill>"##;
    xml = xml
        .replace(
            r#"<hh:borderFills itemCnt="2">"#,
            r#"<hh:borderFills itemCnt="3">"#,
        )
        .replace("</hh:borderFills>", &(fill + "</hh:borderFills>"));
    crate::style::header(xml, rule)
}
fn section(xml: &str, doc: &Document, rule: &Rule) -> Result<String> {
    let xml = xml
        .replace(BOLD_ON, r#"</hp:t></hp:run><hp:run charPrIDRef="3"><hp:t>"#)
        .replace(
            BOLD_OFF,
            r#"</hp:t></hp:run><hp:run charPrIDRef="0"><hp:t>"#,
        );
    // Keep the first section controls outside the shaded title paragraph.
    // Otherwise the title's top border crosses the printable area.
    let xml = if rule.layout != crate::markdown::Layout::Plain {
        ensure!(xml.contains("</hp:ctrl></hp:run>"), "구역 정보 확인 실패");
        xml.replacen(r#"paraPrIDRef="1""#,r#"paraPrIDRef="0""#,1)
           .replacen("</hp:ctrl></hp:run>",r#"</hp:ctrl></hp:run></hp:p><hp:p id="999999" paraPrIDRef="1" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0">"#,1)
    } else {
        xml
    };
    crate::style::section(&xml, doc)
}
fn style(dir: &Path, rule: &Rule, doc: &Document) -> Result<()> {
    let mut source = ZipArchive::new(fs::File::open(dir.join("scaffold.hwpx"))?)?;
    let mut target = ZipWriter::new(fs::File::create(dir.join("document.hwpx"))?);
    for i in 0..source.len() {
        let mut part = source.by_index(i)?;
        match part.name() {
            "Contents/header.xml" | "Contents/section0.xml" => {
                let mut xml = String::new();
                part.read_to_string(&mut xml)?;
                let output = if part.name() == "Contents/header.xml" {
                    header(xml, rule)?
                } else {
                    section(&xml, doc, rule)?
                };
                target.start_file(
                    part.name(),
                    SimpleFileOptions::default().compression_method(part.compression()),
                )?;
                target.write_all(output.as_bytes())?;
            }
            _ => target.raw_copy_file(part)?,
        }
    }
    target.finish()?;
    Ok(())
}
// Share the exact file being validated. The worker and CLI only read this
// document and the temp directory lives until both readers finish.
pub(crate) fn page_svg(root: &Path, page: u64) -> Result<Vec<u8>> {
    let value = rhwp(
        &[
            "export-svg",
            "document.hwpx",
            "-o",
            ".",
            "-p",
            &page.to_string(),
        ],
        root,
    )?;
    let path = value["pages"][0]["path"]
        .as_str()
        .context("미리보기 생성 실패")?;
    Ok(fs::read(root.join(path))?)
}

pub(crate) fn with_tables<T>(
    root: &Path,
    inspect: impl FnOnce() -> Result<T>,
) -> Result<(Value, T)> {
    std::thread::scope(|scope| {
        let tables = std::thread::Builder::new()
            .spawn_scoped(scope, || rhwp(&["export-tables", "document.hwpx"], root))?;
        let result = inspect();
        let tables = tables
            .join()
            .map_err(|_| anyhow::anyhow!("표 검사 작업 실패"))?;
        Ok((tables?, result?))
    })
}

pub struct Rendered {
    pub(crate) bytes: Vec<u8>,
    pub pages: u64,
}
impl Rendered {
    pub fn create(doc: &Document, rule: &Rule) -> Result<Self> {
        Ok(Self::compose(doc, rule, None)?.0)
    }
    pub(crate) fn compose(
        doc: &Document,
        rule: &Rule,
        requested: Option<u64>,
    ) -> Result<(Self, Vec<u8>)> {
        if let Some(inputs) = &doc.inputs {
            return crate::forms::compose(&rule.id, inputs, requested);
        }
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::write(root.join("doc.json"), serde_json::to_vec(&doc.spec())?)?;
        rhwp(&["scaffold", "doc.json", "-o", "scaffold.hwpx"], root)?;
        style(root, rule, doc)?;
        let (tables, (pages, svg)) = with_tables(root, || {
            let info = rhwp(&["info", "document.hwpx"], root)?;
            let pages = info["pageCount"].as_u64().context("쪽 수 확인 실패")?;
            ensure!(
                pages > 0 && info["format"] == "hwpx" && info["title"] == doc.title,
                "HWPX 문서 검증 실패"
            );
            let svg = match requested {
                Some(page) => page_svg(root, page.min(pages - 1))?,
                None => vec![],
            };
            Ok((pages, svg))
        })?;
        ensure!(
            tables["tableCount"] == doc.tables().count(),
            "표 개수가 다릅니다."
        );
        for (index, rows) in doc.tables().enumerate() {
            let t = &tables["tables"][index];
            ensure!(
                t["rows"] == rows.len() && t["cols"] == rows[0].len(),
                "{}번째 표 크기가 달라졌습니다.",
                index + 1
            );
            for (i, v) in rows.iter().flatten().enumerate() {
                ensure!(
                    t["cells"][i]["text"] == *v,
                    "{}번째 표의 {}번째 셀 내용이 바뀌었습니다.",
                    index + 1,
                    i + 1
                );
            }
        }
        Ok((
            Self {
                bytes: fs::read(root.join("document.hwpx"))?,
                pages,
            },
            svg,
        ))
    }
    #[cfg(feature = "desktop")]
    pub fn preview(&self, page: u64) -> Result<Vec<u8>> {
        ensure!(page < self.pages, "쪽 범위를 벗어났습니다.");
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::write(root.join("document.hwpx"), &self.bytes)?;
        page_svg(root, page)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        ensure!(
            path.extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("hwpx")),
            "저장 확장자는 .hwpx여야 합니다."
        );
        let mut out =
            tempfile::NamedTempFile::new_in(path.parent().context("저장 폴더가 없습니다.")?)?;
        out.write_all(&self.bytes)?;
        out.persist_noclobber(path)
            .context("새 이름으로 저장하세요. 기존 파일은 덮어쓰지 않습니다.")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{parse, rules};
    #[test]
    #[ignore = "rhwp v0.8.6"]
    fn render_all_and_check_readback() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for rule in rules().into_iter().filter(|r| r.origin.is_none()) {
            let doc = parse(include_str!("../examples/지원사업.md"), &rule)?;
            let out = Rendered::create(&doc, &rule)?;
            let file = dir.path().join("결과.hwpx");
            out.save(&file)?;
            ensure!(out.save(&file).is_err());
            ensure!(out.save(&dir.path().join("원고.md")).is_err());
            let text = rhwp(&["export-text", "결과.hwpx"], dir.path())?;
            let all = text["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["text"].as_str().unwrap())
                .collect::<String>();
            ensure!(
                all.contains("문서 자동화 교육")
                    && all.contains("운영 사무국")
                    && all.contains(&doc.title)
            );
            ensure!(
                rhwp(&["layout-anomaly", "결과.hwpx"], dir.path())?["hasSignal"] == false,
                "조판 신호 {}",
                rule.id
            );
            fs::remove_file(file)?;
        }
        Ok(())
    }
    #[test]
    #[ignore = "rhwp v0.8.6"]
    fn pagination_and_multiple_tables() -> Result<()> {
        let r = rules();
        let md = format!(
            "# 여러 쪽\n\n{}",
            "## 자료\n\n| 대상 | 수량 |\n|---|---|\n| A & B | 12 |\n\n실험한 내용입니다.\n\n"
                .repeat(12)
        );
        let out = Rendered::create(&parse(&md, &r[0])?, &r[0])?;
        ensure!(out.pages > 1);
        #[cfg(feature = "desktop")]
        {
            ensure!(out.preview(1)?.starts_with(b"<svg"));
            ensure!(out.preview(out.pages).is_err());
        }
        Ok(())
    }
}
