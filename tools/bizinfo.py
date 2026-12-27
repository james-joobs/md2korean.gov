"""Index centrally administered support programs, keeping portal provenance separate."""

import re
from argparse import ArgumentParser
from datetime import date

from bs4 import BeautifulSoup
from collect import Client, classify, database, five_years_back

BASE = "https://www.bizinfo.go.kr/sii/siia/selectSIIA200"


def parse(html):
    for row in BeautifulSoup(html, "html.parser").select("tbody tr"):
        cols = [t.get_text(strip=True) for t in row.select("td")]
        if len(cols) != 8:
            raise ValueError("지원사업 목록 열 변경")
        seq = re.search(r"pblancId=(PBLN_\d+)", row.select_one("a")["href"])[1]
        yield (
            f"{BASE}Detail.do?pblancId={seq}",
            cols[4],
            "기업마당·" + cols[1],
            date.fromisoformat(cols[6]),
            cols[2],
            classify(cols[2], "지원사업"),
        )


def index(db, client, args, closed):
    seen = set()
    start = args.start
    if args.resume:
        start = db.execute(
            "SELECT coalesce(max(page),0)+1 FROM crawl WHERE board_id=?",
            ("biz" + closed,),
        ).fetchone()[0]
    for page in range(start, start + args.pages):
        url = f"{BASE}View.do?schJrsdCodeTy=2&schEndAt={closed}&cpage={page}"
        html = client.fetch(url).decode()
        rows = list(parse(html))
        keys = {r[0] for r in rows}
        if not keys or keys <= seen:
            raise ValueError(f"목록 없음 또는 페이지 중복 {url}")
        seen.update(keys)
        oldest, newest = min(r[3] for r in rows), max(r[3] for r in rows)
        with db:
            db.executemany(
                "INSERT OR REPLACE INTO notice VALUES(?,?,?,?,?,?)",
                [r for r in rows if args.since <= r[3] <= args.until],
            )
            db.execute(
                "INSERT OR REPLACE INTO crawl VALUES(?,?,?,?,?,?)",
                ("biz" + closed, page, date.today(), len(rows), oldest, newest),
            )
        print(closed, page, oldest, newest, flush=True)
        if len(rows) < 15:
            break


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("--db", default="data/notices.db")
    parser.add_argument("--resume", action="store_true")
    parser.add_argument("--start", type=int, default=1)
    parser.add_argument("--pages", type=int, default=1)
    parser.add_argument("--status", choices=["Y", "N"], nargs="+", default=["N", "Y"])
    parser.add_argument(
        "--since", type=date.fromisoformat, default=five_years_back(date.today())
    )
    parser.add_argument("--until", type=date.fromisoformat, default=date.today())
    args = parser.parse_args()
    db, client = database(args.db), Client()
    for status in args.status:
        index(db, client, args, status)
