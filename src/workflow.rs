//! Offline, deterministic assembly. Only the curated catalog supplies prose.
//! Values that cannot be inferred stay as explicit editor prompts.
#[path = "advice.rs"]
pub mod advice;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::OnceLock};

#[derive(Deserialize, Serialize)]
pub struct Workflow {
    id: String,
    name: String,
    style: String,
    suffix: String,
    labels: [String; 7],
    topics: Vec<[String; 3]>,
    targets: Vec<[String; 2]>,
    modes: Vec<[String; 2]>,
    background: String,
    effect: String,
    admin: String,
    follow: String,
    attachment: String,
    cost: String,
    purpose: String,
    focus: Vec<[String; 2]>,
    blocks: Vec<Section>,
    defaults: Vec<String>,
}
#[derive(Deserialize, Serialize)]
struct Section {
    id: String,
    heading: String,
    body: String,
    terms: Vec<String>,
}
pub fn catalog() -> &'static [Workflow] {
    static BOOK: OnceLock<Vec<Workflow>> = OnceLock::new();
    BOOK.get_or_init(|| {
        serde_json::from_str(include_str!("../catalog/workflows.json"))
            .expect("업무별 문구 목록 오류")
    })
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    pub job: String,
    topic: usize,
    target: usize,
    custom_target: String,
    mode: usize,
    title: String,
    date: String,
    time: String,
    place: String,
    owner: String,
    basis: String,
    notes: String,
    attachment: String,
    costs: Vec<Cost>,
    blocks: Option<Vec<String>>,
}
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Cost {
    name: String,
    price: String,
    quantity: String,
}
#[derive(Serialize)]
pub struct Draft {
    pub text: String,
    pub title: String,
    pub sections: Vec<String>,
    pub total: Option<String>,
    pub prompts: Vec<String>,
}

// Gregorian calendar, Sunday = 0. No locale, time zone or network lookup.
fn schedule(date: &str, time: &str, label: &str) -> Result<String> {
    let mut out = if date.is_empty() {
        format!("[{label}]")
    } else {
        let parts = date
            .split('-')
            .map(str::parse::<u32>)
            .collect::<Result<Vec<_>, _>>()
            .context("날짜 형식을 확인하세요.")?;
        let &[y, m, d] = parts.as_slice() else {
            anyhow::bail!("날짜 형식을 확인하세요.")
        };
        ensure!(
            (1..=9999).contains(&y) && (1..=12).contains(&m),
            "연도와 월을 확인하세요."
        );
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let days = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        let index = m as usize - 1;
        ensure!(d > 0 && d <= days[index], "해당 월에 없는 날짜입니다.");
        let year = y - u32::from(m < 3);
        let week = (year + year / 4 - year / 100
            + year / 400
            + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][index]
            + d)
            % 7;
        let day = ["일", "월", "화", "수", "목", "금", "토"][week as usize];
        format!("{y}. {m}. {d}.({day})")
    };
    if !time.is_empty() {
        ensure!(
            time.len() == 5
                && time.as_bytes()[2] == b':'
                && time
                    .bytes()
                    .enumerate()
                    .all(|(i, b)| i == 2 || b.is_ascii_digit())
                && &time[..2] < "24"
                && &time[3..] < "60",
            "시각을 확인하세요."
        );
        out.push(' ');
        out.push_str(time);
    }
    Ok(out)
}
fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',')
        }
        out.push(c)
    }
    out
}
fn korean(mut won: u64) -> String {
    if won == 0 {
        return "영".into();
    }
    let mut out = String::new();
    for unit in ["", "만", "억", "조"] {
        let mut part = won % 10000;
        if part > 0 {
            let mut block = unit.to_string();
            for place in ["", "십", "백", "천"] {
                let d = (part % 10) as usize;
                if d != 0 {
                    block = format!(
                        "{}{place}{block}",
                        ["", "일", "이", "삼", "사", "오", "육", "칠", "팔", "구"][d]
                    );
                }
                part /= 10;
            }
            out = block + &out;
        }
        won /= 10000;
    }
    out
}
fn numeric(s: &str) -> Result<u64> {
    let s = s.trim();
    let digits = s.replace(',', "");
    ensure!(
        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()),
        "단가와 수량은 정수로 입력하세요."
    );
    let n = digits
        .parse::<u64>()
        .context("금액 또는 수량이 너무 큽니다.")?;
    ensure!(
        !s.contains(',') || grouped(n) == s,
        "금액이나 수량의 쉼표 위치를 확인하세요."
    );
    Ok(n)
}
fn line(s: &str) -> Result<String> {
    ensure!(
        s.chars().count() <= 180 && !s.chars().any(char::is_control),
        "각 항목은 줄바꿈 없이 180자 이내로 입력하세요."
    );
    let mut out = String::new();
    for c in s.trim().chars() {
        if "\\|*_[]<>~&`#!".contains(c) {
            out.push('\\')
        }
        out.push(c);
    }
    Ok(out)
}
fn budget(costs: &[Cost], label: &str) -> Result<(String, Option<String>)> {
    ensure!(
        costs.len() <= 20,
        "예산은 20개 항목까지 추가할 수 있습니다."
    );
    let mut rows = String::new();
    let mut total = 0u64;
    for (i, c) in costs.iter().enumerate() {
        if c.price.trim().is_empty()
            && c.name.trim().is_empty()
            && matches!(c.quantity.trim(), "" | "1")
        {
            continue;
        }
        let price =
            numeric(&c.price).with_context(|| format!("예산 {}행의 단가를 확인하세요.", i + 1))?;
        let qty = numeric(&c.quantity)
            .with_context(|| format!("예산 {}행의 수량을 확인하세요.", i + 1))?;
        ensure!(
            qty > 0 && qty <= 999999,
            "수량은 1~999,999 사이로 입력하세요."
        );
        let amount = price
            .checked_mul(qty)
            .context("금액 범위를 초과했습니다.")?;
        total = total
            .checked_add(amount)
            .filter(|v| *v < 10_000_000_000_000_000)
            .context("예산 합계는 1경 원 미만으로 입력하세요.")?;
        let name = if c.name.trim().is_empty() {
            label.to_string()
        } else {
            line(&c.name)?
        };
        rows += &format!(
            "| {name} | {} | {} | {} |\n",
            grouped(price),
            grouped(qty),
            grouped(amount)
        );
    }
    if rows.is_empty() {
        return Ok(("- [소요 예산]".into(), None));
    }
    let num = grouped(total);
    let md = format!(
        "- 금{num}원(금{}원)\n\n| 항목 | 단가(원) | 수량 | 금액(원) |\n|---|---|---|---|\n{rows}| 합계 | — | — | {num} |",
        korean(total)
    );
    Ok((md, Some(format!("{num}원"))))
}
// Expand only tokens in the catalog. An input value containing another
// token (for example an email address) is never interpreted as a directive.
fn expand(template: &str, values: &[(&str, &str)]) -> Result<String> {
    let mut parts = template.split('@');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let n = part.bytes().take_while(u8::is_ascii_alphabetic).count();
        let (key, rest) = part.split_at(n);
        let (_, value) = values
            .iter()
            .find(|(k, _)| *k == key)
            .context("문단 변수 오류")?;
        out.push_str(value);
        out.push_str(rest);
    }
    Ok(out)
}
pub fn assemble(input: &Input) -> Result<Draft> {
    let w = catalog()
        .iter()
        .find(|w| w.id == input.job)
        .context("업무 유형을 선택하세요.")?;
    let [subject, purpose, activity] = w.topics.get(input.topic).context("주제를 선택하세요.")?;
    let [method, action] = w.modes.get(input.mode).context("진행 방식을 선택하세요.")?;
    let [overview, detail, follow, when, where_, who, how] = &w.labels;
    let (audience, task) = if input.target == w.targets.len() {
        let v = line(&input.custom_target)?;
        (if v.is_empty() { format!("[{who}]") } else { v }, None)
    } else {
        let [target, note] = w.targets.get(input.target).context("대상을 선택하세요.")?;
        (target.clone(), Some(note))
    };
    let title = if input.title.trim().is_empty() {
        format!("{subject} {}", w.suffix)
    } else {
        input.title.trim().to_string()
    };
    let mut text = format!("# {}\n", line(&title)?);
    if !input.owner.trim().is_empty() {
        text += &format!("\n담당: {}\n", line(&input.owner)?);
    }
    let enabled = input.blocks.as_deref().unwrap_or(&w.defaults);
    let owner = if input.owner.trim().is_empty() {
        "[담당 부서]".to_string()
    } else {
        line(&input.owner)?
    };
    let place = if input.place.trim().is_empty() {
        format!("[{where_}]")
    } else {
        line(&input.place)?
    };
    ensure!(!enabled.is_empty(), "문단을 한 개 이상 선택하세요.");
    let mut seen = HashSet::new();
    let mut sections = vec![];
    let mut total = None;
    for id in enabled {
        ensure!(seen.insert(id), "같은 문단이 중복되었습니다.");
        let (heading, body): (&str, String) = match id.as_str() {
            "background" => ("추진 배경", format!("- {}", w.background)),
            "purpose" => (&w.purpose, format!("- {purpose}")),
            "basis" => (
                "추진 근거",
                if input.basis.trim().is_empty() {
                    "- [법령 또는 내부 문서명과 번호]".into()
                } else {
                    format!("- {}", line(&input.basis)?)
                },
            ),
            "overview" => {
                let schedule = schedule(&input.date, &input.time, when)?;
                (
                    overview,
                    format!(
                        "- ({when}) {schedule}\n- ({where_}) {place}\n- ({who}) {audience}\n- ({how}) {method}"
                    ),
                )
            }
            "detail" => {
                let [first, second] = &w.focus[input.topic];
                let mut body = format!("- {activity}\n- {first}\n- {second}\n- {action}");
                if let Some(note) = task {
                    body += &format!("\n- {note}");
                }
                ensure!(
                    input.notes.lines().count() <= 20,
                    "추가 내용은 20줄까지 입력하세요."
                );
                for entry in input.notes.lines().filter(|t| !t.trim().is_empty()) {
                    body += &format!("\n- {}", line(entry)?);
                }
                (detail, body)
            }
            "budget" => {
                let (body, sum) = budget(&input.costs, &w.cost)?;
                total = sum;
                ("소요 예산", body)
            }
            "effect" => ("기대 효과", format!("- {}", w.effect)),
            "admin" => ("행정 사항", format!("- {}", w.admin)),
            "follow" => (follow, format!("- {}", w.follow)),
            "attachment" => {
                // Attachments are labels only. Do not suggest an actual file exists.
                let item = if input.attachment.trim().is_empty() {
                    format!("[{}]", w.attachment)
                } else {
                    let item = input.attachment.trim();
                    ensure!(
                        item.chars().count() <= 180 && !item.chars().any(char::is_control),
                        "붙임 이름은 한 줄로 입력하세요."
                    );
                    item.to_string()
                };
                text += &format!("\n붙임: {item}\n");
                continue;
            }
            _ => {
                let section = w
                    .blocks
                    .iter()
                    .find(|b| b.id == *id)
                    .context("알 수 없는 문단입니다.")?;
                let date = if section.body.contains("@date") {
                    schedule(&input.date, &input.time, when)?
                } else {
                    String::new()
                };
                let body = expand(
                    &section.body,
                    &[
                        ("subject", subject),
                        ("audience", &audience),
                        ("mode", method),
                        ("owner", &owner),
                        ("date", &date),
                        ("place", &place),
                    ],
                )?;
                (&section.heading, body)
            }
        };
        sections.push(heading.to_string());
        text += &format!("\n## {heading}\n\n{body}\n");
    }
    ensure!(!sections.is_empty(), "붙임 외에 본문 문단도 선택하세요.");
    let prompts = text
        .split('[')
        .skip(1)
        .filter_map(|s| s.split_once(']'))
        .filter(|(name, _)| !name.ends_with('\\'))
        .map(|(name, _)| name.to_string())
        .collect();
    Ok(Draft {
        text,
        title,
        sections,
        total,
        prompts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rendered, parse, rules};
    fn sample() -> Input {
        serde_json::from_str(include_str!("../examples/간편작성.json")).unwrap()
    }
    #[test]
    fn conditions_and_numbers() -> Result<()> {
        let mut input = sample();
        let out = assemble(&input)?;
        for term in [
            "2027. 3. 15.(월) 14:00",
            "1,500,000원",
            "일백오십만원",
            "교안 사전 검토",
            "개인정보",
            "참석 가능 인원",
        ] {
            assert!(out.text.contains(term), "{term}");
        }
        assert!(out.prompts.is_empty());
        input.mode = 1;
        input.target = 2;
        let next = assemble(&input)?;
        assert!(
            next.text.contains("접속 주소")
                && next.text.contains("기초 용어")
                && !next.text.contains("교안 사전 검토")
        );
        assert_eq!(korean(100_010_000), "일억일만");
        assert!(schedule("2024-02-29", "23:59", "")?.ends_with("(목) 23:59"));
        assert!(schedule("2023-02-29", "", "").is_err());
        assert!(schedule("2026-01-01", "24:00", "").is_err());
        input.costs[0].price = "123,4".into();
        assert!(assemble(&input).is_err());
        input.costs[0].price = u64::MAX.to_string();
        assert!(assemble(&input).is_err());
        input.blocks = Some(vec!["basis".into(), "effect".into(), "attachment".into()]);
        let alt = assemble(&input)?;
        assert_eq!(alt.sections, ["추진 근거", "기대 효과"]);
        assert!(alt.text.contains("[법령 또는 내부 문서명과 번호]") && alt.total.is_none());
        input.blocks = Some(vec!["effect".into(), "effect".into()]);
        assert!(assemble(&input).is_err());
        Ok(())
    }
    #[test]
    fn block_order_and_input_boundaries() -> Result<()> {
        let mut input = sample();
        input.target = 3;
        input.custom_target = "협력 기관".into();
        input.costs[0].name = "회의비 | 다과".into();
        input.blocks = Some(
            ["effect", "budget", "overview", "attachment"]
                .map(str::to_string)
                .to_vec(),
        );
        let draft = assemble(&input)?;
        assert_eq!(draft.sections, ["기대 효과", "소요 예산", "교육 개요"]);
        assert_eq!(draft.prompts, ["교육 참석자 명부"]);
        assert!(draft.text.contains("협력 기관"));
        assert!(!draft.text.contains("교안 사전 검토"));
        let rule = rules().into_iter().find(|r| r.id == "ex-training").unwrap();
        let doc = parse(&draft.text, &rule)?;
        let table = doc.tables().next().unwrap();
        assert_eq!(table[1][0], "회의비 | 다과");
        assert_eq!(table[1].len(), 4);
        input.costs[0].quantity = "0".into();
        assert!(assemble(&input).is_err());
        input.blocks = Some(vec!["attachment".into()]);
        assert!(assemble(&input).is_err());
        input.blocks = Some(vec!["unknown".into()]);
        assert!(assemble(&input).is_err());
        Ok(())
    }

    #[test]
    fn section_values_are_literal() -> Result<()> {
        assert_eq!(
            expand(
                "@owner / @date까지",
                &[("owner", "team@date"), ("date", "내일")]
            )?,
            "team@date / 내일까지"
        );
        let mut input = sample();
        input.job = "hiring".into();
        input.blocks = None;
        let draft = assemble(&input)?;
        assert!(draft.text.contains("2027. 3. 15.(월) 14:00까지"));
        assert!(draft.text.contains("예시기관 교육담당([채용 담당 연락처])"));
        Ok(())
    }
    #[test]
    fn all_choices_parse() -> Result<()> {
        let book = rules();
        assert_eq!(catalog().len(), 15);
        let mut count = 0;
        for w in catalog() {
            let rule = book.iter().find(|r| r.id == w.style).unwrap();
            for topic in 0..w.topics.len() {
                for mode in 0..w.modes.len() {
                    for target in 0..=w.targets.len() {
                        let input = Input {
                            job: w.id.clone(),
                            topic,
                            mode,
                            target,
                            custom_target: "지원 부서".into(),
                            ..Default::default()
                        };
                        let doc = assemble(&input)?;
                        assert!(doc.prompts.len() >= 2 && doc.sections.len() >= 6);
                        assert!(doc.text.contains(&w.focus[topic][0]));
                        assert!(!doc.text.contains('@'));
                        assert_eq!(doc.sections.len(), w.defaults.len());
                        assert!(doc.text.contains("|---") || doc.text.contains("| ---"));
                        count += 1;
                        let parsed = parse(&doc.text, rule)?;
                        assert_eq!(parsed.title, doc.title);
                    }
                }
            }
        }
        assert_eq!(count, 564);
        Ok(())
    }
    #[test]
    #[ignore = "rhwp v0.8.6"]
    fn default_layouts_fit() -> Result<()> {
        let book = rules();
        for w in catalog() {
            let rule = book.iter().find(|r| r.id == w.style).unwrap();
            for topic in 0..w.topics.len() {
                let draft = assemble(&Input {
                    job: w.id.clone(),
                    topic,
                    ..Default::default()
                })?;
                let doc = parse(&draft.text, rule)?;
                let file = Rendered::create(&doc, rule)?;
                let dir = tempfile::tempdir()?;
                file.save(&dir.path().join("check.hwpx"))?;
                let check = crate::render::rhwp(&["layout-anomaly", "check.hwpx"], dir.path())?;
                ensure!(
                    check["hasSignal"] == false,
                    "배치 확인 필요 {}",
                    draft.title
                );
                let svg =
                    crate::render::rhwp(&["export-svg", "check.hwpx", "-o", "result"], dir.path())?;
                ensure!(
                    svg["overflowCellLines"] == 0,
                    "셀 너비 확인 필요 {}",
                    draft.title
                );
            }
        }
        Ok(())
    }
    #[test]
    #[ignore = "rhwp v0.8.6"]
    fn all_jobs_render() -> Result<()> {
        let book = rules();
        for w in catalog() {
            let rule = book.iter().find(|r| r.id == w.style).unwrap();
            let input = Input {
                job: w.id.clone(),
                mode: 0,
                blocks: Some(
                    [
                        "background",
                        "purpose",
                        "basis",
                        "overview",
                        "detail",
                        "budget",
                        "effect",
                        "admin",
                        "follow",
                        "attachment",
                    ]
                    .map(str::to_owned)
                    .into_iter()
                    .chain(w.blocks.iter().map(|b| b.id.clone()))
                    .collect(),
                ),
                ..sample()
            };
            let draft = assemble(&input)?;
            let doc = parse(&draft.text, rule)?;
            let (file, svg) =
                Rendered::compose(&doc, rule, Some(0)).with_context(|| w.id.clone())?;
            assert!(file.pages > 0 && svg.starts_with(b"<svg"));
        }
        Ok(())
    }
}
