"""Index statutory forms separately by effective date, not original publication."""

import re
from argparse import ArgumentParser
from datetime import date
from urllib.parse import urlencode

from bs4 import BeautifulSoup
from harvest import SCHEMA, SINCE, TODAY, Reader, database, store

BASE = "https://www.law.go.kr/LSW/"
INDEX = BASE + "lsBylSc.do?menuId=9&subMenuId=55&tabMenuId=261&bylCls=110202&outmax=150"
BOARD = "국가법령정보센터·법정서식"


def parse(html, org):
    for tr in BeautifulSoup(html, "html.parser").select("tr.dt"):
        cell = tr.select_one("td.tit")
        title = tr.select_one("td.subTit a")
        button = tr.select_one("button.btnHwp")
        if not all([cell, title, button]):
            continue
        m = re.search(r"시행\s*(\d{4})\.\s*(\d+)\.\s*(\d+)", cell.get_text())
        seq = re.search(r"flSeq=(\d+)", button["onclick"])
        code = re.search(r"showDetailLsByl\('(\d+)'", title["onclick"])
        if not m or not seq or not code:
            continue
        stamp = date(*map(int, m.groups()))
        name = " ".join(title.text.split())
        if not name.startswith("[서식") or not SINCE <= stamp <= TODAY:
            continue
        yield (
            BASE + "lsBylInfoP.do?bylSeq=" + code[1],
            org,
            BOARD,
            stamp,
            name,
            "법정서식",
            BASE + "flDownload.do?flSeq=" + seq[1],
            cell.get_text("|").split("|")[0].strip(),
        )


def run(args):
    db = database("data/notices.db")
    db.executescript(
        SCHEMA
        + "CREATE TABLE IF NOT EXISTS form(id TEXT PRIMARY KEY, download TEXT, statute TEXT);"
    )
    client = Reader()
    first = BeautifulSoup(client.fetch(INDEX), "html.parser")
    orgs = [
        (x.text, x["value"])
        for x in first.select("#cptOfi option[value]")
        if x["value"] and x.text not in ["기타"]
    ]
    if not orgs:
        raise ValueError("No agency list")
    completed = set()
    for page in range(1, args.pages + 1):
        for org, key in orgs:
            if args.agency and org != args.agency:
                continue
            if key in completed:
                continue
            board = "law-" + key
            prior = db.execute(
                "select rows from crawl where board_id=? and page=? and fetched=?",
                (board, page, TODAY),
            ).fetchone()
            if prior:
                if prior[0] < 150:
                    completed.add(key)
                continue
            url = INDEX + "&" + urlencode({"pg": page, "cptOfi": key})
            try:
                html = client.fetch(url)
            except ValueError as err:
                print(org, err, flush=True)
                if "429" in str(err):
                    return
                continue
            soup = BeautifulSoup(html, "html.parser")
            if not soup.select_one(f'#frm_cptOfi[value="{key}"]'):
                raise ValueError("filter missing")
            count = len(soup.select("tr.dt"))
            if count < 150:
                completed.add(key)
            rows = list(parse(html, org))
            with db:
                for r in rows:
                    db.execute(
                        "INSERT OR IGNORE INTO notice VALUES(?,?,?,?,?,?)", r[:6]
                    )
                    db.execute(
                        "INSERT OR IGNORE INTO form VALUES(?,?,?)", (r[0], r[6], r[7])
                    )
                    db.execute(
                        "INSERT OR IGNORE INTO attachment(url,notice) VALUES(?,?)",
                        (r[6], r[0]),
                    )
                db.execute(
                    "INSERT OR REPLACE INTO crawl VALUES(?,?,?,?,?,?)",
                    (board, page, TODAY, count, None, None),
                )
            print(org, page, count, len(rows), flush=True)
            if page == 1 and args.first:
                wanted = [
                    r
                    for r in rows
                    if re.search("신청서|신고서|보고서|의뢰서|요청서", r[4])
                    and not re.search("화학물질|병원체|생물작용제", r[4])
                ]
                for r in sorted(wanted, key=lambda r: len(r[4]))[: args.first]:
                    store(db, client, r[0], r[6], r[4])
    q = """select url,download,title,agency from (select n.*,f.download,row_number() over(partition by n.agency order by length(n.title),n.url) r from notice n join form f on n.url=f.id where n.published between ? and ? and (title like '%신청서%' or title like '%신고서%' or title like '%보고서%' or title like '%요청서%' or title like '%의뢰서%')) where not exists(select 1 from archive a where a.url=download) order by r,agency"""
    if args.all_types:
        q = """select url,download,title,agency from (select n.*,f.download,row_number() over(partition by n.agency order by n.url) r from notice n join form f on n.url=f.id where n.published between ? and ?) where not exists(select 1 from archive a where a.url=download) order by r,agency"""
    n = 0
    for notice, link, title, org in db.execute(q, (SINCE, TODAY)).fetchall():
        if n >= args.limit:
            break
        if args.agency and org != args.agency:
            continue
        if re.search("화학물질|병원체|생물작용제", title):
            continue
        store(db, client, notice, link, title)
        n += 1


if __name__ == "__main__":
    p = ArgumentParser()
    p.add_argument("--pages", type=int, default=1)
    p.add_argument("--limit", type=int, default=100)
    p.add_argument("--first", type=int, default=0)
    p.add_argument("--agency")
    p.add_argument("--all-types", action="store_true")
    run(p.parse_args())
