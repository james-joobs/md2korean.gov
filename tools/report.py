"""Generate the offline aggregate and a review queue without copying notice contents."""

import json
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
from pathlib import Path
from statistics import median

from collect import database


def aggregate(db):
    result = []
    agencies = db.execute(
        "SELECT agency,count(*) FROM notice GROUP BY agency ORDER BY 2 DESC,1"
    )
    for agency, total in agencies:
        kinds = []
        for kind, count in db.execute(
            """SELECT kind,count(*) FROM notice
            WHERE agency=? GROUP BY kind ORDER BY 2 DESC,1""",
            (agency,),
        ):
            labels, sizes, digests = Counter(), [], set()
            tables = 0
            for digest, data in db.execute(
                """SELECT a.sha256,a.stats FROM attachment a
                JOIN notice n ON n.url=a.notice WHERE n.agency=? AND n.kind=? AND a.stats IS NOT NULL
                ORDER BY a.sha256""",
                (agency, kind),
            ):
                if digest in digests:
                    continue
                digests.add(digest)
                stats = json.loads(data)
                labels.update(stats["labels"])
                tables += bool(stats["tables"])
                if stats["body_pt"]:
                    sizes.append(stats["body_pt"])
            kinds.append(
                {
                    "kind": kind,
                    "count": count,
                    "files": len(digests),
                    "with_tables": tables,
                    "median_pt": median(sizes) if sizes else None,
                    "labels": dict(labels.most_common(8)),
                }
            )
        result.append({"agency": agency, "total": total, "kinds": kinds})
    return result


def candidates(report):
    """Suggest headings only from a fixed vocabulary; never ship source prose."""
    for a in report:
        for k in a["kinds"]:
            if k["files"] < 5:
                continue
            sections = [
                label for label, n in k["labels"].items() if n * 2 >= k["files"]
            ]
            if len(sections) < 2:
                continue
            key = (a["agency"] + "/" + k["kind"]).encode()
            yield {
                "id": "draft-" + sha256(key).hexdigest()[:12],
                "agency": a["agency"],
                "name": k["kind"] + " (검토용)",
                "number": "decimal",
                "bullet": "○",
                "body": min(15, max(11, round(k["median_pt"] or 13))),
                "title": 19,
                "color": "#24384D",
                "sections": sections,
            }


def index_templates(db, drafts):
    path = Path(__file__).resolve().parents[1] / "catalog" / "rules.json"
    builtin = json.loads(path.read_text(encoding="utf8"))
    builtin.extend(
        json.loads(path.with_name("originals.json").read_text(encoding="utf8"))
    )
    with db:
        db.execute("""CREATE TABLE IF NOT EXISTS template(
            id TEXT PRIMARY KEY, agency TEXT NOT NULL, name TEXT NOT NULL,
            stage TEXT CHECK(stage IN ('pilot','draft')), rule_json TEXT NOT NULL)""")
        # Rebuild this derived index from the source-controlled rules and current sample.
        db.execute("DELETE FROM template WHERE stage IN ('pilot','draft')")
        for stage, rules in (("pilot", builtin), ("draft", drafts)):
            db.executemany(
                "INSERT INTO template VALUES(?,?,?,?,?)",
                [
                    (
                        r["id"],
                        r["agency"],
                        r["name"],
                        stage,
                        json.dumps(r, ensure_ascii=False),
                    )
                    for r in rules
                ],
            )


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("--db", default="data/notices.db")
    parser.add_argument("--output", default="catalog/summary.json")
    parser.add_argument("--drafts", help="검토용 서식 JSON")
    args = parser.parse_args()
    db = database(args.db)
    report = aggregate(db)
    Path(args.output).write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf8"
    )
    drafts = list(candidates(report))
    index_templates(db, drafts)
    if args.drafts:
        Path(args.drafts).write_text(
            json.dumps(drafts, ensure_ascii=False, indent=2) + chr(10), encoding="utf8"
        )
    print(len(report), "기관명", sum(x["total"] for x in report), "게시물")
    print(
        *db.execute(
            "SELECT count(stats),count(distinct sha256),count(error) FROM attachment"
        ).fetchone(),
        "(분석 성공, 고유 파일, 검토 대상)",
    )
