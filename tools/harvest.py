"""Resumable public attachment archive. One sequential reader per origin."""

import json
import os
import re
import subprocess
import time
from argparse import ArgumentParser
from datetime import date
from hashlib import sha256
from pathlib import Path
from urllib.parse import unquote_plus, urljoin, urlsplit
from urllib.robotparser import RobotFileParser

from analyze import analyze, attachments
from bs4 import BeautifulSoup
from collect import UA, database, five_years_back

ROOT = Path("data/originals")
KOREA = "https://www.korea.kr/briefing/pressReleaseList.do"
TODAY = date.today()
SINCE = five_years_back(TODAY)
SCHEMA = """
CREATE TABLE IF NOT EXISTS archive(
 url TEXT PRIMARY KEY, notice TEXT, name TEXT, sha256 TEXT, format TEXT, bytes INTEGER, collected TEXT, error TEXT);
CREATE INDEX IF NOT EXISTS archive_digest ON archive(sha256);
CREATE TABLE IF NOT EXISTS detail_check(url TEXT PRIMARY KEY, checked TEXT, count INTEGER);
"""


class Reader:
    def __init__(self):
        self.rules = {}
        self.last = {}

    def raw(self, url, limit):
        host = urlsplit(url).netloc
        time.sleep(max(0, self.last.get(host, 0) + 2.1 - time.monotonic()))
        self.last[host] = time.monotonic()
        p = subprocess.run(
            [
                "curl",
                "-fsS",
                "--proto",
                "=https",
                "--connect-timeout",
                "7",
                "--max-time",
                "22",
                "--max-filesize",
                str(limit),
                "-A",
                UA,
                url,
            ],
            capture_output=True,
            check=False,
        )
        if p.returncode:
            raise ValueError(
                "HTTP " + p.stderr.decode(errors="replace").split("https://")[0][:95]
            )
        if not p.stdout:
            raise ValueError("empty response")
        return p.stdout

    def fetch(self, url, limit=6000000):
        u = urlsplit(url)
        if u.scheme != "https" or not re.fullmatch(
            r"([a-z0-9-]+\.)+(go\.kr|korea\.kr)", u.netloc
        ):
            raise ValueError("foreign source")
        if u.netloc not in self.rules:
            rp = RobotFileParser()
            rp.parse(
                self.raw(urljoin(url, "/robots.txt"), 500000)
                .decode("utf-8-sig", errors="replace")
                .splitlines()
            )
            self.rules[u.netloc] = rp
        if not self.rules[u.netloc].can_fetch(UA, url):
            raise ValueError("robots denied")
        return self.raw(url, limit)


def register(db, row):
    with db:
        db.execute("INSERT OR IGNORE INTO notice VALUES(?,?,?,?,?,?)", row)


def store(db, client, notice, url, name, stable=None):
    ROOT.mkdir(parents=True, exist_ok=True)
    key = stable or url
    if db.execute(
        "select 1 from archive where url=? and sha256 is not null", (key,)
    ).fetchone():
        return
    with db:
        db.execute(
            "insert or ignore into attachment(url,notice) values(?,?)", (key, notice)
        )
    try:
        data = client.fetch(url, 32_000_000)
        fmt = (
            "hwpx"
            if data.startswith(b"PK\x03\x04")
            else "hwp"
            if data.startswith(b"\xd0\xcf\x11\xe0")
            else None
        )
        if not fmt:
            raise ValueError("Unexpected response")
        digest = sha256(data).hexdigest()
        filename = ROOT / (digest + "." + fmt)
        hit = db.execute(
            "select stats from attachment where sha256=? and stats is not null limit 1",
            (digest,),
        ).fetchone()
        stats = hit[0] if hit else json.dumps(analyze(data), ensure_ascii=False)
        if not filename.exists():
            scratch = filename.with_suffix(f".{os.getpid()}.tmp")
            scratch.write_bytes(data)
            scratch.replace(filename)
        with db:
            db.execute(
                "insert or replace into archive values(?,?,?,?,?,?,?,NULL)",
                (key, notice, name, digest, fmt, len(data), TODAY),
            )
            db.execute(
                "update attachment set sha256=?,stats=?,error=NULL where url=?",
                (digest, stats, key),
            )
        print("ok", fmt, digest[:10], name[:55], flush=True)
    except (
        ValueError,
        KeyError,
        IndexError,
        subprocess.SubprocessError,
        OSError,
    ) as exc:
        error = str(exc)[:130]
        with db:
            db.execute(
                "insert or replace into archive(url,notice,name,collected,error) values(?,?,?,?,?)",
                (key, notice, name, TODAY, error),
            )
        print("skip", error, flush=True)
        if "429" in error or "robots denied" in error:
            raise


def discover(db, client, source, notice):
    if source == "mcst":
        return [
            (x, unquote_plus(x.split("pFileName=")[-1].split("&")[0]), x)
            for x in attachments(client, notice)
        ]
    doc = BeautifulSoup(client.fetch(notice), "html.parser")
    result = []
    if source == "biz":
        for li in doc.select(".attached_file_list li"):
            a = li.select_one("a.icon_download[href]")
            name = li.select_one(".file_name")
            if (
                a
                and name
                and re.search(r"\.hwpx?$", name.get_text(strip=True), re.IGNORECASE)
            ):
                url = urljoin(notice, a["href"])
                result.append(
                    (url, name.get_text(strip=True), url.split("&downloadToken=")[0])
                )
    elif source == "korea":
        for a in doc.select('.filedown a[href*="download.do"]'):
            name = a.get_text(strip=True)
            if re.search(r"\.hwpx?$", name, re.IGNORECASE):
                url = urljoin(notice, a["href"])
                result.append((url, name, url))
    return result


def detail(db, client, source, notice):
    files = discover(db, client, source, notice)
    for url, name, key in files:
        store(db, client, notice, url, name, key)
    with db:
        db.execute(
            "insert or replace into detail_check values(?,?,?)",
            (notice, TODAY, len(files)),
        )


def run(source, limit):
    db = database("data/notices.db")
    db.executescript(SCHEMA)
    ROOT.mkdir(exist_ok=True, parents=True)
    client = Reader()
    if source in ("mss", "mcst"):
        q = """select url,notice,title from (select a.url,a.notice,n.title,row_number() over(partition by n.kind,substr(n.published,1,4) order by a.stats is null,n.published desc) r from attachment a join notice n on n.url=a.notice left join archive f on f.url=a.url where f.url is null and a.url like ? and n.published between ? and ?) order by r limit ?"""
        rows = db.execute(
            q, (f"https://www.{source}.go.kr/%", SINCE, TODAY, limit)
        ).fetchall()
        for url, notice, title in rows:
            name = (
                unquote_plus(url.split("pFileName=")[1].split("&")[0])
                if "pFileName=" in url
                else title
            )
            store(db, client, notice, url, name)
        if source == "mss":
            return
        limit -= len(rows)
    if source == "korea":
        from press import press

        press(db, client, limit)
        return
    domain = "www.bizinfo.go.kr" if source == "biz" else "www.mcst.go.kr"
    q = """select url,agency from (select n.*,row_number() over(partition by agency,case when agency='문화체육관광부' then kind else '' end order by published desc) r from notice n left join detail_check d using(url) where d.url is null and n.url like ? and n.published between ? and ?) order by r,agency limit ?"""
    errors = 0
    for notice, agency in db.execute(
        q, ("https://" + domain + "/%", SINCE, TODAY, limit)
    ).fetchall():
        print(agency, notice, flush=True)
        try:
            detail(db, client, source, notice)
            errors = 0
        except ValueError as exc:
            errors += 1
            print("detail", exc, flush=True)
            if errors >= 4 or "429" in str(exc):
                break


if __name__ == "__main__":
    p = ArgumentParser()
    p.add_argument("source", choices=["mss", "mcst", "biz", "korea"])
    p.add_argument("--limit", type=int, default=100)
    args = p.parse_args()
    run(args.source, args.limit)
