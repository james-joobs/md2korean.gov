"""Public notice indexer. Online workstation only. One sequential worker per host."""

import argparse
import re
import sqlite3
import time
from datetime import date
from pathlib import Path
from urllib.parse import urljoin, urlsplit
from urllib.robotparser import RobotFileParser

import requests
from bs4 import BeautifulSoup

MSS = "https://www.mss.go.kr/site/smba/ex/bbs/"
MCST = "https://www.mcst.go.kr/site/s_notice/notice/"
BOARDS = {
    "job": ("문화체육관광부", "채용정보"),
    "notice": ("문화체육관광부", "공지사항"),
    "310": ("중소벤처기업부", "사업공고"),
    "83": ("중소벤처기업부", "채용정보"),
    "126": ("중소벤처기업부", "입법·행정예고"),
    "81": ("중소벤처기업부", "공지사항"),
    "125": ("중소벤처기업부", "훈령·예규·고시·공고"),
}
EXTRA = {"125": "&ext6=Y", "126": "&searchRltnYn=Y"}
UA = "MD2Gov/0.1 (public notice template research)"
SCHEMA = """
CREATE TABLE IF NOT EXISTS notice(
 url TEXT PRIMARY KEY, agency TEXT, board TEXT, published TEXT, title TEXT, kind TEXT);
CREATE TABLE IF NOT EXISTS attachment(
 url TEXT PRIMARY KEY, notice TEXT REFERENCES notice(url), sha256 TEXT, stats TEXT, error TEXT);
CREATE TABLE IF NOT EXISTS crawl(
 board_id TEXT, page INTEGER, fetched TEXT, rows INTEGER, oldest TEXT, newest TEXT,
 PRIMARY KEY(board_id,page));
"""


def classify(title, board):
    for pattern, kind in [
        ("합격|면접|시험결과", "전형 결과·면접"),
        ("채용|임용|선발|공무직", "채용"),
        ("행정예고|입법예고|입법 예고|행정 예고", "입법·행정예고"),
        ("포상|유공자|표창", "포상"),
        ("입찰|용역", "입찰"),
        ("일부개정|전부개정|고시|훈령|예규", "규정·고시"),
        ("공모|모집|공개모집", "공모·모집"),
        ("지원사업|지원계획|사업화|융자", "지원사업"),
    ]:
        if re.search(pattern, title):
            return kind
    return board


class Client:
    def __init__(self):
        self.http = requests.Session()
        self.http.headers["User-Agent"] = UA
        self.rules = {}
        self.last = 0

    def fetch(self, url, limit=5_000_000):
        parts = urlsplit(url)
        if parts.scheme != "https" or parts.netloc not in {
            "www.mss.go.kr",
            "www.mcst.go.kr",
            "www.bizinfo.go.kr",
        }:
            raise ValueError("Unsupported source")
        if parts.netloc not in self.rules:
            robots = RobotFileParser()
            robots.parse(
                self.raw(urljoin(url, "/robots.txt"), 500_000).decode().splitlines()
            )
            self.rules[parts.netloc] = robots
        if not self.rules[parts.netloc].can_fetch(UA, url):
            raise ValueError("robots.txt disallows request")
        for attempt in range(3):
            try:
                return self.raw(url, limit)
            except (requests.ConnectionError, requests.Timeout):
                if attempt == 2:
                    raise
                time.sleep(4 * (attempt + 1))

    def raw(self, url, limit):
        time.sleep(max(0, self.last + 2.1 - time.monotonic()))
        self.last = time.monotonic()
        with self.http.get(url, timeout=20, stream=True, allow_redirects=False) as resp:
            resp.raise_for_status()
            if resp.status_code != 200:
                raise ValueError(f"Unexpected HTTP {resp.status_code}")
            buf = bytearray()
            for chunk in resp.iter_content(65536):
                buf.extend(chunk)
                if len(buf) > limit:
                    raise ValueError("Response too large")
            return bytes(buf)


def five_years_back(today):
    day = 28 if (today.month, today.day) == (2, 29) else today.day
    return today.replace(day=day, year=today.year - 5)


def listing(board, page):
    if board.isdigit():
        return f"{MSS}List.do?cbIdx={board}{EXTRA.get(board, '')}&pageIndex={page}"
    return f"{MCST}{board}List.jsp?pCurrentPage={page}"


def parse(html, board):
    soup = BeautifulSoup(html, "html.parser")
    for row in soup.select("tbody tr"):
        if board.isdigit():
            match = re.search(r"doBbsFView\('(\d+)','(\d+)'", str(row))
            if not match or match[1] != board:
                continue
            url = f"{MSS}View.do?bcIdx={match[2]}&cbIdx={board}"
            link = row.select_one(".subject a")
            title = row.get("title") or link.get("title") or link.get_text(strip=True)
            dates = [c.get_text(strip=True) for c in row.select("td:not(.mobile)")]
            stamp = next(d for d in dates if re.fullmatch(r"\d{4}\.\d\d\.\d\d", d))
            files = [
                urljoin(MSS, t["data-href"])
                for t in row.select("td:not(.mobile) .single-file[data-href]")
                if re.search(r"\.hwpx?$", t["data-href"], re.IGNORECASE)
            ]
        else:
            link = row.select_one("td.tit_wrap a[onclick]")
            if not link:
                continue
            seq = re.search(r"fnView\((\d+)\)", link["onclick"])[1]
            url = f"{MCST}{board}View.jsp?pSeq={seq}"
            title = link["title"]
            stamp = row.select_one('[aria-label="게시일"]').get_text(strip=True)
            files = []
        yield (
            url,
            date.fromisoformat(stamp.strip(".").replace(".", "-")),
            " ".join(title.split()),
            files,
        )


def database(path):
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    sqlite3.register_adapter(date, date.isoformat)
    db = sqlite3.connect(path, timeout=30)
    db.executescript(SCHEMA)
    return db


def index(db, client, board, args):
    agency, name = BOARDS[board]
    seen = set()
    start = args.start
    if args.resume:
        start = db.execute(
            "SELECT coalesce(max(page),0)+1 FROM crawl WHERE board_id=?", (board,)
        ).fetchone()[0]
    for page in range(start, start + args.pages):
        html = client.fetch(listing(board, page)).decode("utf8")
        rows = list(parse(html, board))
        current = {r[0] for r in rows}
        if not current or current <= seen:
            raise ValueError(f"Empty or repeated listing at {page}")
        seen.update(current)
        oldest, newest = min(r[1] for r in rows), max(r[1] for r in rows)
        with db:
            for url, stamp, title, files in rows:
                if args.since <= stamp <= args.until:
                    db.execute(
                        """INSERT INTO notice VALUES(?,?,?,?,?,?) ON CONFLICT(url)
                      DO UPDATE SET title=excluded.title, kind=excluded.kind, published=excluded.published""",
                        (url, agency, name, stamp, title, classify(title, name)),
                    )
                    db.executemany(
                        "INSERT OR IGNORE INTO attachment(url,notice) VALUES(?,?)",
                        [(f, url) for f in files],
                    )
            db.execute(
                "INSERT OR REPLACE INTO crawl VALUES(?,?,?,?,?,?)",
                (board, page, date.today(), len(rows), oldest, newest),
            )
        print(board, page, len(rows), oldest, newest, flush=True)
        if newest < args.since or len(rows) < 10:
            break
        if board.isdigit():
            pages = re.findall(r"doBbsFPag\((\d+)\)", html)
        else:
            pages = re.findall(r"pCurrentPage=(\d+)", html)
        if pages and max(map(int, pages)) <= page:
            break


if __name__ == "__main__":
    today = date.today()
    parser = argparse.ArgumentParser()
    parser.add_argument("--db", default="data/notices.db")
    parser.add_argument("--boards", nargs="+", choices=BOARDS, default=list(BOARDS))
    parser.add_argument(
        "--since", type=date.fromisoformat, default=five_years_back(today)
    )
    parser.add_argument("--until", type=date.fromisoformat, default=today)
    parser.add_argument("--resume", action="store_true")
    parser.add_argument("--start", type=int, default=1)
    parser.add_argument("--pages", type=int, default=1)
    args = parser.parse_args()
    db = database(args.db)
    client = Client()
    for board in args.boards:
        index(db, client, board, args)
