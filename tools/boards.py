"""Collect dated notices and Hangul links from ministry boards in page order or interleaved by year."""

import re
from argparse import ArgumentParser
from datetime import date
from urllib.parse import urljoin

from bs4 import BeautifulSoup
from collect import classify
from harvest import SCHEMA, SINCE, TODAY, Reader, database, store

BOARDS = {
    "mois": (
        "행정안전부",
        "알립니다",
        "https://www.mois.go.kr/frt/bbs/type013/commonSelectBoardList.do?bbsId=BBSMSTR_000000000006&pageIndex=",
        65,
    ),
    "moel": (
        "고용노동부",
        "공지사항",
        "https://www.moel.go.kr/news/notice/noticeList.do?pageIndex=",
        83,
    ),
    "fsc": ("금융위원회", "고시·공고", "https://www.fsc.go.kr/po040200?curPage=", 61),
    "mof": (
        "해양수산부",
        "공지사항",
        "https://www.mof.go.kr/doc/ko/selectDocList.do?menuSeq=375&bbsSeq=9&paginationInfo.currentPageNo=",
        46,
    ),
}


def files(base, doc):
    result = {}
    for a in doc.select("a[href]"):
        link = re.sub(r";jsessionid=[^?]+", "", a["href"])
        if not link.startswith(
            (
                "/common/downloadFile.do?",
                "/cmm/fms/FileDown.do?",
                "/comm/getFile?",
                "/jfile/readDownloadFile.do?",
            )
        ):
            continue
        name = re.split(
            r"\.hwpx?\b", a.get("title") or a.get_text(strip=True), flags=re.IGNORECASE
        )
        if len(name) < 2:
            continue
        result[urljoin(base, link)] = name[0].strip()
    return result


def parse(html, key):
    agency, board, base, _ = BOARDS[key]
    doc = BeautifulSoup(html, "html.parser")
    selector = {
        "mois": 'tbody tr a[href*="nttId="]',
        "moel": 'tr a[href*="noticeView.do?bbs_seq="]',
        "mof": 'tr a.link-t[onclick*="fn_selectDoc"]',
        "fsc": '.subject a[href^="/po040200/"]',
    }[key]
    for a in doc.select(selector):
        row = a.find_parent("li" if key == "fsc" else "tr")
        if not row:
            continue
        links = files(base, row)
        if key == "mof":
            seq = re.search(r"'(\d+)'", a["onclick"])[1]
            url = urljoin(base, "selectDoc.do?docSeq=" + seq + "&menuSeq=375&bbsSeq=9")
        else:
            url = urljoin(base, re.sub(r";jsessionid=[^?]+", "", a["href"]))
            if key == "fsc":
                url = url.split("?")[0]
        stamp = None
        for el in row.select("td,.day"):
            t = el.get_text(strip=True)
            if re.fullmatch(r"20\d\d[.-]\d\d[.-]\d\d\.?", t):
                stamp = date.fromisoformat(t.rstrip(".").replace(".", "-"))
        if not stamp:
            continue
        title = " ".join(
            (a.get("title") if key == "moel" else a.get_text(" ", strip=True)).split()
        )
        yield (url, agency, board, stamp, title, classify(title, board)), links


def run(args):
    db = database("data/notices.db")
    db.executescript(SCHEMA)
    client = Reader()
    key = args.source
    _, _, base, step = BOARDS[key]
    pages = range(args.start, args.start + args.pages)
    if args.spread:
        pages = sorted(pages, key=lambda i: (i % step, i))
    for page in pages:
        prior = db.execute(
            "select 1 from crawl where board_id=? and page=?", (key, page)
        ).fetchone()
        if prior and not args.refresh:
            continue
        try:
            rows = list(parse(client.fetch(base + str(page)), key))
            if not rows:
                break
            eligible = [(r, f) for r, f in rows if SINCE <= r[3] <= TODAY]
            with db:
                for row, links in eligible:
                    db.execute("insert or ignore into notice values(?,?,?,?,?,?)", row)
                    db.executemany(
                        "insert or ignore into attachment(url,notice) values(?,?)",
                        [(link, row[0]) for link in links],
                    )
                db.execute(
                    "insert or replace into crawl values(?,?,?,?,?,?)",
                    (
                        key,
                        page,
                        TODAY,
                        len(rows),
                        min(r[3] for r, _ in rows),
                        max(r[3] for r, _ in rows),
                    ),
                )
            print(key, page, len(eligible), rows[-1][0][3], flush=True)
            if not eligible and not args.spread:
                break
        except ValueError as exc:
            print(exc, flush=True)
            if "429" in str(exc):
                break
            continue
        remaining = [
            (r, f)
            for r, f in eligible
            if not db.execute(
                "select 1 from detail_check where url=?", (r[0],)
            ).fetchone()
        ]
        for row, links in remaining[: args.details]:
            if key in ["mois", "moel"]:
                links = files(
                    row[0], BeautifulSoup(client.fetch(row[0]), "html.parser")
                )
            for link, name in links.items():
                store(db, client, row[0], link, name)
            with db:
                db.execute(
                    "insert or replace into detail_check values(?,?,?)",
                    (row[0], TODAY, len(links)),
                )


if __name__ == "__main__":
    p = ArgumentParser()
    p.add_argument("source", choices=BOARDS)
    p.add_argument("--pages", type=int, default=1)
    p.add_argument("--start", type=int, default=1)
    p.add_argument("--details", type=int, default=10)
    p.add_argument("--refresh", action="store_true")
    p.add_argument("--spread", action="store_true")
    run(p.parse_args())
