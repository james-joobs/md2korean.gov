#![cfg_attr(all(windows, feature = "desktop"), windows_subsystem = "windows")]
mod blocks;
mod catalog;
mod forms;
mod import;
mod markdown;
mod matching;
mod render;
mod style;
mod workflow;
use anyhow::{Context, Result, bail};
use markdown::{parse, rules};
use render::Rendered;
use std::{env, fs, path::Path};

fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [] => {
            #[cfg(feature = "desktop")]
            return desktop::run();
            #[cfg(not(feature = "desktop"))]
            bail!("서식 목록은 md2gov list로 확인하세요.");
        }
        [key] if key == "list" => {
            for r in rules() {
                println!("{}\t{} · {}", r.id, r.agency, r.name);
            }
        }
        [key, input, out] if key == "draft" => {
            anyhow::ensure!(
                fs::metadata(input)?.len() <= 100_000,
                "간편 작성 입력은 100KB 이하여야 합니다."
            );
            let input = serde_json::from_slice(&fs::read(input)?)?;
            let draft = workflow::assemble(&input)?;
            import::save_md(Path::new(out), &draft.text)?;
            println!("{} · 남은 입력 {}개", draft.title, draft.prompts.len());
        }
        [key, input, out] if key == "extract" => {
            let md = import::read(Path::new(input))?;
            import::save_md(Path::new(out), &md.text)?;
            for w in md.warnings {
                eprintln!("{w}");
            }
            println!("{out} · {}자", md.text.chars().count());
        }
        [key, id, input] | [key, id, input, _]
            if (key == "recommend" && args.len() == 3)
                || (key == "complete" && args.len() == 4) =>
        {
            let rule = rules()
                .into_iter()
                .find(|r| r.id == *id)
                .context("서식 ID를 확인하세요.")?;
            anyhow::ensure!(
                rule.origin.is_none(),
                "원본 서식은 지정 입력란만 사용할 수 있습니다."
            );
            anyhow::ensure!(
                fs::metadata(input)?.len() <= 2_000_000,
                "입력 파일은 2 MB 이하여야 합니다."
            );
            let md = fs::read_to_string(input)?;
            let review = workflow::advice::analyze(&md, &rule, &Default::default());
            if let Some(out) = args.get(3) {
                import::save_md(Path::new(out), &review.complete(&md))?;
            } else {
                println!("{}", serde_json::to_string_pretty(&review)?)
            }
        }
        [key, input] if key == "suggest" => {
            anyhow::ensure!(
                fs::metadata(input)?.len() <= 2_000_000,
                "입력 파일은 2 MB 이하여야 합니다."
            );
            let ranked = matching::recommend::rank(&fs::read_to_string(input)?);
            println!(
                "{}",
                serde_json::to_string_pretty(&ranked.iter().take(3).collect::<Vec<_>>())?
            );
        }
        [key, id, input] if key == "map-form" => {
            let rule = rules()
                .into_iter()
                .find(|r| r.id == *id)
                .context("서식 ID를 확인하세요.")?;
            let result =
                matching::analyze(&fs::read_to_string(input)?, &rule, &Default::default())?;
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
        [key, id, input, out] if key == "convert" => {
            let rule = rules()
                .into_iter()
                .find(|r| r.id == *id)
                .context("서식 ID를 확인하세요. md2gov list")?;
            let source = fs::read_to_string(input)?;
            let doc = if rule.origin.is_some() {
                let m = matching::analyze(&source, &rule, &Default::default())?;
                anyhow::ensure!(
                    m.filled > 0 || forms::parse(&source, &rule).is_ok(),
                    "입력값을 찾을 수 없습니다. map-form으로 항목을 확인하세요."
                );
                parse(&m.text, &rule)?
            } else {
                parse(&source, &rule)?
            };
            if rule.origin.is_none() {
                let review = workflow::advice::analyze(&source, &rule, &Default::default());
                if !review.missing().is_empty() {
                    eprintln!("추천 문단 · {}", review.missing().join(", "));
                }
            } else if !doc.missing.is_empty() {
                eprintln!("미입력 항목 · {}", doc.missing.join(", "));
            }
            for msg in &doc.warnings {
                eprintln!("{msg}");
            }
            let file = Rendered::create(&doc, &rule)?;
            file.save(Path::new(out))?;
            println!("{out} · {}쪽 · 표 {}개", file.pages, doc.table_count(&rule));
        }
        _ => bail!(
            "md2gov list | md2gov suggest <원고.md> | md2gov map-form <서식 ID> <입력.md> | md2gov recommend <서식 ID> <입력.md> | md2gov complete <서식 ID> <입력.md> <출력.md> | md2gov draft <입력.json> <출력.md> | md2gov extract <입력.hwpx> <출력.md> | md2gov convert <서식 ID> <입력.md> <출력.hwpx>"
        ),
    }
    Ok(())
}
#[cfg(feature = "desktop")]
mod desktop;
