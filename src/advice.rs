//! Recommendations are edits relative to a single immutable editor revision.
//! Only the local rule book supplies wording. Corpus counts never supply facts.
use super::{Workflow, catalog, expand, line};
use crate::markdown::Rule;
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

type Counts = BTreeMap<String, usize>;
type Stats = BTreeMap<String, BTreeMap<String, Counts>>;
fn stats() -> &'static Stats {
    static DATA: OnceLock<Stats> = OnceLock::new();
    DATA.get_or_init(|| {
        crate::catalog::unpack(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/advice-stats.deflate"
        )))
        .expect("기관별 업무 통계")
    })
}
type Extras = BTreeMap<String, Vec<[String; 3]>>;
fn extras() -> &'static Extras {
    static DATA: OnceLock<Extras> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../catalog/conditional.json")).expect("기관별 보충 문단")
    })
}
fn issuers() -> &'static [String] {
    #[derive(Deserialize)]
    struct Index {
        agencies: BTreeMap<String, serde::de::IgnoredAny>,
    }
    static DATA: OnceLock<Vec<String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let index: Index = crate::catalog::unpack(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/language.deflate"
        )))
        .expect("기관명 목록");
        index.agencies.into_keys().filter(|k| k != "전체").collect()
    })
}
#[derive(Deserialize)]
struct Config {
    signals: BTreeMap<String, String>,
    aliases: BTreeMap<String, String>,
}
fn config() -> &'static Config {
    static DATA: OnceLock<Config> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../catalog/advice.json")).expect("문단 분석 규칙")
    })
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Choice {
    agency: String,
    job: String,
    manual: bool,
}
#[derive(Default, Serialize)]
pub struct Review {
    job: String,
    name: String,
    agency: String,
    reference: String,
    sample: usize,
    found: Vec<String>,
    items: Vec<Suggestion>,
}
#[derive(Serialize)]
struct Suggestion {
    heading: String,
    body: String,
    reason: String,
    hits: usize,
    term: String,
    existing: bool,
    // The textarea indexes UTF-16 code units. The CLI indexes UTF-8 bytes.
    at: usize,
    text: String,
    #[serde(skip)]
    byte: usize,
}
impl Review {
    pub fn missing(&self) -> Vec<&str> {
        self.items.iter().map(|s| s.heading.as_str()).collect()
    }
    pub fn complete(&self, md: &str) -> String {
        let mut order = self.items.iter().collect::<Vec<_>>();
        order.sort_by_key(|x| x.byte);
        let mut out = String::new();
        let mut last = 0;
        for x in order {
            out.push_str(&md[last..x.byte]);
            out.push_str(&x.text);
            last = x.byte;
        }
        out.push_str(&md[last..]);
        out
    }
}
fn compact(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}
fn label(s: &str) -> String {
    let s = s.trim_start_matches(|c: char| !c.is_alphabetic() || "ⅠⅡⅢⅣⅤⅥⅦⅧⅨⅩ".contains(c));
    compact(
        if let Some((prefix, rest)) = s.split_once(['.', ')'])
            && prefix.chars().count() == 1
        {
            rest
        } else {
            s
        },
    )
}
fn any(s: &str, terms: &str) -> bool {
    terms.split('|').any(|t| s.contains(t))
}
fn variants(key: &str) -> Vec<&str> {
    let mut v = vec![key];
    if let Some(words) = config().aliases.get(key) {
        v.extend(words.split('|'))
    }
    v
}
#[derive(Default)]
struct Heading {
    key: String,
    start: usize,
    filled: bool,
    single_value: Option<String>,
}
#[derive(Default)]
struct Source {
    title: String,
    prose: String,
    headings: Vec<Heading>,
    facts: BTreeMap<String, BTreeSet<String>>,
    present: BTreeSet<String>,
    tail: usize,
}
impl Source {
    fn record(&mut self, k: &str, v: &str) {
        let key = label(k);
        let v = v.trim().trim_start_matches([':', '：']).trim();
        if key.is_empty() || key.len() > 90 || compact(v).is_empty() {
            return;
        }
        self.present.insert(key.clone());
        if !v.contains(['[', ']'])
            && !any(v, "미정|확인 필요|추후 결정|입력 예정")
            && let Ok(value) = line(v)
        {
            self.facts.entry(key).or_default().insert(value);
        }
    }
    fn fact(&self, keys: &str) -> Option<&str> {
        let values = keys
            .split('|')
            .filter_map(|k| self.facts.get(&compact(k)))
            .flatten()
            .collect::<BTreeSet<_>>();
        (values.len() == 1).then(|| values.first().unwrap().as_str())
    }
    fn read_line(&mut self, s: &str, table: bool) {
        let s = s.trim();
        if s.is_empty() {
            return;
        }
        if let Some(h) = self.headings.last_mut() {
            h.single_value = (!h.filled
                && !table
                && s.chars().count() <= 48
                && !s.contains([':', '：', '(', ')', '。', '[', ']'])
                && !s.ends_with(['.', '함', '다']))
            .then(|| s.to_owned());
            h.filled = true
        }
        if !table {
            let pair = if s.starts_with(['(', '（']) {
                s.split_once([')', '）'])
            } else {
                s.split_once([':', '：'])
            };
            if let Some((k, v)) = pair {
                self.record(k, v)
            }
        }
        let t = compact(s);
        let mut mark = |k: &str| {
            self.present.insert(k.into());
        };
        if any(
            &t,
            "메일로접수|우편으로접수|방문접수|온라인접수|누리집에서신청|홈페이지에서신청|시스템에서신청|온라인으로신청|이메일로제출|우편으로제출|이메일로신청|온라인으로접수|접수방법은|신청방법은",
        ) {
            mark("접수방법")
        }
        if !any(&t, "제출일정|제출방법|접수여부|제출기한")
            && any(&t, "제출|첨부")
            && any(
                &t,
                "신청서와|신청서를|지원서와|사업계획서를|증명서를|응시원서를|제출서류는|구비서류는",
            )
        {
            mark("제출서류")
        }
        if t.contains("문의")
            && (s.contains('@') || t.chars().filter(char::is_ascii_digit).count() >= 7)
        {
            mark("문의처")
        }
        if any(
            &t,
            "신청대상은|지원대상은|참여대상은|신청할수있습니다|신청이가능합니다",
        ) {
            mark("지원대상");
            mark("신청대상")
        }
        if any(&t, "접수|신청|모집")
            && t.contains("까지")
            && t.contains(|c: char| c.is_ascii_digit())
        {
            mark("접수기간")
        }
        if any(&t, "응시할수있습니다|응시자격은|응시요건은") {
            mark("응시자격")
        }
        if any(&t, "지원합니다|지원내용은|지원규모는") {
            mark("지원내용")
        }
        if any(&t, "위하여|위해|목적으로|목적은") {
            mark("목적")
        }
        self.prose.push_str(&t);
        self.prose.push('\n');
    }
    fn parse(md: &str) -> Self {
        let mut src = Self {
            tail: md.len(),
            ..Default::default()
        };
        let mut buf = String::new();
        let mut row = Vec::<String>::new();
        let mut columns = Vec::<String>::new();
        let mut skip = 0;
        let end = md.trim_end().len();
        let mut start = 0;
        for (event, range) in Parser::new_ext(md, Options::ENABLE_TABLES).into_offset_iter() {
            match event {
                Event::Start(Tag::CodeBlock(_) | Tag::BlockQuote(_) | Tag::Image { .. }) => {
                    if matches!(event, Event::Start(Tag::CodeBlock(_))) && range.end >= end {
                        src.tail = src.tail.min(range.start);
                    }
                    skip += 1
                }
                Event::End(TagEnd::CodeBlock | TagEnd::BlockQuote(_) | TagEnd::Image) => skip -= 1,
                _ if skip > 0 => (),
                Event::Start(Tag::Heading { .. }) => {
                    start = range.start;
                    buf.clear()
                }
                Event::End(TagEnd::Heading(level)) => {
                    if level == HeadingLevel::H1 && src.title.is_empty() {
                        src.title = buf.trim().to_string()
                    } else {
                        let key = label(&buf);
                        if key.starts_with("붙임") || key.starts_with("별첨") {
                            src.tail = src.tail.min(start);
                            break;
                        }
                        if let Some(h) = src.headings.last_mut()
                            && level != HeadingLevel::H2
                        {
                            h.single_value = None;
                            h.filled = true
                        }
                        src.headings.push(Heading {
                            key,
                            start,
                            ..Default::default()
                        });
                    }
                    buf.clear()
                }
                Event::Start(Tag::Table(_)) => columns.clear(),
                Event::End(TagEnd::TableCell) => row.push(std::mem::take(&mut buf)),
                Event::End(TagEnd::TableHead) => columns = std::mem::take(&mut row),
                Event::End(TagEnd::TableRow) => {
                    if row.len() == 2 {
                        src.record(&row[0], &row[1])
                    }
                    for (k, v) in columns.iter().zip(&row) {
                        if compact(k) != "대상" || columns.len() == 2 {
                            src.record(k, v)
                        }
                    }
                    src.read_line(&row.join(" "), true);
                    row.clear()
                }
                Event::Text(t) | Event::Code(t) => {
                    if buf.is_empty()
                        && ["붙임:", "붙임：", "별첨:", "별첨："]
                            .iter()
                            .any(|p| t.trim_start().starts_with(p))
                    {
                        src.tail = src
                            .tail
                            .min(md[..range.start].rfind('\n').map_or(0, |p| p + 1));
                        break;
                    }
                    buf.push_str(&t)
                }
                Event::SoftBreak
                | Event::HardBreak
                | Event::End(TagEnd::Paragraph | TagEnd::Item) => {
                    src.read_line(&buf, false);
                    buf.clear()
                }
                _ => (),
            }
        }
        for h in &src.headings {
            if let Some(value) = &h.single_value
                && let Ok(value) = line(value)
            {
                src.facts.entry(h.key.clone()).or_default().insert(value);
            }
        }
        src
    }
    fn issuer(&self, rule: &Rule, choice: &Choice) -> String {
        if !choice.agency.is_empty() {
            return choice.agency.clone();
        }
        let explicit = self.fact("기관|기관명|부처|주관기관|주관부처|발신기관|소관부처|공고기관");
        if let Some(org) = explicit {
            return org.into();
        }
        if choice.manual && rule.agency != "공통" {
            return rule.agency.clone();
        }
        for s in [&compact(&self.title), &self.prose] {
            if let Some(org) = issuers()
                .iter()
                .filter(|a| s.contains(a.as_str()))
                .min_by_key(|a| (s.find(a.as_str()), std::cmp::Reverse(a.len())))
            {
                return org.clone();
            }
        }
        rule.agency.clone()
    }
    fn job(&self, rule: &Rule, choice: &Choice) -> Option<&'static Workflow> {
        let forced = match rule.id.as_str() {
            "ex-support" | "mss-support" => "support",
            "mss-recruit" | "mcst-call" => "notice",
            "mcst-job" => "hiring",
            "mcst-award" => "award",
            "mcst-law" => "legislation",
            "ex-training" | "ex-tunnel" => "education",
            "ex-safety" => "inspection",
            "notice" => "notice",
            _ => "",
        };
        if choice.job.is_empty()
            && matches!(
                rule.id.as_str(),
                "gov-education"
                    | "ex-sign"
                    | "ex-review"
                    | "ex-maintenance"
                    | "ex-energy"
                    | "ex-criteria"
            )
        {
            return None;
        }
        let title = compact(&self.title);
        let heads = self
            .headings
            .iter()
            .map(|h| h.key.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let mut best = ("", 0);
        for (job, words) in &config().signals {
            let mut score = 0;
            for word in words.split('|') {
                score += if title.contains(word) {
                    if word.chars().count() >= 4 { 22 } else { 10 }
                } else if heads.contains(word) {
                    4
                } else if self.prose.contains(word) {
                    if word.chars().count() >= 4 { 4 } else { 2 }
                } else {
                    0
                };
            }
            if job == "notice" {
                score /= 3
            }
            if job == forced {
                score += if choice.manual {
                    1000
                } else if forced == "notice" {
                    3
                } else {
                    12
                };
            }
            if score > best.1 {
                best = (job, score)
            }
        }
        let id = if !choice.job.is_empty() {
            choice.job.as_str()
        } else if best.1 >= 3 {
            best.0
        } else {
            ""
        };
        catalog().iter().find(|w| w.id == id)
    }
}

struct Part {
    heading: String,
    body: String,
    rule: bool,
    conditional: bool,
    terms: Vec<String>,
}
impl Part {
    fn new(name: &str, body: String) -> Self {
        Self {
            heading: name.into(),
            body,
            rule: false,
            conditional: false,
            terms: vec![],
        }
    }
    fn key(&self) -> String {
        compact(&self.heading)
    }
}
fn fallback(name: &str) -> String {
    let body = match compact(name).as_str() {
        "추진배경" | "검토배경" => {
            "- [업무 환경의 변화]에 따라 [현행 업무]의 운영 실태와 개선 필요성을 검토하고자 함"
        }
        "추진계획" | "추진절차" => {
            "- [주관 부서]에서 세부 과업과 추진 일정을 확정한 후 관계 부서와 역할 분담 협의\n- 과제별 추진 실적과 지연 사유를 정리하여 [보고 시점]에 공유"
        }
        "향후일정" | "추진일정" | "향후계획" => {
            "- [의견 수렴 기한]까지 관계 부서 의견을 취합하고 반영 여부 검토\n- [시행 예정일]에 맞춰 확정 사항과 후속 절차 안내"
        }
        "추진경위" => {
            "- [최초 검토일]에 [검토 사유]로 논의를 시작하여 [관계 부서 협의 결과] 도출"
        }
        "사업개요" | "운영개요" => {
            "- (기간) [시작일 및 종료일]\n- (대상) [참여 범위와 규모]\n- (주요 과업) [단계별 실행 내용 및 소관 부서]"
        }
        "일반현황" | "현황및문제점" => {
            "- (현황) [기준일] 현재 [관리 대상 및 규모]를 기준으로 운영 중\n- (문제점) [발생 원인]에 따른 [영향 범위 및 구체적 사례]"
        }
        "개선방안" | "개선내용" | "개선사항" => {
            "- [현행 절차]를 [변경 절차]로 개선하고 적용 전후의 처리 결과를 비교하여 보완 사항 도출"
        }
        "적용방안" => {
            "- [시범 적용 대상]에 우선 적용한 후 현장 의견과 운영 결과를 반영하여 확대 여부 결정"
        }
        "결론" => "- [검토 대안별 비교 결과]를 종합하여 [채택 방안]으로 추진하고자 함",
        "기대효과" => {
            "- [업무 절차 개선]을 통해 [처리 시간 또는 비용]을 줄이고 [성과 확인 지표]로 개선 효과 점검"
        }
        "성과지표" => {
            "| 지표명 | 산정 기준 | 목표 | 확인 자료 |\n| --- | --- | --- | --- |\n| [성과 지표] | [계산식] | [목표치] | [자료 출처] |"
        }
        "교육결과" => {
            "- (참여 현황) 대상 [대상 인원] 중 [이수 인원] 이수\n- (분석 결과) [교육 평가 결과]를 바탕으로 보완이 필요한 과정 정리"
        }
        "점검대상" => {
            "- [대상 선정 기준]에 따라 [대상 시설과 구간]을 선정하고 [점검 범위]를 중심으로 확인"
        }
        "신청안내" => {
            "- 교육 참여 희망자는 [신청 기한]까지 [신청 경로]를 통해 소속 및 성명을 제출하여 주시기 바랍니다."
        }
        "추천대상" => {
            "- [공적 인정 기간] 동안 [포상 분야] 발전에 기여한 개인 또는 단체를 추천하여 주시기 바랍니다."
        }
        "신청자격" => {
            "- [신청 요건]을 갖추고 [제외 사유]에 해당하지 않는 경우 신청할 수 있습니다."
        }
        "유의사항" => "- 제출 전에 기재 내용과 증빙자료의 일치 여부를 확인하시기 바랍니다.",
        "주요내용" => {
            "- [추진 과제]별로 [세부 수행 내용]을 정리하고 [일정 및 담당 부서]에 따라 이행 여부 확인"
        }
        _ => "- [적용 대상과 세부 기준]을 확인한 후 [관련 절차와 일정]을 안내합니다.",
    };
    body.into()
}
fn parts(
    src: &Source,
    rule: &Rule,
    w: Option<&Workflow>,
    counts: &Counts,
    local: bool,
) -> Vec<Part> {
    let mut out = Vec::new();
    if let Some(w) = w {
        let [overview, detail, follow, when, place, who, how] = &w.labels;
        let get = |key: &str, other: &str| {
            src.fact(&format!("{key}|{other}"))
                .map(str::to_owned)
                .unwrap_or_else(|| format!("[{key}]"))
        };
        let external = matches!(
            w.id.as_str(),
            "notice" | "support" | "hiring" | "recruit" | "award" | "legislation" | "bid"
        );
        let date = get(
            when,
            if external {
                "신청마감|접수마감|신청기한|접수기한|제출기한|마감일"
            } else {
                "일시|일정"
            },
        );
        let location = get(
            place,
            if external {
                "접수처|제출처|신청처"
            } else {
                "장소"
            },
        );
        let audience = get(who, "대상|참여대상|신청대상|지원대상|응시대상");
        let method = get(how, "방식|접수방법|신청방법");
        let owner = get("담당 부서", "담당|담당자|소관부서|담당부서명");
        let title = compact(&src.title);
        let topic = w
            .topics
            .iter()
            .position(|t| title.contains(&compact(&t[0])));
        let subject = topic
            .map(|i| w.topics[i][0].clone())
            .or_else(|| {
                line(
                    src.title
                        .trim_end_matches("공고")
                        .trim_end_matches("모집")
                        .trim_end_matches("참여기업"),
                )
                .ok()
                .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| format!("[{}명]", w.name));
        let values = [
            ("subject", subject.as_str()),
            ("audience", &audience),
            ("mode", &method),
            ("owner", &owner),
            ("date", &date),
            ("place", &location),
        ];
        for id in &w.defaults {
            let part = match id.as_str() {
                "purpose" => {
                    if w.id == "hiring" && !title.is_empty() {
                        continue;
                    }
                    let default=match w.id.as_str(){
                        "support"=>format!("{audience}의 [해결할 애로 사항]을 개선하기 위해 [지원 분야]에 필요한 비용과 서비스를 지원하고자 합니다."),
                        "legislation"=>"현행 [관련 조항]의 운영 과정에서 나타난 [문제점]을 보완하여 [개정 목적]을 달성하려는 것입니다.".into(),
                        "notice"=>format!("「{subject}」의 참여자를 다음과 같이 모집합니다."),
                        "hiring"=>"[채용 분야]의 직무를 수행할 인재를 다음과 같이 공개 모집합니다.".into(),
                        "award"=>"[포상 분야] 발전에 기여한 유공자를 발굴하고자 다음과 같이 후보자 추천을 받습니다.".into(),
                        "bid"=>format!("「{subject}」의 수행기관 선정을 위한 입찰 사항을 다음과 같이 공고합니다."),
                        _=>format!("「{subject}」의 추진을 통해 [개선할 사항]을 보완하고 [달성할 목표]를 실현하고자 함")
                    };
                    Part::new(
                        &w.purpose,
                        format!("- {}", topic.map(|i| &w.topics[i][1]).unwrap_or(&default)),
                    )
                }
                "overview" => {
                    let body = match w.id.as_str() {
                        "support" => format!(
                            "- (사업명) {subject}\n- (사업 기간) {}\n- (주관 부서) {owner}",
                            get("사업 기간", "수행기간")
                        ),
                        "legislation" => format!(
                            "- 이 개정안에 의견이 있는 기관·단체 또는 개인은 {date}까지 의견서를 {location}에 제출하여 주시기 바랍니다."
                        ),
                        "hiring" => format!(
                            "- (원서 마감) {date}\n- (접수처) {location}\n- (제출 방법) {}",
                            get("제출 방법", "접수방법")
                        ),
                        _ => format!(
                            "- ({when}) {date}\n- ({place}) {location}\n- ({who}) {audience}\n- ({how}) {method}"
                        ),
                    };
                    Part::new(overview, body)
                }
                "detail" => {
                    let body = if let Some(i) = topic {
                        format!(
                            "- {}\n- {}\n- {}",
                            w.topics[i][2], w.focus[i][0], w.focus[i][1]
                        )
                    } else {
                        match w.id.as_str(){
                            "notice"=>format!("- {location}에서 {method} 방식으로 신청하고, 제출 후 접수 여부를 확인하시기 바랍니다."),
                            "support"=>format!("- {audience}의 [지원 분야]에 대해 [세부 지원 항목]을 지원합니다.\n- 지원 한도는 [산정 단위별 한도]이며 [지원 범위 및 제외 항목]을 확인하시기 바랍니다."),
                            "hiring"=>"- [전형별 심사 기준]에 따라 직무 수행에 필요한 자격과 역량을 심사합니다.\n- 전형별 선발 인원과 동점자 처리 기준은 [전형별 세부 기준]과 같습니다.".into(),
                            "legislation"=>"- [현행 조항 및 내용]을 [변경 내용]으로 개정함(안 제[조문 번호]조)".into(),
                            "award"=>"- 후보자의 공적을 확인한 후 [심사 기준]에 따라 공적의 구체성과 기여도를 심사합니다.".into(),
                            "bid"=>"- (입찰 방식) [입찰 및 계약 방식]\n- (제출 절차) [입찰서 제출 경로 및 확인 방법]".into(),
                            _=>format!("- {owner} 주관으로 [세부 과제]를 추진하고 [단계별 확인 사항]을 점검\n- [처리 결과 및 보완 사항]을 정리하여 관계 부서와 공유")
                        }
                    };
                    Part::new(detail, body)
                }
                "follow" => Part::new(follow, format!("- {}", w.follow)),
                "admin" => Part::new("행정 사항", format!("- {}", w.admin)),
                _ => {
                    let b = w
                        .blocks
                        .iter()
                        .find(|b| b.id == *id)
                        .expect("업무별 기본 문단");
                    let mut p = Part::new(&b.heading, expand(&b.body, &values).expect("문단 변수"));
                    p.terms.clone_from(&b.terms);
                    if w.id == "support" && id == "eligibility" {
                        p.heading = "지원 대상".into()
                    }
                    p
                }
            };
            out.push(part);
            if id == "detail" && matches!(w.id.as_str(), "support" | "notice" | "award") {
                out.push(Part::new("접수 기간",format!("- (접수 기한) {date}\n- 마감 시각까지 접수 절차를 완료하여 주시기 바랍니다.")));
                if w.id == "support" {
                    out.push(Part::new("신청 방법",format!("- (신청처) {location}\n- 신청서와 증빙자료를 {method} 방식으로 제출한 후 접수 여부를 확인하시기 바랍니다.")));
                }
            }
        }
        // Additional checks only when common in this issuer's own material.
        if local && counts["전체"] >= 5 {
            for b in &w.blocks {
                if !w.defaults.contains(&b.id)
                    && b.terms.iter().any(|t| {
                        counts.get(&compact(t)).copied().unwrap_or(0) * 5 >= counts["전체"]
                    })
                {
                    let mut p = Part::new(&b.heading, expand(&b.body, &values).expect("문단 변수"));
                    p.terms.clone_from(&b.terms);
                    p.conditional = true;
                    out.push(p)
                }
            }
            for [heading, terms, body] in extras().get(&w.id).into_iter().flatten() {
                if !terms
                    .split('|')
                    .any(|t| counts.get(t).copied().unwrap_or_default() * 5 >= counts["전체"])
                    || out.iter().any(|p| p.heading == *heading)
                {
                    continue;
                }
                let mut p = Part::new(heading, expand(body, &values).expect("보충 문단 변수"));
                p.terms = terms.split('|').map(str::to_owned).collect();
                p.conditional = true;
                let position = if heading == "지원 제외 대상" || heading == "응시 결격 사유"
                {
                    3.min(out.len())
                } else {
                    out.iter()
                        .position(|x| x.heading == "문의처")
                        .unwrap_or(out.len())
                };
                out.insert(position, p);
            }
        }
    }
    if w.is_none_or(|w| {
        (rule.id == w.style && w.id != "bid")
            || matches!(
                (rule.id.as_str(), w.id.as_str()),
                ("mss-recruit" | "mcst-call", "notice")
                    | ("ex-support", "support")
                    | ("ex-tunnel", "education")
            )
    }) && !(rule.id == "report" && w.is_some_and(|x| x.id != "report"))
    {
        for name in &rule.sections {
            let key = compact(name);
            if let Some(p) = out.iter_mut().find(|p| {
                variants(&p.key()).contains(&key.as_str())
                    || variants(&key).contains(&p.key().as_str())
            }) {
                p.rule = true;
                p.heading.clone_from(name);
            } else {
                let mut p = Part::new(name, fallback(name));
                p.rule = true;
                out.push(p);
            }
        }
    }
    out
}

pub fn analyze(md: &str, rule: &Rule, choice: &Choice) -> Review {
    if rule.origin.is_some() || md.trim().is_empty() {
        return Review::default();
    }
    let src = Source::parse(md);
    let w = src.job(rule, choice);
    let agency = src.issuer(rule, choice);
    let job = w.map_or("", |w| &w.id);
    let specific = stats().get(&agency).and_then(|s| s.get(job));
    let empty = Counts::new();
    let counts = specific
        .or_else(|| stats()["전체"].get(job))
        .unwrap_or(&empty);
    let mut review = Review {
        name: w.map_or(&rule.name, |w| &w.name).clone(),
        job: job.into(),
        reference: if specific.is_some() {
            agency.clone()
        } else {
            "전체 기관".into()
        },
        agency,
        sample: counts.get("전체").copied().unwrap_or_default(),
        ..Default::default()
    };
    let plan = parts(&src, rule, w, counts, specific.is_some());
    let mut next = src.tail;
    // Preserve source offsets while using the manuscript's line endings for inserted text.
    let crlf = md
        .split_once('\n')
        .is_some_and(|(line, _)| line.ends_with('\r'));
    let mut positions = BTreeMap::new();
    for p in plan.into_iter().rev() {
        let key = p.key();
        let mut names = variants(&key);
        if p.conditional
            && extras()
                .get(job)
                .is_some_and(|v| v.iter().any(|x| x[0] == p.heading))
        {
            names.extend(p.terms.iter().map(String::as_str))
        }
        match key.as_str() {
            "추진목적" => names.extend(["목적", "사업목적"]),
            "지원제외대상" => {
                names.extend(["신청제한", "지원제외", "제외대상", "신청자격및제한사항"])
            }
            "협약및유의사항" | "응시자유의사항" | "신청시유의사항" | "입찰유의사항" => {
                names.extend(variants("유의사항"))
            }
            "평가및선정절차" => names.extend(variants("선정절차및기준")),
            "입찰참가서류" => names.extend(variants("제출서류")),
            "사업비구성및지원조건" => {
                names.extend(["사업비", "지원조건", "자부담", "지원한도"])
            }
            "교육과정및운영순서" => names.extend(variants("교육과정")),
            "접수기간" | "신청기간" => names.extend(
                variants("접수기간")
                    .into_iter()
                    .chain(["추천마감", "원서마감"]),
            ),

            "지원대상" | "신청자격" => names.push("대상"),
            "채용분야및근무조건" => names.extend(variants("채용분야")),
            "교육결과관리" => names.extend(variants("이수확인및사후관리")),
            "향후일정" | "추진일정" => names.extend(variants("향후계획")),
            _ => (),
        }
        let matches = |s: &str| {
            names.iter().any(|&k| {
                s == k
                    || (!matches!(k, "지원조건" | "지원한도" | "지원범위")
                        && k.chars().count() >= 3
                        && (s.strip_prefix(k).is_some_and(|rest| rest.starts_with("및"))
                            || s.strip_suffix(k).is_some_and(|rest| rest.ends_with("및"))))
            })
        };
        let mut headings = src.headings.iter().filter(|h| matches(&h.key)).peekable();
        let first = headings.peek().copied();
        let existing = first.is_some();
        if let Some(h) = first {
            next = h.start
        }
        if headings.any(|h| h.filled) || src.present.iter().any(|s| matches(s)) {
            review.found.push(p.heading);
            continue;
        }
        let byte = first.map_or(next, |h| {
            src.headings
                .iter()
                .find(|other| other.start > h.start)
                .map_or(src.tail, |other| other.start)
        });
        let (term, hits) = names
            .iter()
            .copied()
            .chain(p.terms.iter().map(String::as_str))
            .filter_map(|k| counts.get(k).map(|n| (k.to_owned(), *n)))
            .max_by_key(|(_, n)| *n)
            .unwrap_or_default();
        let reason = if existing {
            "제목만 있고 본문이 비어 있습니다"
        } else if p.rule {
            "선택한 서식의 권장 항목"
        } else if p.conditional {
            "기관 자료에서 자주 언급된 항목"
        } else {
            "업무별 권장 항목"
        };
        let title = if existing {
            String::new()
        } else {
            format!("## {}\n\n", p.heading)
        };
        let prefix =
            if byte == 0 || md[..byte].ends_with("\n\n") || md[..byte].ends_with("\r\n\r\n") {
                ""
            } else if md[..byte].ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
        let mut text = format!("{prefix}{title}{}\n\n", p.body);
        if crlf {
            text = text.replace('\n', "\r\n");
        }
        review.items.push(Suggestion {
            heading: p.heading,
            body: p.body,
            reason: reason.into(),
            hits,
            term,
            existing,
            at: *positions
                .entry(byte)
                .or_insert_with(|| md[..byte].encode_utf16().count()),
            byte,
            text,
        });
    }
    review.items.reverse();
    review.items.sort_by_key(|x| (x.byte, !x.existing));
    review.found.reverse();
    review
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rule(id: &str) -> Rule {
        crate::markdown::rules()
            .into_iter()
            .find(|r| r.id == id)
            .unwrap()
    }
    fn check(md: &str, id: &str) -> Review {
        analyze(md, &rule(id), &Choice::default())
    }
    #[test]
    fn evidence_and_tables() {
        let md = &include_str!("../examples/문단추천-원고.md").replace("\r\n", "\n");
        let r = check(md, "report");
        assert_eq!(
            (&*r.agency, &*r.job, r.sample),
            ("중소벤처기업부", "support", 200)
        );
        for key in [
            "제출 서류",
            "사업 목적",
            "지원 대상",
            "지원 내용",
            "접수 기간",
        ] {
            assert!(r.found.contains(&key.to_string()), "{key} {:?}", r.found)
        }
        let output = r.complete(md);
        assert_eq!(output.matches("## 구비 서류").count(), 1);
        assert!(output.contains("기업지원 통합창구\n- 신청서"));
        assert!(output.contains("디지털전환지원팀([사업 문의 연락처])"));
        assert!(output.ends_with("붙임: 사업 신청서 1부.\n"));
        assert!(output.contains("## 지원 제외 대상"));
        assert!(check(&output, "report").items.is_empty());
    }
    #[test]
    fn preserve_windows_line_endings() {
        let lf = include_str!("../examples/문단추천-원고.md").replace("\r\n", "\n");
        let crlf = lf.replace('\n', "\r\n");
        let expected = check(&lf, "report").complete(&lf).replace('\n', "\r\n");
        assert_eq!(check(&crlf, "report").complete(&crlf), expected);
    }
    #[test]
    fn prose_empty_and_unicode() {
        let md = "# 문화체육관광부 채용 공고 🎵\n\n이메일로 접수합니다. 문의는 02-0000-0000으로 해 주세요.\n\n## 1. 구비 서류\n\n## 전형 일정\n\n4월 중 별도 안내\n";
        let r = check(md, "report");
        assert_eq!(r.job, "hiring");
        assert_eq!(r.agency, "문화체육관광부");
        for key in ["원서 접수", "문의처", "시험 일정"] {
            assert!(r.found.contains(&key.to_string()))
        }
        let x = r.items.iter().find(|x| x.heading == "제출 서류").unwrap();
        assert!(x.existing && !x.text.contains("##") && x.hits > 0);
        assert_eq!(
            x.at,
            md.split("## 전형").next().unwrap().encode_utf16().count()
        );
        assert!(!r.complete(md).contains("## 제출 서류"));
    }
    #[test]
    fn no_fake_facts() {
        let md = "# 지원사업 공고\n\n담당: 운영팀\n담당: 기획팀\n\n```md\n## 제출 서류\n제출서류: 가짜\n문의처: 예시\n```\n\n> 문의처: 예시\n\n<!-- 문의처: 예시 -->\n";
        let r = check(md, "mss-support");
        let contact = r.items.iter().find(|i| i.heading == "문의처").unwrap();
        assert!(contact.body.contains("[담당 부서]"));
        assert!(
            r.items
                .iter()
                .any(|i| i.heading == "제출 서류" && i.hits == 105)
        );
        let original = crate::markdown::rules()
            .into_iter()
            .find(|r| r.origin.is_some())
            .unwrap();
        assert!(analyze(md, &original, &Default::default()).items.is_empty());
    }
    #[test]
    fn institution_changes_coverage_and_unknowns_use_only_workflow() {
        let md = "# 2027년 채용 공고";
        let style = rule("mcst-job");
        let local = Choice {
            agency: "중소벤처기업부".into(),
            ..Default::default()
        };
        let unsure = Choice {
            agency: "자료 없는 기관".into(),
            ..Default::default()
        };
        let first = analyze(md, &style, &local);
        assert!(first.missing().contains(&"채용 서류 반환"));
        assert!(
            !analyze(md, &style, &unsure)
                .missing()
                .contains(&"채용 서류 반환")
        );
        assert!(
            analyze(&first.complete(md), &style, &local)
                .items
                .is_empty()
        );
    }
    #[test]
    fn structured_tables_protected_tail_and_partial_edits() {
        let md = "# 교육 실시 계획

| 교육 장소 | 교육 일시 |
| --- | --- |
| 본관 | 다음 주 |

## 주요 내용

## 향후 계획

보완 예정

```md
# 지원사업 공고
";
        let r = check(md, "ex-training");
        let out = r.complete(md);
        assert_eq!(out.matches("## 주요 내용").count(), 1);
        assert!(out.contains("(교육 장소) 본관"));
        assert!(out.ends_with(
            "```md
# 지원사업 공고
"
        ));
        assert!(check(&out, "ex-training").items.is_empty());
    }
    #[test]
    fn one_click_contact_does_not_mask_support_detail() {
        let md = "# 디지털 전환 지원사업 공고\n\n주관 부처: 중소벤처기업부\n\n## 지원 대상\n지역 중소기업\n\n## 구비 서류\n사업신청서\n";
        let before = check(md, "report");
        assert!(
            before
                .items
                .iter()
                .any(|x| x.heading == "지원 내용" && x.body.contains("지역 중소기업"))
        );
        for item in &before.items {
            let mut out = md.to_owned();
            out.insert_str(item.byte, &item.text);
            let after = check(&out, "report");
            assert_eq!(
                after.missing(),
                before
                    .missing()
                    .into_iter()
                    .filter(|&s| s != item.heading)
                    .collect::<Vec<_>>(),
                "{}",
                item.heading
            );
        }
    }
    #[test]
    fn all_workflows_one_pass() {
        for w in catalog() {
            let r = rule(&w.style);
            let c = Choice {
                job: w.id.clone(),
                agency: "공통".into(),
                manual: false,
            };
            let md = format!("# {}\n", w.topics[0][0]);
            let first = analyze(&md, &r, &c);
            let output = first.complete(&md);
            assert!(!first.items.is_empty());
            let again = analyze(&output, &r, &c);
            assert!(
                again.items.is_empty(),
                "{} {:?}",
                w.id,
                again.items.iter().map(|x| &x.heading).collect::<Vec<_>>()
            );
            crate::markdown::parse(&output, &r).unwrap();
        }
    }
}
