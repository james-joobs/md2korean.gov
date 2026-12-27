//! Use the verified, bundled HWPX as the template. Only text at a registered
//! table cell or paragraph run can change. External JSON cannot supply XML or file paths.
use crate::markdown::{Document, Rule};
use crate::render::{Rendered, rhwp};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs,
    io::{Cursor, Read, Write},
    sync::OnceLock,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[derive(Deserialize)]
struct Slot {
    text_index: usize,
    label: String,
    #[serde(default)]
    cell: usize,
    run: Option<usize>,
    #[serde(default)]
    inline: bool,
}
#[derive(Deserialize)]
struct Form {
    header_crc: u32,
    pages: u64,
    tables: usize,
    #[serde(default)]
    overflow: u64,
    slots: Vec<Slot>,
}
fn get(id: &str) -> Result<&'static Form> {
    static MAP: OnceLock<HashMap<String, Form>> = OnceLock::new();
    MAP.get_or_init(|| {
        crate::catalog::unpack(include_bytes!(concat!(env!("OUT_DIR"), "/slots.deflate")))
            .expect("내장 셀 정보 오류")
    })
    .get(id)
    .context("등록되지 않은 원본 서식입니다.")
}

pub fn parse(md: &str, rule: &Rule) -> Result<Document> {
    let form = get(&rule.id)?;
    let mut values = vec![None; form.slots.len()];
    for raw in md.trim_start_matches('\u{feff}').lines() {
        let line = raw.trim();
        if line.is_empty() || line.strip_prefix("# ") == Some(&rule.name) {
            continue;
        }
        let line = line.strip_prefix("- ").unwrap_or(line);
        let hint = "원본 서식은 지정된 항목만 입력할 수 있습니다. 갤러리에서 ‘이 서식으로 새 문서’를 선택하거나 일반 서식을 사용하세요.";
        let (key, value) = line.split_once([':', '：']).context(hint)?;
        let idx = form
            .slots
            .iter()
            .position(|s| s.label == key.trim())
            .context(hint)?;
        ensure!(
            values[idx].is_none(),
            "같은 입력 항목을 두 번 사용할 수 없습니다."
        );
        let val = value.trim();
        ensure!(
            val.chars().count() <= 200,
            "한 칸은 최대 200자입니다. 긴 문장은 저장 후 한글에서 편집하세요."
        );
        values[idx] = Some(if val == format!("[{}]", form.slots[idx].label) {
            String::new()
        } else {
            val.to_owned()
        });
    }
    ensure!(
        values.iter().any(Option::is_some),
        "원본 서식에 맞는 입력 항목이 없습니다."
    );
    let missing = values
        .iter()
        .zip(&form.slots)
        .filter(|(v, _)| v.as_ref().is_none_or(String::is_empty))
        .map(|(_, s)| s.label.clone())
        .collect();
    Ok(Document {
        title: rule.name.clone(),
        blocks: vec![],
        missing,
        warnings: vec![],
        inputs: Some(values.into_iter().map(Option::unwrap_or_default).collect()),
    })
}

fn fill(section: &str, form: &Form, values: &[String]) -> Result<String> {
    let xml = roxmltree::Document::parse(section)?;
    let cells = xml
        .descendants()
        .filter(|n| n.tag_name().name() == "tc")
        .collect::<Vec<_>>();
    let mut changes = vec![];
    for (slot, val) in form.slots.iter().zip(values) {
        if val.is_empty() {
            continue;
        }
        let run = if let Some(index) = slot.run {
            xml.descendants()
                .filter(|n| n.tag_name().name() == "t")
                .nth(index)
        } else {
            let c = *cells.get(slot.cell).context("원본 셀 위치가 다릅니다.")?;
            let mut runs = c.descendants().filter(|n| n.tag_name().name() == "t");
            if slot.inline {
                runs.rfind(|n| n.text().is_some_and(|s| !s.trim().is_empty()))
            } else {
                runs.next()
            }
        }
        .context("기입 위치 없음")?;
        let escaped = val
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let range = run.range();
        let raw = &section[range.clone()];
        let replacement = if slot.run.is_some() {
            ensure!(
                run.text() == Some(format!("[{}]", slot.label).as_str()),
                "원본 문단 불일치"
            );
            format!("<hp:t>{escaped}</hp:t>")
        } else if let Some(prefix) = raw.strip_suffix("/>") {
            format!("{prefix}>{escaped}</hp:t>")
        } else {
            let (body, end) = raw.rsplit_once("</").context("셀 XML 형식 오류")?;
            let gap = if slot.inline { "  " } else { "" };
            format!("{body}{gap}{escaped}</{end}")
        };
        changes.push((range, replacement));
    }
    changes.sort_by_key(|(r, _)| r.start);
    let mut s = section.to_owned();
    for (range, content) in changes.into_iter().rev() {
        s.replace_range(range, &content)
    }
    roxmltree::Document::parse(&s)?;
    Ok(s)
}

fn template(id: &str) -> Result<Vec<u8>> {
    let mut zip = ZipArchive::new(Cursor::new(
        include_bytes!("../catalog/originals.zip").as_slice(),
    ))?;
    let mut bytes = Vec::new();
    zip.by_name(&format!("{id}.hwpx"))?
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
pub fn compose(id: &str, values: &[String], requested: Option<u64>) -> Result<(Rendered, Vec<u8>)> {
    let form = get(id)?;
    ensure!(values.len() == form.slots.len(), "입력 항목 개수 불일치");
    let bytes = template(id)?;
    let target = requested.map(|p| p.min(form.pages.saturating_sub(1)));
    if values.iter().all(String::is_empty) {
        let svg = if let Some(page) = target {
            let dir = tempfile::tempdir()?;
            fs::write(dir.path().join("document.hwpx"), &bytes)?;
            crate::render::page_svg(dir.path(), page)?
        } else {
            vec![]
        };
        return Ok((
            Rendered {
                bytes,
                pages: form.pages,
            },
            svg,
        ));
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for idx in 0..zip.len() {
        let mut part = zip.by_index(idx)?;
        if part.name() != "Contents/section0.xml" {
            out.raw_copy_file(part)?;
            continue;
        }
        let mut xml = String::new();
        part.read_to_string(&mut xml)?;
        out.start_file(
            part.name(),
            SimpleFileOptions::default().compression_method(part.compression()),
        )?;
        out.write_all(fill(&xml, form, values)?.as_bytes())?;
    }
    let bytes = out.finish()?.into_inner();
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::write(root.join("document.hwpx"), &bytes)?;
    let (tables, svg) = crate::render::with_tables(root, || {
        rhwp(&["export-svg", "document.hwpx", "-o", "."], root)
    })?;
    let pages = svg["pageCount"].as_u64().context("서식 쪽 수 오류")?;
    ensure!(
        pages == form.pages,
        "쪽 수가 달라졌습니다. 입력을 짧게 줄여 주세요."
    );

    ensure!(
        tables["tableCount"] == form.tables,
        "표 개수가 일치하지 않습니다."
    );
    // Nested cells may be absent from export-tables. Check the rendered text
    // on every page as seen by the user, including text outside tables.
    let mut image = Vec::new();
    ensure!(
        svg["overflowCellLines"].as_u64().unwrap_or(0) <= form.overflow,
        "입력값이 표의 높이를 초과했습니다. 내용을 줄여 주세요."
    );
    let mut text = String::new();
    for page in svg["pages"].as_array().context("쪽 누락")? {
        let raw = fs::read_to_string(root.join(page["path"].as_str().context("미리보기 누락")?))?;
        let xml = roxmltree::Document::parse(&raw)?;
        for t in xml
            .descendants()
            .filter(|n| n.is_text() && n.ancestors().any(|a| a.tag_name().name() == "text"))
        {
            text.extend(t.text().unwrap_or_default().split_whitespace());
        }
        if target.is_some() && page["page"].as_u64() == target {
            image = raw.into_bytes();
        }
    }
    for (slot, value) in form.slots.iter().zip(values) {
        ensure!(
            value.is_empty() || text.contains(&value.split_whitespace().collect::<String>()),
            "{} 입력값을 조판 결과에서 확인하지 못했습니다.",
            slot.label
        );
    }
    ensure!(target.is_none() || !image.is_empty(), "미리보기 쪽 누락");
    Ok((Rendered { bytes, pages }, image))
}
// Identify a bundle by its header, then require exact agreement with the
// re-filled section. External edits outside our slots use the generic reader.
pub fn recover<R: Read + std::io::Seek>(doc: &mut ZipArchive<R>) -> Result<Option<String>> {
    let crc = doc.by_name("Contents/header.xml")?.crc32();
    let mut matches = crate::rules()
        .into_iter()
        .filter(|r| r.origin.is_some() && get(&r.id).is_ok_and(|f| f.header_crc == crc))
        .peekable();
    if matches.peek().is_none() {
        return Ok(None);
    }
    let mut actual = String::new();
    doc.by_name("Contents/section0.xml")?
        .take(16_000_001)
        .read_to_string(&mut actual)?;
    ensure!(actual.len() <= 16_000_000, "XML 크기 제한");
    let parsed = roxmltree::Document::parse(&actual)?;
    let runs = parsed
        .descendants()
        .filter(|n| n.tag_name().name() == "t")
        .collect::<Vec<_>>();
    'candidate: for rule in matches {
        let form = get(&rule.id)?;
        let mut base = ZipArchive::new(Cursor::new(template(&rule.id)?))?;
        if base.len() != doc.len() {
            continue;
        }
        for name in base.file_names().map(str::to_owned).collect::<Vec<_>>() {
            if name == "Contents/section0.xml" {
                continue;
            }
            if base.by_name(&name)?.crc32() != doc.by_name(&name)?.crc32() {
                continue 'candidate;
            }
        }
        let mut raw = String::new();
        base.by_name("Contents/section0.xml")?
            .read_to_string(&mut raw)?;
        let orig = roxmltree::Document::parse(&raw)?;
        let prior = orig
            .descendants()
            .filter(|n| n.tag_name().name() == "t")
            .collect::<Vec<_>>();
        let mut vals = vec![];
        let mut md = format!("# {}\n\n", rule.name);
        for slot in &form.slots {
            let pos = slot.text_index;
            let Some(run) = runs.get(pos) else {
                continue 'candidate;
            };
            let old = prior[pos].text().unwrap_or_default();
            let new = run.text().unwrap_or_default();
            let value = if old == new {
                ""
            } else if slot.run.is_some() {
                new
            } else {
                let Some(t) = new.strip_prefix(old) else {
                    continue 'candidate;
                };
                t.trim()
            };
            if value.contains(['\r', '\n']) || value.chars().count() > 200 {
                continue 'candidate;
            }
            vals.push(value.to_string());
            let label = &slot.label;
            let show = if value.is_empty() {
                format!("[{label}]")
            } else {
                value.to_string()
            };
            md.push_str(&format!("- {label}: {show}\n"));
        }
        if fill(&raw, form, &vals)? == actual
            && parse(&md, &rule).is_ok_and(|d| d.inputs.as_ref() == Some(&vals))
        {
            return Ok(Some(md));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "rhwp v0.8.6"]
    fn stored_templates_preserve_originals() -> Result<()> {
        let mut count = 0;
        let mut failed = 0;
        for rule in crate::rules().into_iter().filter(|r| r.origin.is_some()) {
            let form = get(&rule.id)?;
            let orig = parse(&rule.starter, &rule)?;
            assert_eq!(orig.missing, rule.sections);
            let sample = Rendered::create(&orig, &rule)?;
            ensure!(sample.bytes == template(&rule.id)?);
            ensure!(parse("원고 유실 방지", &rule).is_err());
            let vals = (0..form.slots.len())
                .map(|i| format!("가{i:02}"))
                .collect::<Vec<_>>();
            let mut source = String::from("# 사용자 원고\n\n서식에 넣지 않는 메모\n\n");
            for (key, val) in rule.sections.iter().zip(&vals) {
                source.push_str(&format!("- **{key}**: {val}\n"))
            }
            let mapping = crate::matching::analyze(&source, &rule, &Default::default())?;
            let mapped = parse(&mapping.text, &rule)?.inputs.unwrap();
            ensure!(mapped == vals, "{} 원고 매칭 실패", rule.id);
            if let Err(e) = compose(&rule.id, &mapped, Some(0)).and_then(|(file, svg)| {
                ensure!(svg.starts_with(b"<svg"));
                let mut doc = ZipArchive::new(Cursor::new(file.bytes))?;
                let md = recover(&mut doc)?.context("원고 복원 실패")?;
                ensure!(parse(&md, &rule)?.inputs == Some(vals), "입력값 불일치");
                Ok(())
            }) {
                eprintln!("FAILED {} {} {e:#}", rule.id, rule.name);
                failed += 1;
            }
            count += 1;
        }
        assert_eq!(count, 317);
        assert_eq!(failed, 0);
        Ok(())
    }
}
