//! Rank built-in forms from visible body text only. The same alias dictionary
//! and Markdown reader drive both field matching and recommendation.
use super::{Source, Target, group, norm};
use crate::markdown::Rule;
use aho_corasick::AhoCorasick;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

#[derive(Debug, Serialize)]
pub struct Pick {
    #[serde(skip)]
    #[cfg(feature = "desktop")]
    pub rule: &'static Rule,
    pub id: &'static str,
    name: &'static str,
    agency: &'static str,
    pub reasons: Vec<String>,
    #[serde(skip)]
    score: usize,
}

struct Profile {
    rule: Rule,
    fields: BTreeMap<String, String>,
    phrases: Vec<String>,
    signals: Vec<Vec<String>>,
    context: Vec<String>,
    slots: Vec<(String, String, usize)>,
    agency: String,
    statute: String,
}
struct Index {
    profiles: Vec<Profile>,
    frequency: BTreeMap<String, usize>,
    usage: BTreeMap<String, usize>,
    phrases: Vec<String>,
    search: AhoCorasick,
}

// Keep the subject of a form name, ignoring shared administrative endings.
fn subjects(name: &str) -> Vec<String> {
    let full = norm(name);
    let mut terms = vec![full.clone()];
    let mut stem = full.as_str();
    for suffix in [
        "보도참고자료",
        "보도자료",
        "신청서",
        "신고서",
        "요청서",
        "공고문",
        "공고",
        "보고서",
        "결과표",
        "재교부",
        "재발급",
        "지급",
        "발급",
        "허가",
        "변경",
        "등록",
        "지정",
        "승인",
        "선정",
    ] {
        if let Some(short) = stem.strip_suffix(suffix) {
            stem = short;
            if stem.chars().count() >= 3 {
                terms.push(stem.to_owned())
            }
        }
    }
    terms.retain(|s| {
        s.chars().count() >= 3
            && !matches!(
                s.as_str(),
                "대상자"
                    | "사업자"
                    | "신청인"
                    | "재교부"
                    | "재발급"
                    | "관계자"
                    | "신청서"
                    | "신고서"
                    | "보도자료"
                    | "보도참고자료"
                    | "변경신고서"
                    | "등록신청서"
                    | "지정신청서"
                    | "발급신청서"
                    | "승인신청서"
            )
    });
    terms
}
fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let signals: BTreeMap<String, String> =
            serde_json::from_str(include_str!("../catalog/form-signals.json")).unwrap();
        let mut contexts: BTreeMap<String, Vec<String>> =
            serde_json::from_str(include_str!("../catalog/form-phrases.json")).unwrap();
        let mut usage = BTreeMap::new();
        for expression in contexts.values().flatten() {
            *usage.entry(expression.clone()).or_default() += 1;
        }
        let mut frequency = BTreeMap::new();
        let mut phrases = BTreeSet::new();
        let mut profiles = Vec::new();
        for rule in crate::markdown::rules() {
            let mut fields = BTreeMap::new();
            let mut slots = vec![];
            for label in &rule.sections {
                let target = Target::new(label, "");
                let key = target.base;
                slots.push((
                    key.clone(),
                    group(&key).to_owned(),
                    target.ordinal.unwrap_or(1),
                ));
                fields
                    .entry(group(&key).to_owned())
                    .or_insert_with(|| label.clone());
            }
            for key in fields.keys() {
                if !common(key) && key.chars().count() >= 4 {
                    phrases.insert(key.clone());
                }
                *frequency.entry(key.clone()).or_default() += 1
            }
            let profile = Profile {
                context: contexts.remove(&rule.id).unwrap_or_default(),
                slots,
                agency: norm(&rule.agency),
                statute: rule
                    .origin
                    .as_ref()
                    .and_then(|o| o["statute"].as_str())
                    .map(norm)
                    .unwrap_or_default(),
                phrases: subjects(&rule.name),
                signals: signals
                    .get(&rule.id)
                    .into_iter()
                    .flat_map(|s| s.split('|'))
                    .map(|group| group.split('+').map(norm).collect())
                    .collect(),
                rule,
                fields,
            };
            phrases.extend(
                profile
                    .phrases
                    .iter()
                    .chain(profile.signals.iter().flatten())
                    .chain(&profile.context)
                    .chain([&profile.agency, &profile.statute])
                    .cloned(),
            );
            profiles.push(profile);
        }
        phrases.remove("");
        let phrases: Vec<_> = phrases.into_iter().collect();
        let search = AhoCorasick::new(&phrases).unwrap();
        Index {
            profiles,
            usage,
            phrases,
            search,
            frequency,
        }
    })
}
fn common(k: &str) -> bool {
    matches!(
        k,
        "성명"
            | "주소"
            | "전화"
            | "휴대폰"
            | "전자우편"
            | "팩스"
            | "생일"
            | "주민번호"
            | "사업자번호"
            | "법인등록번호"
            | "상호"
            | "대표자"
            | "담당자"
            | "담당자연락처"
            | "기관명"
            | "소속"
            | "직명"
            | "직급"
            | "소재지"
            | "신청사유"
            | "변경사유"
            | "제목"
            | "내용"
            | "비고"
            | "인원"
            | "명칭"
            | "일시"
            | "장소"
            | "공고번호"
            | "공고일"
            | "발행명의"
            | "신청인"
            | "작성일"
            | "문의처"
            | "사업명"
            | "발급일"
    )
}

fn distinctive(key: &str, frequency: usize) -> bool {
    frequency <= 6
        && !common(key)
        && key.chars().count() >= 3
        && ![
            "성명",
            "번호",
            "주소",
            "회사명",
            "법인명",
            "대표자",
            "직위",
            "생년월일",
            "업체명",
            "연락처",
            "전화",
        ]
        .iter()
        .any(|word| key.starts_with(word))
}

pub fn rank(md: &str) -> Vec<Pick> {
    let source = Source::read(md, true);
    if source.visible.is_empty() {
        return vec![];
    }
    let idx = index();
    let mut hits: BTreeSet<_> = idx
        .search
        .find_overlapping_iter(&source.visible)
        .map(|m| idx.phrases[m.pattern().as_usize()].as_str())
        .collect();
    // A narrow HWP table can wrap a heading such as 지정 / 번호 over
    // two lines. Rejoin short adjacent fragments only for phrase detection.
    let mut previous = "";
    for line in source.visible.lines() {
        if !previous.is_empty()
            && previous.chars().take(3).count() <= 2
            && line.chars().take(5).count() <= 4
        {
            let joined = format!("{previous}{line}");
            if let Ok(i) = idx.phrases.binary_search(&joined) {
                hits.insert(idx.phrases[i].as_str());
            }
        }
        previous = line;
    }
    // Repetition does not add weight. Conflicting values in the same role
    // cannot be used as evidence for a distinctive field.
    let mut values = BTreeMap::new();
    for f in &source.facts {
        // Equal labels under different roles or explicit indices are independent.
        values
            .entry((group(&f.base), f.ordinal.unwrap_or(1), &f.scope))
            .and_modify(|v| {
                if *v != Some(&f.value) {
                    *v = None
                }
            })
            .or_insert(Some(&f.value));
    }
    let mut literal = BTreeSet::new();
    let mut canonical = BTreeSet::new();
    let mut mentioned_keys = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for f in &source.facts {
        let key = group(&f.base);
        let n = f.ordinal.unwrap_or(1);
        let value = values[&(key, n, &f.scope)];
        mentioned_keys.insert(key);
        if value.is_some() {
            literal.insert((f.base.as_str(), n));
            canonical.insert((key, n));
            keys.insert(key);
        }
    }
    let mut picks = Vec::new();
    for p in &idx.profiles {
        let rule = &p.rule;
        let mut reasons = Vec::new();
        let mut score = 0;
        let subject = p.phrases.iter().find(|k| hits.contains(k.as_str()));
        if let Some(k) = subject {
            score += k.chars().count().min(10) * 4;
            // Prefer the original spacing from the catalog over the search key.
            let mut display = String::new();
            for c in rule.name.chars() {
                display.push(c);
                if norm(&display) == *k {
                    break;
                }
            }
            reasons.push(display);
        }
        let mut signal = false;
        for group in &p.signals {
            if group.iter().all(|k| hits.contains(k.as_str())) {
                signal = true;
                score += if group.len() > 1 { 22 } else { 9 };
                if subject.is_none() || group.len() == 1 {
                    reasons.push(group.join(" · "));
                }
            }
        }
        // Headings retain their structural meaning even if their paragraphs
        // are still empty or contain only a table.
        if rule.origin.is_none() {
            let overlap = p
                .fields
                .iter()
                .filter(|(k, _)| source.headings.contains(*k))
                .collect::<Vec<_>>();
            if overlap.len() >= 3 || (overlap.len() == 2 && overlap.iter().all(|(k, _)| !common(k)))
            {
                score += overlap.len() * 7;
                if overlap.len() == p.fields.len() {
                    score += 24
                }
                for (_, label) in overlap {
                    reasons.push(label.clone());
                }
                signal = true;
            }
        }
        let mut strong = 0;
        let mut mentioned = 0;
        let mut matched = 0;
        for (key, label) in &p.fields {
            if !keys.contains(key.as_str()) {
                if !common(key)
                    && key.chars().count() >= 4
                    && idx.frequency[key] <= 4
                    && hits.contains(key.as_str())
                    && !mentioned_keys.contains(key.as_str())
                {
                    mentioned += 1;
                    score += 4;
                    reasons.push(label.clone());
                }
                continue;
            }
            matched += 1;
            let freq = idx.frequency[key];
            if common(key) || freq > 25 {
                continue;
            }
            score += match freq {
                1..=3 => 12,
                4..=10 => 8,
                _ => 5,
            };
            strong += 1;
            reasons.push(label.clone());
        }
        if let Some(origin) = &rule.origin {
            // Fixed text on a form can be more diagnostic than any one
            // input cell. Require independent hits, never reward repetition.
            let context = p
                .context
                .iter()
                .filter(|k| hits.contains(k.as_str()))
                .collect::<Vec<_>>();
            if context.len() >= 2 {
                signal = true;
                let weight: usize = context
                    .iter()
                    .map(|term| match idx.usage[*term] {
                        1 => 13,
                        2 => 8,
                        3..=5 => 5,
                        _ => 3,
                    })
                    .sum();
                score += weight + weight * 5 / p.context.len();
                if reasons.is_empty() {
                    if !p.statute.is_empty() && hits.contains(p.statute.as_str()) {
                        reasons.push(origin["statute"].as_str().unwrap().to_owned());
                    } else {
                        reasons.push(format!("본문 표현 {}개 일치", context.len()));
                    }
                }
            }
            let mut covered = 0;
            let mut exact = 0;
            for (label, key, n) in &p.slots {
                covered += usize::from(canonical.contains(&(key.as_str(), *n)));
                exact += usize::from(literal.contains(&(label.as_str(), *n)));
            }
            let total = p.slots.len();
            // Account for both the fraction of the document explained and the
            // fraction of this template covered. A long form gets no size bonus.
            if covered > 0 {
                score += (covered * 20 + exact * 8) / (total + literal.len()).max(1);
                if covered == total && literal.len() == total {
                    score += 20
                }
                if exact == total && literal.len() == total {
                    score += 8
                }
            }
            if strong == 1
                && matched >= 2
                && (covered * 2 >= total || (covered == literal.len() && covered >= 2))
                && !reasons.is_empty()
                && p.fields
                    .keys()
                    .any(|k| keys.contains(k.as_str()) && distinctive(k, idx.frequency[k]))
            {
                signal = true;
            }
            if hits.contains(p.statute.as_str())
                && p.statute.chars().count() >= 6
                && (strong + mentioned > 0 || matched >= 2)
            {
                signal = true;
                if reasons.is_empty() {
                    reasons.push("근거 법령 일치".into());
                }
            }
        }
        if subject.is_none() && !signal && strong + mentioned < 2 {
            continue;
        }
        if hits.contains(p.statute.as_str()) {
            score += 15;
        }
        if p.agency != "공통" && hits.contains(p.agency.as_str()) {
            score += 6
        }
        score += matched.min(8) + matched * 8 / p.fields.len().max(1);
        let mut seen = BTreeSet::new();
        reasons.retain(|r| seen.insert(norm(r)));
        reasons.truncate(3);
        picks.push(Pick {
            #[cfg(feature = "desktop")]
            rule,
            id: &rule.id,
            name: &rule.name,
            agency: &rule.agency,
            reasons,
            score,
        });
    }
    picks.sort_by_key(|p| std::cmp::Reverse(p.score));
    picks
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_title() {
        let text = include_str!("../examples/본문추천-원고.md");
        let ids = |s: &str| rank(s).iter().map(|p| p.id).collect::<Vec<_>>();
        let expected = ids(text);
        assert_eq!(
            &expected[..2],
            &["form-6c1eff438243562f", "form-3ec7c01435807cdc"]
        );
        assert_eq!(
            expected,
            ids(&text.replace("지역문화 기록 프로젝트 심사 메모", "채용 공고"))
        );
        assert_eq!(expected, ids(text.split_once('\n').unwrap().1));
    }
    #[test]
    fn table_aliases() {
        let text = include_str!("../examples/양식자동입력-원고.md")
            .split_once('\n')
            .unwrap()
            .1;
        assert_eq!(rank(text)[0].id, "form-ca6b5598c9b81e11");
        let fields = "- 자격증 종류: 예시\n- 자격 번호: 001";
        assert_eq!(rank(fields)[0].id, "form-ca6b5598c9b81e11");
        assert!(rank(&format!("{fields}\n- 자격증번호: 상충값")).is_empty());
    }
    #[test]
    fn no_contacts_or_examples() {
        assert!(rank("# 채용 공고\n\n> 응시자격\n\n~~~\n원서접수\n~~~\n\n- 이름: 예시\n- 전화번호: 000\n- 주소: 서울\n- 생년월일: 미상").is_empty());
    }
    #[test]
    fn weak_matches_and_particles() {
        assert!(
            rank("- 사업자등록번호: 예시\n- 대표자: 예시\n- 주소: 서울\n- 대상자: 주민").is_empty()
        );
        for md in [
            include_str!("../examples/교육계획.md"),
            include_str!("../examples/교육계획-복원.md"),
            include_str!("../examples/업무별-교육.md"),
        ] {
            assert_eq!(rank(md)[0].id, "ex-training");
        }
        assert_eq!(
            rank("공무원 공개 채용 시험의 면접 일정을 다음과 같이 변경합니다.")[0].id,
            "form-b9af4e869f38676d"
        );
        assert_eq!(
            rank("청년 인턴 선발 절차에 따라 합격자를 안내합니다.")[0].id,
            "form-45f045f219db0c52"
        );
    }
    #[test]
    fn all_general_examples_without_titles() {
        for rule in crate::markdown::rules()
            .into_iter()
            .filter(|r| r.origin.is_none())
        {
            let (_, body) = rule.starter.split_once('\n').unwrap();
            let ranked = rank(body);
            assert_eq!(ranked.first().map(|p| p.id), Some(rule.id.as_str()));
        }
    }
    #[test]
    fn natural_text() {
        for (body, id) in [
            (
                "응시 원서를 제출하면 서류 전형을 거쳐 면접시험을 봅니다.",
                "mcst-job",
            ),
            (
                "소상공인에게 사업화 지원금을 지급하며 자부담이 있습니다.",
                "mss-support",
            ),
            (
                "교원 자격증을 분실하여 재발급을 요청합니다.",
                "form-ca6b5598c9b81e11",
            ),
            (
                "직원 교육 대상은 전 직원입니다. 교육 장소와 이수 기준은 추후 안내합니다.",
                "ex-training",
            ),
        ] {
            assert_eq!(rank(body)[0].id, id);
        }
    }
}
