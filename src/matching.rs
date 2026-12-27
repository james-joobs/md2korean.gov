//! Convert visible Markdown data to the existing catalog's numbered input slots.
//! Layout and document serialization stay in forms.rs. No source is sent off-device.
use crate::markdown::Rule;
use anyhow::{Result, ensure};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

#[path = "recommend.rs"]
pub mod recommend;
pub type Overrides = BTreeMap<String, String>;
#[derive(Serialize, Default)]
pub struct Field {
    label: String,
    role: String,
    value: String,
    source: String,
    status: &'static str,
    candidates: Vec<String>,
}
#[derive(Serialize)]
pub struct Mapping {
    fields: Vec<Field>,
    pub text: String,
    pub filled: usize,
    conflicts: usize,
}
fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
fn aliases(key: &str) -> &'static str {
    static ALIASES: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    ALIASES
        .get_or_init(|| {
            let mut map = BTreeMap::new();
            for group in
                serde_json::from_str::<Vec<String>>(include_str!("../catalog/field-aliases.json"))
                    .unwrap()
            {
                let canonical = group.split('|').next().unwrap();
                for k in group.split('|') {
                    map.insert(k.into(), canonical.into());
                }
            }
            map
        })
        .get(key)
        .map_or("", String::as_str)
}
fn group(key: &str) -> &str {
    match aliases(key) {
        "" => key,
        other => other,
    }
}
fn role(s: &str) -> &str {
    match s {
        "신청자" | "신청인정보" | "신청자정보" | "신청인인적사항" | "신청인인적정보" | "본인" => {
            "신청인"
        }
        "업무담당자" | "담당자정보" => "담당자",
        "대리인정보" => "대리인",
        "신고자" | "신고인정보" => "신고인",
        "아버지" | "부친" => "부",
        "어머니" | "모친" => "모",
        "대표자정보" => "대표자",
        "기관정보" => "기관",
        _ => s,
    }
}
fn is_role(s: &str) -> bool {
    matches!(
        role(s),
        "신청인"
            | "신청기관"
            | "신고인"
            | "청구인"
            | "피청구인"
            | "대리인"
            | "법정대리인"
            | "위임인"
            | "수임인"
            | "대표자"
            | "담당자"
            | "책임자"
            | "피의자"
            | "피해자"
            | "보호자"
            | "대상자"
            | "배우자"
            | "부"
            | "모"
            | "소유자"
            | "법인"
            | "기관"
            | "원고"
            | "피고"
            | "가족관계"
            | "사업자"
    )
}
fn roles(rule: &Rule) -> Vec<String> {
    static ROLES: OnceLock<BTreeMap<String, Vec<String>>> = OnceLock::new();
    ROLES
        .get_or_init(|| serde_json::from_str(include_str!("../catalog/form-roles.json")).unwrap())
        .get(&rule.id)
        .cloned()
        .unwrap_or_else(|| vec![String::new(); rule.sections.len()])
}
#[derive(Default)]
struct Fact {
    base: String,
    ordinal: Option<usize>,
    label: String,
    key: String,
    value: String,
    scope: String,
}
#[derive(Default)]
struct Source {
    facts: Vec<Fact>,
    visible: String,
    headings: BTreeSet<String>,
    title: String,
    lead: String,
    scope: String,
    heading: String,
    body: String,
}
fn valid(value: &str) -> bool {
    !value.is_empty() && !value.chars().any(char::is_control) && value.chars().count() <= 200
}
// Do not strip digits from names such as "1차". Only an explicit index
// ("성명 2", "성명 (2)", "성명[2]") can disambiguate repeated slots.
fn indexed(s: &str) -> (&str, Option<usize>) {
    let s = s.trim();
    let parts = if let Some(t) = s.strip_suffix([')', '）', ']']) {
        t.rsplit_once(['(', '（', '['])
    } else {
        s.rsplit_once(' ')
    };
    if let Some((base, n)) = parts
        && !base.trim().is_empty()
        && let Ok(num) = n.trim().parse::<usize>()
        && num > 0
    {
        return (base.trim_end(), Some(num));
    }
    (s, None)
}

// Markdown removes "1. " at the start of a list item.
fn list_label(label: &str) -> &str {
    label
        .split_once(". ")
        .filter(|(n, _)| n.parse::<usize>().is_ok())
        .map_or(label, |(_, rest)| rest)
}
fn known(label: &str) -> bool {
    static KEYS: OnceLock<BTreeSet<String>> = OnceLock::new();
    let key = norm(indexed(label).0);
    !aliases(&key).is_empty()
        || KEYS
            .get_or_init(|| {
                crate::markdown::rules()
                    .into_iter()
                    .flat_map(|r| r.sections)
                    .flat_map(|s| [norm(indexed(&s).0), norm(list_label(&s))])
                    .collect()
            })
            .contains(&key)
}

fn statement(s: &str) -> Option<(&str, &str)> {
    // Try the longest recognized label first. Some labels contain 는 themselves.
    let end = s.char_indices().nth(66).map_or(s.len(), |(i, _)| i);
    for (i, particle) in s[..end].rmatch_indices(['은', '는']) {
        let k = s[..i].trim();
        let rest = &s[i + particle.len()..];
        if !k.is_empty()
            && known(k)
            && (rest.starts_with(char::is_whitespace) || rest.ends_with("입니다."))
        {
            let value = rest
                .trim()
                .trim_end_matches('.')
                .trim_end_matches("입니다")
                .trim_end_matches("입니다만");
            return Some((k, value));
        }
    }
    None
}
fn pair(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start_matches(['□', '○', '•', 'ㅇ', ' ']);
    let (k, v) = if s.starts_with(['(', '（']) {
        s.trim_start_matches(['(', '（']).split_once([')', '）'])?
    } else if let Some(kv) = s.split_once([':', '：', '=']) {
        kv
    } else {
        statement(s)?
    };
    if k.is_empty()
        || k.chars().count() > 65
        || k.contains('@')
        || k.contains("://")
        || v.starts_with("//")
        || !k.chars().any(char::is_alphabetic)
        || (k.chars().last().is_some_and(|c| c.is_ascii_digit())
            && v.chars().next().is_some_and(|c| c.is_ascii_digit())
            && (k.contains('년') || k.contains('.') || k.contains('-')))
    {
        return None;
    }
    Some((k.trim(), v.trim_start_matches([':', '：', ' ']).trim()))
}
impl Source {
    fn push(&mut self, k: &str, v: &str, context: &str) {
        let key = norm(k);
        let value = v.trim().replace('\t', " ");
        if key.is_empty()
            || key.len() > 200
            || value.is_empty()
            || (value.starts_with('[') && value.ends_with(']'))
            || matches!(
                value.as_str(),
                "-" | "미정" | "미입력" | "작성 예정" | "없음(미입력)"
            )
        {
            return;
        }
        let scope = if is_role(context) { role(context) } else { "" };
        let (base, ordinal) = indexed(k);
        self.facts.push(Fact {
            base: norm(base),
            ordinal,
            label: k.to_owned(),
            key,
            value,
            scope: scope.into(),
        })
    }
    fn read_line(&mut self, s: &str) {
        let s = s.trim();
        if s.is_empty() {
            return;
        }
        // Split only when every part is explicitly labelled. Preserve commas in names and addresses.
        let context = self.scope.clone();
        if s.contains([',', ';', '·']) {
            let pairs = s
                .split([',', ';', '·'])
                .map(|t| pair(t.trim()))
                .collect::<Option<Vec<_>>>();
            if let Some(parts) = pairs
                && parts.iter().all(|(k, _)| known(k))
            {
                for (k, v) in parts {
                    self.push(
                        k,
                        v.trim_end_matches("이고").trim_end_matches("이며"),
                        &context,
                    );
                }
                return;
            }
        }
        if let Some((k, v)) = pair(s) {
            self.push(k, v, &context);
        } else {
            if self.heading.is_empty() && self.lead.is_empty() {
                self.lead = s.into()
            }
            if !self.body.is_empty() {
                self.body.push(' ')
            }
            self.body.push_str(s);
        }
    }
    fn finish(&mut self) {
        if !self.heading.is_empty() && !self.body.is_empty() {
            let body = std::mem::take(&mut self.body);
            let h = std::mem::take(&mut self.heading);
            self.push(&h, &body, &self.scope.clone());
        }
        self.body.clear()
    }
    fn parse(md: &str) -> Self {
        Self::read(md, false)
    }
    fn read(md: &str, include_body: bool) -> Self {
        let mut out = Self::default();
        let mut buf = String::new();
        let mut row = Vec::<String>::new();
        let mut cols = Vec::<String>::new();
        let mut skip = 0;
        let mut first = true;
        for e in Parser::new_ext(md.trim_start_matches('\u{feff}'), Options::ENABLE_TABLES) {
            if include_body
                && skip == 0
                && matches!(
                    e,
                    Event::SoftBreak
                        | Event::HardBreak
                        | Event::End(
                            TagEnd::Item
                                | TagEnd::Paragraph
                                | TagEnd::TableCell
                                | TagEnd::Heading(
                                    HeadingLevel::H2
                                        | HeadingLevel::H3
                                        | HeadingLevel::H4
                                        | HeadingLevel::H5
                                        | HeadingLevel::H6
                                )
                        )
                )
                && !buf.is_empty()
            {
                out.visible.push_str(&norm(&buf));
                out.visible.push('\n');
            }
            match e {
                Event::Start(Tag::CodeBlock(_) | Tag::BlockQuote(_) | Tag::Image { .. }) => {
                    skip += 1
                }
                Event::End(TagEnd::CodeBlock | TagEnd::BlockQuote(_) | TagEnd::Image) => skip -= 1,
                _ if skip > 0 => (),
                Event::Start(Tag::Heading { .. }) => {
                    out.finish();
                    buf.clear()
                }
                Event::End(TagEnd::Heading(level)) => {
                    if first && level == HeadingLevel::H1 {
                        out.title = buf.trim().into();
                        first = false;
                    } else {
                        out.heading = buf
                            .trim()
                            .trim_start_matches(|c: char| c.is_ascii_digit() || ".) □".contains(c))
                            .into();
                        if include_body && level != HeadingLevel::H1 {
                            out.headings.insert(group(&norm(&out.heading)).to_owned());
                        }
                        if level == HeadingLevel::H2 || is_role(&norm(&out.heading)) {
                            out.scope = norm(&out.heading)
                        }
                    }
                    buf.clear();
                }
                Event::Start(Tag::Table(_)) => cols.clear(),
                Event::End(TagEnd::TableCell) => row.push(std::mem::take(&mut buf)),
                Event::End(TagEnd::TableHead) => cols = std::mem::take(&mut row),
                Event::End(TagEnd::TableRow) => {
                    let key_col = cols.first().is_some_and(|c| {
                        matches!(
                            norm(c).as_str(),
                            "항목"
                                | "입력항목"
                                | "구분"
                                | "필드"
                                | "항목명"
                                | "이름표"
                                | "정보"
                                | "속성"
                        )
                    });
                    let scope = if row.first().is_some_and(|s| is_role(&norm(s))) && key_col {
                        norm(&row[0])
                    } else {
                        out.scope.clone()
                    };
                    if row.len() == 2 && (key_col || cols.iter().all(|x| !known(x))) {
                        out.push(&row[0], &row[1], &out.scope.clone());
                    }
                    if !key_col || row.len() > 2 || is_role(&scope) {
                        for (i, (col, v)) in cols.iter().zip(&row).enumerate() {
                            if key_col && i == 0 {
                                continue;
                            }
                            out.push(col, v, &scope);
                        }
                    }
                    row.clear()
                }
                Event::Text(s) | Event::Code(s) => buf.push_str(&s),
                Event::SoftBreak
                | Event::HardBreak
                | Event::End(TagEnd::Item | TagEnd::Paragraph) => {
                    out.read_line(&buf);
                    buf.clear()
                }
                _ => (),
            }
        }
        out.finish();
        out
    }
}

struct Target {
    list_label: String,
    key: String,
    base: String,
    role: String,
    numbered: bool,
    ordinal: Option<usize>,
}
impl Target {
    fn new(label: &str, scope: &str) -> Self {
        let (name, ordinal) = indexed(label);
        Self {
            list_label: norm(list_label(label)),
            key: norm(label),
            base: norm(name),
            role: role(scope).into(),
            numbered: ordinal.is_some(),
            ordinal,
        }
    }
    fn score(&self, f: &Fact) -> u8 {
        let (mut k, mut r) = (f.key.as_str(), f.scope.as_str());
        if k == self.key
            && (r.is_empty() || r == self.role || self.role.is_empty() && k.starts_with(r))
        {
            return 10;
        }
        if self.list_label != self.key && k == self.list_label && r.is_empty() {
            return 9;
        }
        if let Some(n) = f.ordinal {
            if self.ordinal.unwrap_or(1) != n || (!r.is_empty() && self.role != r) {
                return 0;
            }
            return if f.base == self.base {
                9
            } else if group(&f.base) == group(&self.base) {
                8
            } else {
                0
            };
        }
        if !r.is_empty() && self.base == format!("{r}{}", group(k)) {
            return 9;
        }
        if !r.is_empty() && self.base == format!("{r}{k}") {
            return 9;
        }
        for prefix in [
            "신청인",
            "신청자",
            "신고인",
            "신고자",
            "청구인",
            "대리인",
            "법정대리인",
            "보호자",
            "업무담당자",
            "담당자",
            "책임자",
            "대표자",
            "피해자",
            "대상자",
            "배우자",
        ] {
            if let Some(rest) = k.strip_prefix(prefix)
                && !rest.is_empty()
                && !aliases(rest).is_empty()
            {
                if group(k) == group(&self.base) {
                    return 8;
                }
                r = role(prefix);
                k = rest;
                break;
            }
        }
        if k == self.key && self.numbered && (r.is_empty() || self.role == r) {
            return 10;
        }
        if !r.is_empty() && self.role != r && !(self.role.is_empty() && r == "신청인") {
            return 0;
        }
        let a = group(k);
        let b = group(&self.base);
        if k == self.base {
            return 8;
        }
        if a == b {
            return 7;
        }
        if (a == "전화" && b == "휴대폰") || (a == "휴대폰" && b == "전화") {
            return 5;
        }
        if (a == "상호" && b == "기관명") || (a == "기관명" && b == "상호") {
            return 4;
        }
        if matches!(
            (a, b),
            ("성명", "성명법인명")
                | ("상호", "성명법인명")
                | ("생일", "생년월일법인등록번호")
                | ("법인등록번호", "생년월일법인등록번호")
                | ("주소", "주소소재지")
                | ("주소", "주소또는영업소")
                | ("주소", "소재지")
        ) {
            return 5;
        }
        if a == "신청사유" && self.base.ends_with("신청사유") {
            return 4;
        }
        if a.chars().count() >= 3
            && self.base.ends_with(k)
            && ![
                "성명",
                "연락처",
                "전화번호",
                "주민등록번호",
                "생년월일",
                "소재지",
                "주소",
                "등록번호",
            ]
            .contains(&k)
        {
            return 2;
        }
        0
    }
}

pub fn analyze(md: &str, rule: &Rule, overrides: &Overrides) -> Result<Mapping> {
    ensure!(rule.origin.is_some(), "원본 서식을 선택하세요.");
    ensure!(md.len() <= 2_000_000, "입력 파일은 2 MB 이하여야 합니다.");
    let scopes = roles(rule);
    ensure!(scopes.len() == rule.sections.len(), "서식 입력 정보 오류");
    let targets = rule
        .sections
        .iter()
        .zip(&scopes)
        .map(|(s, r)| Target::new(s, r))
        .collect::<Vec<_>>();
    let mut src = Source::parse(md);
    let structured = crate::forms::parse(md, rule)
        .ok()
        .filter(|_| {
            md.lines()
                .filter(|l| !l.trim().is_empty() && !l.trim().starts_with("# "))
                .count()
                == targets.len()
        })
        .and_then(|d| d.inputs);
    let mut matched = vec![BTreeMap::<String, String>::new(); targets.len()];
    let mut unsure = vec![BTreeSet::<String>::new(); targets.len()];
    if let Some(values) = structured {
        for (i, v) in values.into_iter().enumerate() {
            if !v.is_empty() {
                matched[i].insert(v, rule.sections[i].clone());
            }
        }
    } else {
        let explicit = src.facts.len();
        let title = std::mem::take(&mut src.title);
        if norm(&title) != norm(&rule.name) && !src.facts.iter().any(|f| group(&f.key) == "제목")
        {
            src.push("제목", &title, "")
        }
        if rule
            .origin
            .as_ref()
            .is_some_and(|o| matches!(o["category"].as_str(), Some("notice" | "press")))
            && !src.facts.iter().any(|f| group(&f.key) == "내용")
        {
            let lead = std::mem::take(&mut src.lead);
            src.push("본문", &lead, "")
        }
        for (fact_index, f) in src.facts.iter().enumerate() {
            let mut top = 0;
            let mut best = vec![];
            for (i, t) in targets.iter().enumerate() {
                let score = t.score(f);
                if score > top {
                    top = score;
                    best.clear()
                }
                if score == top && score != 0 {
                    best.push(i)
                }
            }
            // Unnumbered "성명" is ambiguous when the original also has 성명 2.
            if best.len() == 1
                && f.scope.is_empty()
                && targets[best[0]].key == f.key
                && !targets[best[0]].numbered
            {
                let siblings = targets
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.numbered && t.base == f.key)
                    .collect::<Vec<_>>();
                if !siblings
                    .iter()
                    .any(|(_, t)| src.facts.iter().any(|other| other.key == t.key))
                {
                    best.extend(siblings.iter().map(|(i, _)| *i));
                }
            }
            // If both "전화번호" and "연락처" exist, a mixture of literal
            // and synonymous labels can address either slot. Keep these for
            // review instead of letting one exact spelling override a conflict.
            if best.len() == 1 && top == 10 && f.scope.is_empty() && f.ordinal.is_none() {
                let peers = targets
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| !t.numbered && group(&t.key) == group(&f.key))
                    .map(|(i, _)| i)
                    .collect::<Vec<_>>();
                if peers.len() > 1
                    && src.facts.iter().any(|other| {
                        other.scope.is_empty()
                            && other.ordinal.is_none()
                            && group(&other.key) == group(&f.key)
                            && !peers.iter().any(|i| targets[*i].key == other.key)
                    })
                {
                    best = peers;
                }
            }
            if best.len() == 1 && top >= 4 && fact_index < explicit {
                let source = if f.scope.is_empty() {
                    f.label.clone()
                } else {
                    format!("{} · {}", f.scope, f.label)
                };
                matched[best[0]].insert(f.value.clone(), source);
            } else {
                for i in best {
                    if unsure[i].len() < 8 {
                        unsure[i].insert(f.value.clone());
                    }
                }
            }
        }
    }
    let mut text = format!("# {}\n\n", rule.name);
    let mut fields = vec![];
    let mut filled = 0;
    let mut conflicts = 0;
    for (i, label) in rule.sections.iter().enumerate() {
        let mut f = Field {
            label: label.clone(),
            role: scopes[i].clone(),
            status: "비어 있음",
            ..Default::default()
        };
        let values = &matched[i];
        if let Some(v) = overrides.get(label) {
            ensure!(
                v.trim().is_empty() || valid(v.trim()),
                "{label} 입력은 한 줄 200자까지 가능합니다."
            );
            f.value = v.trim().into();
            f.status = "직접 수정";
        } else if values.len() == 1 {
            let (v, source) = values.first_key_value().unwrap();
            f.source = source.clone();
            if valid(v) {
                f.value = v.clone();
                f.status = "자동 입력";
            } else {
                f.status = "길이 확인";
                conflicts += 1;
            }
        } else if !values.is_empty() || !unsure[i].is_empty() {
            f.status = "선택 필요";
            conflicts += 1;
        }
        f.candidates = values
            .keys()
            .chain(&unsure[i])
            .filter(|s| valid(s))
            .take(8)
            .cloned()
            .collect();
        let shown = if f.value.is_empty() {
            format!("[{label}]")
        } else {
            filled += 1;
            f.value.clone()
        };
        text.push_str(&format!("- {label}: {shown}\n"));
        fields.push(f)
    }
    Ok(Mapping {
        fields,
        text,
        filled,
        conflicts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn get(id: &str) -> Rule {
        crate::markdown::rules()
            .into_iter()
            .find(|r| r.id == id)
            .unwrap()
    }
    const CERT: &str = "form-ca6b5598c9b81e11";
    #[test]
    fn table_bullets_headings_and_missing_id() {
        let r = get(CERT);
        let md = include_str!("../examples/양식자동입력-원고.md");
        let m = analyze(md, &r, &Overrides::new()).unwrap();
        assert_eq!(m.filled, 7, "{}", m.text);
        assert_eq!(m.fields[0].value, "김예시");
        assert!(m.fields[1].value.is_empty());
        assert_eq!(m.fields[7].value, "이사 중 원본을 분실했습니다.");
        assert!(!m.text.contains("내부 메모"));
        assert_eq!(
            analyze(&m.text, &r, &Overrides::new()).unwrap().text,
            m.text
        );
    }
    #[test]
    fn conflict_never_guesses_and_override_can_clear() {
        let r = get(CERT);
        let md = "이름은 김예시입니다.\n\n전화: 010-0000-1111\n\n연락처: 010-0000-2222\n\n```\n주민등록번호: 예시\n```\n\n> 주소: 아님\n";
        let m = analyze(md, &r, &Overrides::new()).unwrap();
        assert_eq!(m.filled, 1);
        assert_eq!(m.conflicts, 1);
        assert_eq!(m.fields[3].candidates.len(), 2);
        let m = analyze(
            md,
            &r,
            &Overrides::from([("전화".into(), "수정".into()), ("성명".into(), "".into())]),
        )
        .unwrap();
        assert_eq!(m.fields[3].value, "수정");
        assert!(m.fields[0].value.is_empty());
        let long = "주소: ".to_owned() + &"가".repeat(201);
        assert_eq!(analyze(&long, &r, &Overrides::new()).unwrap().conflicts, 1);
    }
    #[test]
    fn roles_and_duplicate_rows() {
        let rule = get("form-6465e6941953e570");
        let md = "## 신청인\n전화: 02-000-1234\n\n## 담당자\n이름: 김예시\n전화: 02-000-0000\n";
        let m = analyze(md, &rule, &Overrides::new()).unwrap();
        assert_eq!(m.fields[4].value, "02-000-1234");
        assert_eq!(m.fields[9].value, "김예시");
        assert_eq!(m.fields[10].value, "02-000-0000");
        let m = analyze("전화번호: 02-000-1111", &rule, &Overrides::new()).unwrap();
        assert_eq!(m.filled, 0);
        assert_eq!(m.conflicts, 2);
    }
    #[test]
    fn multiple_labels_and_role_heading() {
        let r = get(CERT);
        let m=analyze("# 교원자격증 재교부 신청서\n\n## 신청인\n이름은 김예시이고, 연락처는 010-0000-0000입니다.\n주소: 가동 1, 201호\n\n### 자격번호\n제 123호",&r,&Overrides::new()).unwrap();
        assert_eq!(m.fields[0].value, "김예시");
        assert_eq!(m.fields[2].value, "가동 1, 201호");
        assert_eq!(m.fields[5].value, "제 123호");
        assert_eq!(m.fields[3].value, "010-0000-0000");
    }
    #[test]
    fn parallel_table_and_xml() {
        let r = get(CERT);
        let md = "|이름|연락처|주소|\n|---|---|---|\n|김예시|010-0000-0000|가 & 나|";
        let m = analyze(md, &r, &Overrides::new()).unwrap();
        assert_eq!(m.filled, 3);
        assert!(m.text.contains("가 & 나"));
    }
    #[test]
    fn explicit_indices_do_not_depend_on_row_order() {
        let rule = get("form-792bf31aab184f85");
        let md = "# 검토용\n\n|항목|값|\n|---|---|\n|주민번호 (2)|다음|\n|주민번호 [1]|처음|";
        let m = analyze(md, &rule, &Overrides::new()).unwrap();
        assert_eq!(m.fields[1].value, "처음");
        assert_eq!(m.fields[5].value, "다음");
        let m = analyze("주민번호 (2)는 다음입니다.", &rule, &Overrides::new()).unwrap();
        assert_eq!(m.filled, 1);
        assert_eq!(m.fields[5].value, "다음");
        let m = analyze("연락처: 가\n연락전화: 나", &rule, &Overrides::new()).unwrap();
        assert_eq!(m.filled, 0);
    }
    #[test]
    fn title_and_lead_only_suggest_values() {
        let rule = get("form-6c1eff438243562f");
        let m = analyze(
            "# 메모 제목\n\n검토 중입니다.\n\n사업명: 기록 사업",
            &rule,
            &Overrides::new(),
        )
        .unwrap();
        assert_eq!(m.filled, 1);
        assert_eq!(m.fields[2].status, "선택 필요");
        assert_eq!(m.fields[2].candidates, ["검토 중입니다."]);
    }
    #[test]
    fn all_registered_fields_in_freeform_input() {
        let mut total = 0;
        for r in crate::markdown::rules()
            .into_iter()
            .filter(|r| r.origin.is_some())
        {
            let mut md = "# 신청 내용\n\n추가 메모입니다.\n\n".to_string();
            for (i, h) in r.sections.iter().enumerate() {
                md.push_str(&format!("- **{h}**: 값{i}\n"))
            }
            let m = analyze(&md, &r, &Overrides::new()).unwrap();
            for (i, f) in m.fields.iter().enumerate() {
                assert_eq!(f.value, format!("값{i}"), "{} {} {}", r.id, i, m.text);
                total += 1;
            }
        }
        assert_eq!(total, 2629);
    }
}
