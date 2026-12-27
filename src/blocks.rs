//! Line commands for Korean administrative documents.
use crate::markdown::{Block, Layout, Rule};
use anyhow::{Result, ensure};

fn table(design: &'static str, rows: Vec<Vec<String>>) -> Block {
    Block::Table { rows, design }
}
fn split_items(s: &str) -> Vec<String> {
    s.replace("<br/>", "<br>")
        .replace("<br />", "<br>")
        .split("<br>")
        .map(|s| s.trim().to_owned())
        .collect()
}
fn label(prefix: &str, s: &str) -> String {
    if s.is_empty() || s.starts_with(prefix) {
        s.to_owned()
    } else {
        format!("{prefix} {s}")
    }
}
fn flow(raw: &str) -> Result<Block> {
    let mut columns = vec![];
    for line in raw.lines() {
        let r = line.trim().trim_start_matches('|').trim_end_matches('|');
        if r.is_empty() || r.chars().all(|c| " -|:".contains(c)) {
            continue;
        }
        let mut cells = vec![String::new()];
        for c in r.chars() {
            let last = cells.last_mut().unwrap();
            if c == '|' && last.ends_with('\\') {
                last.pop();
                last.push(c)
            } else if c == '|' {
                cells.push(String::new())
            } else {
                last.push(c)
            }
        }
        ensure!(
            cells.len() == 3,
            "순서표 각 줄은 단계 | 내용 | 구분 3칸입니다."
        );
        if cells[0].trim() == "단계" && cells[1].trim() == "내용" {
            continue;
        }
        columns.push((
            cells[0].trim().to_owned(),
            split_items(cells[1].trim()),
            cells[2].trim().to_owned(),
        ));
    }
    ensure!(
        (3..=5).contains(&columns.len()),
        "순서표에는 3~5개 단계를 입력하세요."
    );
    let n = columns.iter().map(|x| x.1.len()).max().unwrap();
    ensure!(n <= 10, "순서표는 단계당 10줄 이하로 작성하세요.");
    let mut rows = vec![columns.iter().map(|x| x.0.clone()).collect()];
    for i in 0..n {
        rows.push(
            columns
                .iter()
                .map(|x| x.1.get(i).map(|s| label("▪", s)).unwrap_or_default())
                .collect(),
        );
    }
    rows.push(columns.iter().map(|x| x.2.clone()).collect());
    Ok(table("flow", rows))
}

const TOKEN: &str = "MD2GOVBLOCK_";
pub fn normalize(md: &str, rule: &Rule) -> Result<(String, Vec<Block>)> {
    let mut out = String::new();
    let mut extra = Vec::new();
    let mut fence = None;
    let mut iter = md.lines().peekable();
    let mut attached = [0usize, 0];
    let mut title = false;
    while let Some(line) = iter.next() {
        let t = line.trim_start();
        if let Some(c) = t.chars().next().filter(|c| *c == '\u{60}' || *c == '~') {
            let n = t.chars().take_while(|v| *v == c).count();
            if let Some((k, count)) = fence {
                if c == k && n >= count && t[n..].trim().is_empty() {
                    fence = None
                }
            } else if n >= 3 {
                fence = Some((c, n));
            }
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if fence.is_some() || line.starts_with("    ") || line.starts_with('\t') {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if t.starts_with("# ") {
            if !title && rule.layout != Layout::Plain {
                let parts: Vec<_> = t.rsplitn(3, [':', '：']).map(str::trim).collect();
                if let [ext, owner, heading] = parts.as_slice()
                    && (2..=6).contains(&ext.len())
                    && ext.bytes().all(|b| b.is_ascii_digit())
                    && !owner.is_empty()
                    && heading.len() > 2
                {
                    title = true;
                    out += &format!("{heading}\n\n담당: {owner} (내선 {ext})\n\n");
                    continue;
                }
            }
            if title && rule.layout != Layout::Plain {
                out.push('#');
            }
            title = true;
        }
        let block = if t.trim() == "[목차]" {
            Some(table("toc", vec![vec!["목차".into()]]))
        } else if t.trim() == "[순서표]" {
            let mut rows = String::new();
            while iter.peek().is_some_and(|s| s.trim_start().starts_with('|')) {
                rows.push_str(iter.next().unwrap());
                rows.push('\n');
            }
            Some(flow(&rows)?)
        } else if let Some((key, body)) = t.split_once([':', '：']) {
            let (key, body) = (key.trim(), body.trim());
            let base = key.trim_end_matches(|c: char| c.is_ascii_digit()).trim();
            match base {
                "제목" | "소제목" | "네모" | "원" | "바" => {
                    let prefix = match base {
                        "제목" => {
                            title = true;
                            "#"
                        }
                        "원" => "-",
                        "바" => "  -",
                        _ => "##",
                    };
                    if base != "바" {
                        out.push('\n');
                    }
                    out += &format!("{prefix} {body}\n");
                    continue;
                }
                "요약" => Some(table("summary", vec![vec![label("◈", body)]])),
                "글상자" => Some(table(
                    "note",
                    split_items(body).into_iter().map(|s| vec![s]).collect(),
                )),
                "붙임" | "별첨" => {
                    let counter = &mut attached[usize::from(base == "별첨")];
                    *counter += 1;
                    if let Ok(n) = key[base.len()..].trim().parse::<usize>() {
                        *counter = n.min(9999)
                    }
                    Some(table(
                        "attach",
                        vec![vec![format!("{base}{counter}"), body.to_owned()]],
                    ))
                }
                "꺾쇠박스" | "꺽쇠박스" => {
                    let (name, items) = body.split_once(['|', ':', '：']).unwrap_or((body, ""));
                    let mut rows = vec![vec![name.trim().into()]];
                    rows.extend(split_items(items).iter().map(|s| vec![label("○", s)]));
                    Some(table("frame", rows))
                }
                "날짜" | "일자" | "담당" => {
                    out += &format!("\n{key}: {body}\n\n");
                    continue;
                }
                _ => None,
            }
        } else {
            None
        };
        if let Some(block) = block {
            if extra.is_empty() {
                ensure!(!md.contains(TOKEN), "원고에 예약된 블록 이름이 있습니다.");
            }
            if let Block::Table { ref rows, .. } = block {
                ensure!(rows.len() <= 500, "상자 크기 초과");
            }
            out += &format!("\n{TOKEN}{}\n\n", extra.len());
            extra.push(block);
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    Ok((out, extra))
}

pub fn expand(blocks: Vec<Block>, extra: Vec<Block>, rule: &Rule) -> Result<Vec<Block>> {
    let mut result = vec![];
    let mut extra = extra;
    for item in &mut extra {
        if let Block::Table {
            design: "toc",
            rows,
        } = item
        {
            for block in &blocks {
                if let Block::Heading { level: 1, text } = block {
                    rows.push(vec![text.clone()]);
                }
            }
            ensure!(rows.len() <= 500, "목차는 499항목까지 지원합니다.");
        }
    }
    let mut items = extra.into_iter().enumerate().peekable();
    for block in blocks {
        if let Block::Paragraph { ref text } = block
            && let Some((index, _)) = items.peek()
            && text == &format!("{TOKEN}{index}")
        {
            result.push(items.next().unwrap().1);
            continue;
        }
        if rule.layout == Layout::Band
            && let Block::Heading { level: 1, ref text } = block
            && let Some((number, title)) = text.split_once(char::is_whitespace)
        {
            result.push(table(
                "band",
                vec![vec![number.to_owned(), title.trim().into()]],
            ));
            continue;
        }
        result.push(block);
    }
    ensure!(
        items.next().is_none(),
        "상자 위아래에 빈 줄을 추가해 주세요."
    );
    Ok(result)
}

#[cfg(test)]
mod tests {
    use crate::{parse, rules};
    #[test]
    fn video_syntax() {
        let r = rules().into_iter().find(|r| r.id == "ex-plan").unwrap();
        let d=parse("# 한국도로공사 계획:○○처장 담당자:1234\n# 사업개요\n요약: 핵심\n꺽쇠박스: 경과: 1월<br>2월\n붙임: 자료\n별첨: 추가\n",&r).unwrap();
        assert_eq!(d.title, "한국도로공사 계획");
        assert!(d.spec().to_string().contains("내선 1234"));
        assert_eq!(d.tables().count(), 5);
        let flow = "# 제목\n\n[순서표]\n|---|---|---|\n";
        for n in 2..=6 {
            let result = parse(
                &format!("{flow}{}", "|단계명|세부<br>내용|일정|\n".repeat(n)),
                &r,
            );
            if (3..=5).contains(&n) {
                let doc = result.unwrap();
                let rows = doc.tables().next().unwrap();
                assert_eq!(rows.len(), 4);
                assert_eq!(rows[0].len(), n);
            } else {
                assert!(result.is_err());
            }
        }
        assert_eq!(
            parse("# 제목\n\n~~~\n요약: 코드\n~~~", &r)
                .unwrap()
                .tables()
                .count(),
            0
        );
    }
}
