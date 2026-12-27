//! Extend the known rhwp 0.8.6 scaffold with editable Hangul styles.
use crate::markdown::{Block, Document, Layout, Rule};
use anyhow::{Context, Result, ensure};
use roxmltree::Node;

fn element(xml: &str, tag: &str, id: usize) -> Result<String> {
    let start = xml
        .find(&format!("<hh:{tag} id=\"{id}\""))
        .context("스타일 누락")?;
    let end = format!("</hh:{tag}>");
    let n = xml[start..].find(&end).context("스타일 끝 누락")?;
    Ok(xml[start..start + n + end.len()].to_owned())
}

pub fn header(mut xml: String, rule: &Rule) -> Result<String> {
    let body = element(&xml, "charPr", 0)?;
    let bold = element(&xml, "charPr", 3)?;
    let mut chars = String::new();
    for (id, size, weight, col) in [
        (4, 13, true, "#FFFFFF"),
        (5, 11, true, "#17253D"),
        (6, 11, false, "#18202A"),
        (7, 15, true, "#17253D"),
        (8, 10, false, "#20262F"),
    ] {
        let base = if weight { &bold } else { &body };
        chars += &base
            .replacen(
                if weight { r#"id="3""# } else { r#"id="0""# },
                &format!(r#"id="{id}""#),
                1,
            )
            .replace(
                &format!(r#"height="{}00""#, rule.body),
                &format!(r#"height="{size}00""#),
            )
            .replace("#000000", col);
    }
    xml = xml
        .replace(
            r#"<hh:charProperties itemCnt="4">"#,
            r#"<hh:charProperties itemCnt="9">"#,
        )
        .replace("</hh:charProperties>", &(chars + "</hh:charProperties>"));
    let border = element(&xml, "borderFill", 2)?;
    let mut fills = String::new();
    for (id, color, line) in [
        (4, "#FFFBE0", "#756B48"),
        (5, rule.color.as_str(), rule.color.as_str()),
        (6, "#EFF2F6", "#DCE2EA"),
        (7, "#F2F3F5", "#202830"),
        (8, "#FFFFFF", "#ABB4C0"),
    ] {
        let mut x = border
            .replacen(r#"id="2""#, &format!(r#"id="{id}""#), 1)
            .replace("#000000", line);
        if id == 7 {
            for side in ["left", "right"] {
                x = x.replace(
                    &format!(r#"<hh:{side}Border type="SOLID""#),
                    &format!(r#"<hh:{side}Border type="NONE""#),
                );
            }
            x = x.replace("0.12 mm", "0.5 mm");
        }
        fills+=&x.replace("</hh:borderFill>",&format!(r##"<hc:fillBrush><hc:winBrush faceColor="{color}" hatchColor="#000000" alpha="0"/></hc:fillBrush></hh:borderFill>"##));
    }
    xml = xml
        .replace(
            r#"<hh:borderFills itemCnt="3">"#,
            r#"<hh:borderFills itemCnt="8">"#,
        )
        .replace("</hh:borderFills>", &(fills + "</hh:borderFills>"));
    let center = element(&xml, "paraPr", 1)?;
    let right = center
        .replacen(r#"id="1""#, r#"id="9""#, 1)
        .replace("CENTER", "RIGHT");
    let cell = center.replacen(r#"id="1""#, r#"id="10""#, 1);
    if !matches!(rule.layout, Layout::Plain) {
        let title = center.replace(
            r#"<hh:border borderFillIDRef="1""#,
            r#"<hh:border borderFillIDRef="7""#,
        );
        xml = xml.replace(&center, &title);
    }
    xml = xml
        .replace(
            r#"<hh:paraProperties itemCnt="9">"#,
            r#"<hh:paraProperties itemCnt="11">"#,
        )
        .replace(
            "</hh:paraProperties>",
            &(right + &cell + "</hh:paraProperties>"),
        )
        .replace("</hh:refList>", "<!--md2gov-v2--></hh:refList>");
    Ok(xml)
}
fn tag(n: Node, name: &str) -> bool {
    n.tag_name().name() == name
}
fn adjust(cell: &str, key: &str, value: usize) -> String {
    let start = format!("{key}=\"");
    if let Some((before, rest)) = cell.split_once(&start)
        && let Some((_, tail)) = rest.split_once('"')
    {
        return format!("{before}{start}{value}\"{tail}");
    }
    cell.into()
}

// Reserve a minimum share for short labels, then give more of the line
// to long Korean descriptions. Keep wide spreadsheets at their original width.
fn grid_widths(width: usize, rows: &[Vec<String>]) -> Vec<usize> {
    let cols = rows[0].len();
    if !(2..=5).contains(&cols) {
        return Vec::new();
    }
    let weights: Vec<usize> = (0..cols)
        .map(|i| {
            rows.iter()
                .map(|row| {
                    row[i]
                        .chars()
                        .take(56)
                        .map(|c| if c.is_ascii() { 1 } else { 2 })
                        .sum::<usize>()
                })
                .max()
                .unwrap_or(0)
                .clamp(10, 48)
        })
        .collect();
    let total = weights.iter().sum::<usize>();
    let base = width / cols / 2;
    let mut widths: Vec<_> = weights
        .iter()
        .map(|w| base + (width - base * cols) * w / total)
        .collect();
    widths[cols - 1] += width - widths.iter().sum::<usize>();
    widths
}

fn design_table(xml: &str, t: Node, kind: &str, rows: &[Vec<String>]) -> Result<String> {
    let mut s = xml[t.range()].to_owned();
    let width = t
        .children()
        .find(|n| tag(*n, "sz"))
        .and_then(|n| n.attribute("width"))
        .context("표 너비 없음")?
        .parse::<usize>()?;
    let widths = if kind == "grid" {
        grid_widths(width, rows)
    } else {
        vec![]
    };
    let mut changes = vec![];
    for (i, tr) in t.children().filter(|n| tag(*n, "tr")).enumerate() {
        for (j, tc) in tr.children().filter(|n| tag(*n, "tc")).enumerate() {
            let (fill, font, center) = match kind {
                "band" if j == 0 => (5, 4, true),
                "band" => (6, 7, false),
                "summary" => (4, 0, false),
                "attach" if j == 0 => (5, 4, true),
                "attach" => (8, 0, false),
                "toc" | "frame" if i == 0 => (6, 5, true),
                "toc" | "frame" | "note" => (8, 0, false),
                "flow" if i == 0 || i + 1 == rows.len() => (3, 5, true),
                "flow" => (8, if rows[0].len() == 5 { 8 } else { 6 }, false),
                _ if i == 0 => (3, 5, true),
                _ => (2, 0, false),
            };
            let mut cell = xml[tc.range()].to_owned();
            if i == 0 && j == 0 {
                cell = cell.replacen(r#"name="""#, &format!(r#"name="md2gov-{kind}""#), 1);
            }
            cell = adjust(&cell, "borderFillIDRef", fill);
            cell = adjust(&cell, "charPrIDRef", font);
            if i == 0 && kind == "grid" {
                cell = adjust(&cell, "header", 1);
            }
            if center {
                cell = adjust(&cell, "paraPrIDRef", 10);
            }
            if let Some(&w) = widths.get(j) {
                cell = adjust(&cell, "width", w);
            }
            if kind == "band" || kind == "attach" {
                let first = if kind == "band" { 4800 } else { 6800 };
                let w = if j == 0 { first } else { width - first };
                cell = adjust(&cell, "width", w);
                cell = adjust(&cell, "horzsize", w - 1020);
            }
            let pad = if kind == "flow" { 240 } else { 510 };
            cell = cell
                .replace(
                    r#"height="282"/>"#,
                    &format!(r#"height="{}"/>"#, if kind == "flow" { 1700 } else { 2500 }),
                )
                .replace(
                    r#"top="141" bottom="141""#,
                    &format!(r#"top="{pad}" bottom="{pad}""#),
                );
            if kind == "flow" {
                cell = cell.replace(r#"left="510" right="510""#, r#"left="200" right="200""#);
            }
            changes.push((tc.range(), cell));
        }
    }
    // Rewrite from the end so all input offsets remain valid.
    for (r, text) in changes.into_iter().rev() {
        s.replace_range(r.start - t.range().start..r.end - t.range().start, &text);
    }
    let pad = if kind == "flow" { 240 } else { 510 };
    s = s.replace(
        r#"top="141" bottom="141""#,
        &format!(r#"top="{pad}" bottom="{pad}""#),
    );
    if kind == "flow" {
        s = s.replace(r#"left="510" right="510""#, r#"left="200" right="200""#);
    }
    if kind == "grid" {
        s = s.replace(
            r#"pageBreak="NONE" repeatHeader="0""#,
            r#"pageBreak="CELL" repeatHeader="1""#,
        );
    }
    Ok(s)
}

pub fn section(xml: &str, doc: &Document) -> Result<String> {
    let tree = roxmltree::Document::parse(xml)?;
    let mut designs = doc.blocks.iter().filter_map(|b| match b {
        Block::Table { rows, design } => Some((*design, rows)),
        _ => None,
    });
    let mut result = String::new();
    let mut pos = 0;
    for p in tree.root_element().children().filter(|n| tag(*n, "p")) {
        result += &xml[pos..p.range().start];
        let mut part = xml[p.range()].to_owned();
        if let Some(t) = p.descendants().find(|n| tag(*n, "tbl")) {
            let (design, rows) = designs.next().context("표 매핑 누락")?;
            let styled = design_table(xml, t, design, rows)?;
            part.replace_range(
                t.range().start - p.range().start..t.range().end - p.range().start,
                &styled,
            );
        } else if let Some(text) = p
            .descendants()
            .find(|n| tag(*n, "t"))
            .and_then(|n| n.text())
            && ["날짜:", "일자:", "담당:"]
                .iter()
                .any(|prefix| text.starts_with(prefix))
            && p.attribute("paraPrIDRef") == Some("0")
        {
            part = adjust(&part, "paraPrIDRef", 9);
            part = adjust(&part, "charPrIDRef", 6);
        }
        result += &part;
        pos = p.range().end;
    }
    ensure!(designs.next().is_none(), "표 생성 누락");
    result += &xml[pos..];
    // Scaffold caches one 10pt line per paragraph before applying fonts,
    // spacing and table styles. Reflow both the body and cells together so
    // the page breaker sees the same heights as the renderer.
    let mut reflow = String::with_capacity(result.len());
    let mut parts = result.split("<hp:linesegarray>");
    reflow.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let (_, body) = part
            .split_once("</hp:linesegarray>")
            .context("줄 배치 정보 오류")?;
        reflow.push_str(body);
    }
    Ok(reflow)
}
