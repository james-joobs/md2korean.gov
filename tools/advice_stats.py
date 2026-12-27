"""Aggregate term evidence on the intersection of issuer and topic. No excerpts saved."""
import json
import sqlite3
from collections import Counter, defaultdict
from pathlib import Path

from analyze_language import compact, pages

KIND = {
    "채용": "hiring", "채용정보": "hiring", "지원사업": "support", "사업공고": "support",
    "포상": "award", "입찰": "bid", "입법·행정예고": "legislation", "공모·모집": "notice",
    "회의 결과": "meeting", "간담회": "meeting", "조사 결과": "report",
}


def build():
    cat = Path("catalog")
    config = json.loads((cat / "advice.json").read_text(encoding="utf-8"))
    jobs = json.loads((cat / "workflows.json").read_text(encoding="utf-8"))
    extras = json.loads((cat / "conditional.json").read_text(encoding="utf-8"))
    keys = set(config["aliases"])
    for sections in extras.values():
        for heading, words, _ in sections:
            keys.update(words.split("|"))
            keys.add(compact(heading))
    for variants in config["aliases"].values():
        keys.update(variants.split("|"))
    for job in jobs:
        keys.update(compact(v) for v in job["labels"] + [job["purpose"]])
        for b in job["blocks"]:
            keys.update(compact(v) for v in [b["heading"], *b["terms"]])
    keys = sorted(k for k in keys if len(k) >= 3)
    db = sqlite3.connect("file:data/notices.db?mode=ro", uri=True)
    groups = defaultdict(set)
    for sha, agency, kind, title in db.execute(
        "SELECT a.sha256,n.agency,n.kind,n.title FROM archive a JOIN notice n ON a.notice=n.url WHERE a.sha256 IS NOT NULL"
    ):
        if kind in ("법정서식", "전형 결과·면접"):
            continue
        topic = KIND.get(kind)
        if topic in (None, "notice"):
            title = compact(title)
            topic = next((name for name, words in config["signals"].items()
                          if any(k in title for k in words.split("|"))), topic)
        if topic:
            groups[sha].update([(agency, topic), ("전체", topic)])
    result = defaultdict(lambda: defaultdict(Counter))
    paths = [p for p in sorted(Path("data/originals").glob("*.hwp*")) if p.stem in groups]
    seen = set()
    for d in pages(paths, None):
        sha = Path(d["source"]).stem
        text = compact(d.get("text", ""))
        if not text or sha in seen:
            continue
        seen.add(sha)
        hits = ["전체", *(k for k in keys if k in text)]
        for agency, topic in groups[sha]:
            result[agency][topic].update(hits)
    if seen != set(groups):
        raise ValueError("파일 수 및 추출 실패 확인 필요")
    (cat / "advice-stats.json").write_text(
        json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(len(seen), len(result)-1, {k: v["전체"] for k, v in result["전체"].items()})


if __name__ == "__main__":
    build()
