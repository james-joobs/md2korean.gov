"""한국도로공사 공개 자료의 목록과 공개 본문 항목을 수집한다. 원문 파일 요청은 하지 않는다."""

import argparse
import json
import re
import subprocess
import time
from datetime import date
from pathlib import Path
from urllib.parse import urlencode
from urllib.robotparser import RobotFileParser

from bs4 import BeautifulSoup
from collect import UA, database

ROOT = "https://www.codil.or.kr/"
FIELDS = [
    "사업개요",
    "일반현황",
    "추진배경",
    "추진목적",
    "추진경위",
    "추진경과",
    "추진계획",
    "검토배경",
    "현황및문제점",
    "개선내용",
    "개선방안",
    "기대효과",
    "적용방안",
    "향후계획",
    "추진일정",
    "결론",
    "붙임파일",
]
SCHEMA = """CREATE TABLE IF NOT EXISTS road(
 code TEXT PRIMARY KEY,url TEXT UNIQUE,title TEXT,author TEXT,kind TEXT,
 collected TEXT, year TEXT, fields TEXT)"""


def fetch(url):
    time.sleep(2.2)
    return subprocess.run(
        [
            "curl",
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "20",
            "--max-filesize",
            "5000000",
            "-A",
            UA,
            url,
        ],
        stdout=subprocess.PIPE,
        check=True,
    ).stdout.decode("utf8")


def kind(title):
    for key, value in [
        ("계획", "추진계획"),
        ("안전|재해|위험|사고", "안전관리"),
        ("검토|분석|평가", "기술검토"),
        ("개선|절감|최적화", "개선방안"),
        ("기준|지침|가이드", "업무기준"),
        ("적용|활용|도입", "적용방안"),
    ]:
        if re.search(key, title):
            return value
    return "기타 기술자료"


def listing(html):
    soup = BeautifulSoup(html, "html.parser")
    for tr in soup.select("tr[onclick]"):
        match = re.search(r"(viewDtl\w+\.do).*?pMetaCode=([A-Z0-9]+)", tr["onclick"])
        if not match:
            continue
        title = re.sub(r"^\d+\.\s*", "", tr.get_text(strip=True))
        author = tr.find_next_sibling("tr").select_one("dd").get_text(strip=True)
        if "한국도로공사" in author:
            yield (
                match[2],
                ROOT + match[1] + "?pMetaCode=" + match[2] + "&gubun=costSave",
                title,
                author,
                kind(title),
            )


def extract(html):
    soup = BeautifulSoup(html, "html.parser")
    table = soup.select_one("table")
    if not table:
        raise ValueError("상세 정보 없음")
    body = "".join(table.stripped_strings)
    if "한국도로공사" not in body:
        raise ValueError("기관명 불일치")
    year = re.search(r"발행일\s*(\d{4})", body)
    clean = re.sub(r"\s+", "", body)
    return year[1] if year else None, [f for f in FIELDS if f in clean]


def collect(db, pages, details):
    rules = RobotFileParser()
    rules.parse(fetch(ROOT + "robots.txt").splitlines())

    def public(url):
        if not url.startswith(ROOT) or not rules.can_fetch(UA, url):
            raise ValueError("허용된 목록만 수집 가능")
        return fetch(url)

    seeds = ["EDGCODA00231", "EDGCODA00526", "EDGCODA01026"]
    for code in seeds:
        if db.execute("SELECT 1 FROM road WHERE code=?", (code,)).fetchone():
            continue
        url = ROOT + "viewDtlCostSave.do?gubun=costsave&pMetaCode=" + code
        html = public(url)
        year, fields = extract(html)
        title = (
            BeautifulSoup(html, "html.parser")
            .select_one("table th")
            .find_next("td")
            .get_text(strip=True)
        )
        with db:
            db.execute(
                "INSERT OR IGNORE INTO road VALUES(?,?,?,?,?,?,?,?)",
                (
                    code,
                    url,
                    title,
                    "한국도로공사",
                    kind(title),
                    date.today(),
                    year,
                    json.dumps(fields, ensure_ascii=False),
                ),
            )
    seen = set()
    for page in pages:
        url = (
            ROOT
            + "viewCostSave.do?"
            + urlencode({"gr": "spub", "searchText": "한국도로공사", "pageIndex": page})
        )
        html = public(url)
        rows = list(listing(html))
        if not rows or all(r[0] in seen for r in rows):
            raise ValueError(f"목록이 비어있거나 반복됩니다 {page}")
        seen.update(r[0] for r in rows)
        with db:
            db.executemany(
                "INSERT OR IGNORE INTO road(code,url,title,author,kind,collected) VALUES(?,?,?,?,?,?)",
                [(*r, date.today()) for r in rows],
            )
        print(page, len(rows), rows[0][0], flush=True)
        if len(rows) < 10:
            break
    rows = db.execute(
        "SELECT code,url FROM road WHERE fields IS NULL ORDER BY kind='추진계획' DESC, code LIKE 'EDG%' DESC, (title LIKE '%안전%' OR title LIKE '%표지%' OR title LIKE '%점검%') DESC, code DESC LIMIT ?",
        (details,),
    ).fetchall()
    for code, url in rows:
        year, fields = extract(public(url))
        with db:
            db.execute(
                "UPDATE road SET year=?,fields=? WHERE code=?",
                (year, json.dumps(fields, ensure_ascii=False), code),
            )
        print(code, year, fields, flush=True)


def export(db):
    items = [
        {
            "code": code,
            "url": url,
            "title": title,
            "author": author,
            "kind": k,
            "year": y,
            "fields": json.loads(f) if f else None,
        }
        for code, url, title, author, k, y, f in db.execute(
            "SELECT code,url,title,author,kind,year,fields FROM road ORDER BY code"
        )
    ]
    Path("catalog/road.json").write_text(
        json.dumps(items, ensure_ascii=False, indent=1) + "\n", encoding="utf8"
    )
    print(len(items), "자료", sum(bool(i["fields"]) for i in items), "본문 항목 확인")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--db", default="data/notices.db")
    parser.add_argument("--start", type=int, default=1)
    parser.add_argument("--pages", type=int, default=1)
    parser.add_argument("--details", type=int, default=1)
    parser.add_argument("--export-only", action="store_true")
    args = parser.parse_args()
    db = database(args.db)
    db.execute(SCHEMA)
    try:
        if not args.export_only:
            collect(db, range(args.start, args.start + args.pages), args.details)
    finally:
        export(db)
