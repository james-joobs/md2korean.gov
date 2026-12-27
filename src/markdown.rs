use anyhow::{Result, bail, ensure};
use pulldown_cmark::{Event as E, Options, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(rename_all = "lowercase")]
pub enum Number {
    Decimal,
    Roman,
    Box,
}
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    Plain,
    Band,
    Training,
}
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct Rule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Value>,
    #[serde(default)]
    pub layout: Layout,
    #[serde(default)]
    pub starter: String,
    pub id: String,
    pub agency: String,
    pub name: String,
    pub number: Number,
    pub bullet: String,
    pub body: u8,
    pub title: u8,
    pub color: String,
    pub sections: Vec<String>,
}
pub fn rules() -> Vec<Rule> {
    let mut result = read_pack(include_str!("../catalog/rules.json")).expect("서식 목록 오류");
    let originals: Vec<Rule> = crate::catalog::unpack(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/originals.deflate"
    )))
    .expect("원본 서식 오류");
    result.extend(originals);
    result
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Block {
    Paragraph {
        text: String,
    },
    Heading {
        level: usize,
        text: String,
    },
    Table {
        rows: Vec<Vec<String>>,
        #[serde(skip)]
        design: &'static str,
    },
}
#[derive(Debug)]
pub struct Document {
    pub inputs: Option<Vec<String>>,
    pub title: String,
    pub blocks: Vec<Block>,
    pub missing: Vec<String>,
    pub warnings: Vec<String>,
}

impl Document {
    pub fn table_count(&self, r: &Rule) -> usize {
        r.origin
            .as_ref()
            .and_then(|o| o["tables"].as_u64())
            .map_or_else(|| self.tables().count(), |n| n as usize)
    }
    pub fn spec(&self) -> Value {
        json!({"version":"1","font":"함초롬바탕","title":self.title,"blocks":self.blocks})
    }
    pub fn tables(&self) -> impl Iterator<Item = &Vec<Vec<String>>> {
        self.blocks.iter().filter_map(|b| {
            if let Block::Table { rows, .. } = b {
                Some(rows)
            } else {
                None
            }
        })
    }
}

fn marked(s: &str) -> bool {
    let token = s.split_whitespace().next().unwrap_or("");
    let number = token.trim_end_matches(['.', ')']);
    (number != token
        && (number.parse::<u32>().is_ok()
            || (number.chars().count() == 1
                && "가나다라마바사아자차카타파하ⅠⅡⅢⅣⅤⅥⅦⅧⅨⅩ".contains(number))))
        || s.starts_with([
            '□', '■', '○', '①', '②', '③', '④', '⑤', '⑥', '⑦', '⑧', '⑨', '⑩',
        ])
}

fn prefix(kind: &Number, level: usize, n: usize) -> String {
    if level == 1 {
        match kind {
            Number::Box => return "□".into(),
            Number::Roman => {
                if let Some(c) = "ⅠⅡⅢⅣⅤⅥⅦⅧⅨⅩⅪⅫ".chars().nth(n - 1) {
                    return format!("{c}.");
                }
            }
            _ => {}
        }
    } else if level == 2 {
        if let Some(c) = "가나다라마바사아자차카타파하".chars().nth(n - 1) {
            return format!("{c}.");
        }
    } else {
        return format!("{n})");
    }
    format!("{n}.")
}
fn flush(blocks: &mut Vec<Block>, line: &mut String) {
    if !line.trim().is_empty() {
        blocks.push(Block::Paragraph {
            text: line.trim_end().into(),
        });
    }
    line.clear()
}
fn compact(s: &str) -> String {
    s.split_whitespace().collect()
}

// Sentinel characters only cross the trusted scaffold boundary for body paragraphs.
pub const BOLD_ON: char = '\u{e010}';
pub const BOLD_OFF: char = '\u{e011}';

pub fn parse(md: &str, rule: &Rule) -> Result<Document> {
    ensure!(md.len() <= 2_000_000, "입력 파일은 2 MB 이하여야 합니다.");
    ensure!(!md.trim().is_empty(), "Markdown을 입력하세요.");
    ensure!(
        !md.chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t')),
        "지원하지 않는 제어 문자가 있습니다."
    );
    ensure!(
        !md.contains([BOLD_ON, BOLD_OFF]) && !rule.bullet.contains([BOLD_ON, BOLD_OFF]),
        "지원하지 않는 사용자 정의 기호가 있습니다."
    );
    if rule.origin.is_some() {
        return crate::forms::parse(md.trim_start_matches('\u{feff}'), rule);
    }
    let (normalized, extra) = crate::blocks::normalize(md.trim_start_matches('\u{feff}'), rule)?;
    let md = normalized.as_str();
    let mut blocks = Vec::new();
    let mut title = String::new();
    let mut line = String::new();
    let mut lists: Vec<Option<u64>> = vec![];
    let mut rows: Vec<Vec<String>> = vec![];
    let mut counters = [0usize; 6];
    let mut quote = 0;
    let mut code = false;
    let mut in_cell = false;
    let mut in_heading = false;
    let mut bold = 0usize;
    let mut warnings = vec![];
    let mut link = String::new();
    let options = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS;
    let mut headings = String::new();
    for e in Parser::new_ext(md.trim_start_matches('\u{feff}'), options) {
        match e {
            E::Start(Tag::Heading { .. }) => {
                flush(&mut blocks, &mut line);
                in_heading = true;
            }
            E::Start(Tag::Strong) if !in_heading && !in_cell => {
                if bold == 0 {
                    line.push(BOLD_ON);
                }
                bold += 1;
            }
            E::End(TagEnd::Strong) if bold > 0 => {
                bold -= 1;
                if bold == 0 {
                    line.push(BOLD_OFF);
                }
            }
            E::End(TagEnd::Heading(h)) => {
                in_heading = false;
                let s = line.trim().to_string();
                line.clear();
                if s.is_empty() {
                    continue;
                }
                if h as usize == 1 && title.is_empty() && blocks.is_empty() {
                    title = s;
                    continue;
                }
                let level = (h as usize - 1).max(1);
                counters[level - 1] += 1;
                counters[level..].fill(0);
                headings.push_str(&compact(&s));
                headings.push('\n');
                let text = if marked(&s) {
                    s
                } else {
                    format!("{}  {s}", prefix(&rule.number, level, counters[level - 1]))
                };
                blocks.push(Block::Heading { level, text });
            }
            E::Start(Tag::List(start)) => {
                flush(&mut blocks, &mut line);
                lists.push(start);
            }
            E::End(TagEnd::List(_)) => {
                lists.pop();
            }
            E::Start(Tag::Item) => {
                flush(&mut blocks, &mut line);
                let depth = lists.len();
                let marker = match lists.last_mut() {
                    Some(Some(i)) => {
                        let s = if depth == 1 {
                            format!("{}.", *i)
                        } else {
                            format!("{})", *i)
                        };
                        *i += 1;
                        s
                    }
                    _ if depth > 1 => "-".into(),
                    _ => rule.bullet.clone(),
                };
                line = format!("{}{marker}  ", "  ".repeat(depth.saturating_sub(1).min(12)));
            }
            E::End(TagEnd::Item | TagEnd::Paragraph) => flush(&mut blocks, &mut line),
            E::Start(Tag::BlockQuote(_)) => {
                flush(&mut blocks, &mut line);
                quote += 1;
            }
            E::End(TagEnd::BlockQuote(_)) => quote -= 1,
            E::Start(Tag::Paragraph) if quote > 0 && line.is_empty() => line.push_str("※ "),
            E::Start(Tag::CodeBlock(_)) => {
                flush(&mut blocks, &mut line);
                code = true;
            }
            E::End(TagEnd::CodeBlock) => {
                code = false;
                flush(&mut blocks, &mut line);
            }
            E::Start(Tag::Table(_)) => flush(&mut blocks, &mut line),
            E::Start(Tag::TableHead | Tag::TableRow) => rows.push(Vec::new()),
            E::Start(Tag::TableCell) => in_cell = true,
            E::End(TagEnd::TableCell) => {
                rows.last_mut().unwrap().push(line.trim().into());
                line.clear();
                in_cell = false;
            }
            E::End(TagEnd::Table) => {
                ensure!(
                    rows.len() <= 500 && rows[0].len() <= 20,
                    "표는 최대 500행, 20열까지 지원합니다."
                );
                blocks.push(Block::Table {
                    rows: std::mem::take(&mut rows),
                    design: "grid",
                });
            }
            E::Text(t) if code => {
                for part in t.lines() {
                    line.push_str(part);
                    flush(&mut blocks, &mut line);
                }
            }
            E::Text(t) | E::Code(t) => {
                ensure!(
                    !t.contains([BOLD_ON, BOLD_OFF]),
                    "지원하지 않는 사용자 정의 기호가 있습니다."
                );
                line.push_str(&t);
            }
            E::Start(Tag::Link { dest_url, .. }) => link = dest_url.into_string(),
            E::End(TagEnd::Link) => {
                if !line.ends_with(&link) {
                    line.push_str(&format!(" ({link})"));
                }
                link.clear();
            }
            E::Start(Tag::Image { .. }) => {
                line.push_str("[그림: ");
                warnings.push("그림은 대체 텍스트로만 표시합니다.".to_string());
            }
            E::End(TagEnd::Image) => line.push(']'),
            E::SoftBreak => line.push(' '),
            E::HardBreak if in_cell => line.push(' '),
            E::HardBreak => {
                if bold > 0 {
                    line.push(BOLD_OFF);
                }
                flush(&mut blocks, &mut line);
                if bold > 0 {
                    line.push(BOLD_ON);
                }
            }
            E::TaskListMarker(b) => line.push_str(if b { "☑ " } else { "☐ " }),
            E::Html(t) | E::InlineHtml(t) => {
                line.push_str(&t);
                warnings.push("HTML은 실행하지 않고 글자로 표시합니다.".into());
            }
            E::Rule => {
                flush(&mut blocks, &mut line);
                blocks.push(Block::Paragraph {
                    text: "──────────".into(),
                });
            }
            _ => {}
        }
    }
    flush(&mut blocks, &mut line);
    let blocks = crate::blocks::expand(blocks, extra, rule)?;
    if title.is_empty() {
        if blocks.is_empty() {
            bail!("변환할 내용이 없습니다.")
        }
        title = rule.name.clone();
        warnings.push("첫 줄에 # 제목이 없어 서식 이름을 사용했습니다.".into());
    }
    warnings.sort();
    warnings.dedup();
    let missing = rule
        .sections
        .iter()
        .filter(|s| !headings.contains(&compact(s)))
        .cloned()
        .collect();
    Ok(Document {
        inputs: None,
        title,
        blocks,
        missing,
        warnings,
    })
}

pub fn read_pack(input: &str) -> Result<Vec<Rule>> {
    let pack: Vec<Rule> = serde_json::from_str(input)?;
    ensure!(
        (1..=500).contains(&pack.len()),
        "서식은 1~500개까지 불러올 수 있습니다."
    );
    let mut ids = std::collections::HashSet::new();
    for rule in &pack {
        ensure!(
            rule.starter.len() <= 100_000
                && !rule.id.is_empty()
                && ids.insert(&rule.id)
                && rule
                    .id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
            "잘못되었거나 중복된 서식 ID"
        );
        ensure!(
            (9..=16).contains(&rule.body)
                && (14..=26).contains(&rule.title)
                && rule.color.len() == 7
                && rule.color.starts_with('#')
                && rule.color[1..].bytes().all(|c| c.is_ascii_hexdigit()),
            "글자 크기 또는 색상 오류"
        );
        ensure!(
            rule.sections.len() <= 50
                && rule.bullet.chars().count() <= 3
                && [&rule.name, &rule.agency, &rule.bullet]
                    .into_iter()
                    .chain(&rule.sections)
                    .all(|t| !t.trim().is_empty()
                        && t.len() <= 180
                        && !t.chars().any(char::is_control)),
            "서식 이름·기관·권장 항목·글머리표를 확인하세요."
        );
    }
    Ok(pack)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn md_rules_and_numbering() {
        let r = rules();
        let doc=parse("\u{feff}# A & **B**\r\n\r\n## 사업 개요\n### 세부\n- 항목\n  - 하위\n\n## 2. 지원 대상\n\n> 안내\n\n3. [사이트](https://example.com)",&r[2]).unwrap();
        assert_eq!(doc.title, "A & B");
        let blocks = doc.spec()["blocks"].clone();
        let lines: Vec<_> = blocks
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["text"].as_str().unwrap())
            .collect();
        assert_eq!(
            lines,
            [
                "1.  사업 개요",
                "가.  세부",
                "□  항목",
                "  -  하위",
                "2. 지원 대상",
                "※ 안내",
                "3.  사이트 (https://example.com)"
            ]
        );
        assert_eq!(doc.missing, ["지원 내용", "신청 방법", "문의처"]);
    }
    #[test]
    fn missing_title_preserves_first_paragraph() {
        let doc = parse(
            "본문\n\n| 이름 | 값 |\n|---|---|\n| 예시 | 가\\|나 |\n",
            &rules()[0],
        )
        .unwrap();
        assert_eq!(doc.spec()["blocks"][0]["text"], "본문");
        assert_eq!(doc.tables().next().unwrap()[1][1], "가|나");
        assert_eq!(doc.warnings.len(), 1);
    }
    #[test]
    fn images_remain_local_and_inert() {
        let doc = parse("# 제목\n![로고](https://example.org/logo.png)", &rules()[0]).unwrap();
        assert_eq!(doc.spec()["blocks"][0]["text"], "[그림: 로고]");
        assert_eq!(doc.warnings.len(), 1);
    }
    #[test]
    fn rejects_invalid_data() {
        for s in ["", " \t\n", "abc\0def"] {
            assert!(parse(s, &rules()[0]).is_err())
        }
        let mut pack = rules();
        pack[0].color = "\"/>".into();
        assert!(read_pack(&serde_json::to_string(&pack).unwrap()).is_err());
        assert!(read_pack("[]").is_err());
    }
    #[test]
    fn template_switch_is_deterministic() {
        let r = rules();
        let md = "# 제목\n## 첫째\n## 둘째";
        assert_eq!(
            parse(md, &r[0]).unwrap().spec()["blocks"][1]["text"],
            "Ⅱ.  둘째"
        );
        assert_eq!(
            parse(md, &r[3]).unwrap().spec()["blocks"][1]["text"],
            "□  둘째"
        );
        assert_eq!(
            parse(md, &r[0]).unwrap().spec(),
            parse(md, &r[0]).unwrap().spec()
        );
    }
}
