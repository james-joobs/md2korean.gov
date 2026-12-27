"""Analyze public HWP attachments locally. Store geometry and known headings only."""

import argparse
import json
import re
import subprocess
import xml.etree.ElementTree as ET
from collections import Counter
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

import requests
from bs4 import BeautifulSoup
from collect import MCST, Client, database, urljoin

LABELS = [
    "사업개요",
    "사업목적",
    "지원대상",
    "신청자격",
    "지원내용",
    "사업내용",
    "신청방법",
    "신청기간",
    "신청절차",
    "접수기간",
    "접수방법",
    "제출서류",
    "유의사항",
    "문의처",
    "문의사항",
    "채용분야",
    "채용인원",
    "응시자격",
    "근무조건",
    "시험일정",
    "전형일정",
    "시험방법",
    "원서접수",
    "면접시험",
    "합격자",
    "개정이유",
    "주요내용",
    "의견제출",
    "추천대상",
    "추천방법",
]


def attachments(client, notice):
    soup = BeautifulSoup(client.fetch(notice).decode(), "html.parser")
    for a in soup.select('a[onclick^="file_download"]'):
        parts = re.findall("'([^']*)'", a["onclick"])
        if len(parts) >= 3 and parts[1].lower().endswith((".hwp", ".hwpx")):
            yield urljoin(
                MCST,
                "/servlets/eduport/front/upload/UplDownloadFile?"
                f"pFileName={parts[0]}&pRealName={parts[1]}&pPath={parts[2]}&pFlag=",
            )


def analyze(data):
    if data.startswith(b"PK"):
        suffix = "hwpx"
    elif data.startswith(b"\xd0\xcf\x11\xe0"):
        suffix = "hwp"
    else:
        raise ValueError("Expected HWP/HWPX")
    with TemporaryDirectory() as tmp:
        path = Path(tmp, "source." + suffix)
        path.write_bytes(data)

        def rhwp(command, *args):
            out = subprocess.run(
                ["rhwp", command, str(path), *args, "--json"],
                stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
                timeout=30,
                check=True,
            )
            return json.loads(out.stdout)

        if not rhwp("threat-scan")["clean"]:
            raise ValueError("Manual review required")
        pages = rhwp("export-text")["pages"]
        text = re.sub(r"\s+", "", "".join(p["text"] for p in pages))
        tables = rhwp("export-tables")["tables"]
        svg = rhwp("export-svg", "-p", "0", "-o", tmp)["pages"][0]["path"]
        sizes, fonts = Counter(), Counter()
        for el in ET.parse(svg).iter("{http://www.w3.org/2000/svg}text"):
            weight = len((el.text or "").strip())
            if weight and el.get("font-size"):
                sizes[round(float(el.get("font-size")) * 0.75)] += weight
                fonts[el.get("font-family", "").split(",")[0].strip("'")] += weight
        return {
            "format": suffix,
            "pages": len(pages),
            "tables": len(tables),
            "grids": [[t["rows"], t["cols"]] for t in tables[:5]],
            "font": next(iter(dict(fonts.most_common(1))), None),
            "body_pt": next(iter(dict(sizes.most_common(1))), None),
            "max_pt": max(sizes, default=None),
            "labels": sorted((l for l in LABELS if l in text), key=text.index),
        }


def run(db, client, args):
    sql = """SELECT url, agency, kind FROM (
        SELECT *, row_number() OVER(PARTITION BY agency, kind ORDER BY published DESC, url) AS n
        FROM notice WHERE board NOT LIKE '기업마당%' AND kind IN ({})
        ) WHERE n <= ? ORDER BY n, agency, kind""".format(
        ",".join("?" for _ in args.kinds)
    )
    unavailable = set()
    for notice, agency, kind in db.execute(sql, (*args.kinds, args.limit)).fetchall():
        if agency in unavailable or (args.agency and agency != args.agency):
            continue
        files = list(db.execute("SELECT url FROM attachment WHERE notice=?", (notice,)))
        if not files and notice.startswith(MCST):
            try:
                files = [(url,) for url in attachments(client, notice)]
            except requests.RequestException as exc:
                print("목록 요청 실패", notice, exc)
                unavailable.add(agency)
                continue
            with db:
                db.executemany(
                    "INSERT OR IGNORE INTO attachment(url,notice) VALUES(?,?)",
                    [(url, notice) for (url,) in files],
                )
        for (url,) in files:
            if db.execute(
                "SELECT stats FROM attachment WHERE url=?", (url,)
            ).fetchone()[0]:
                continue
            try:
                data = client.fetch(url, 12_000_000)
                digest = sha256(data).hexdigest()
                hit = db.execute(
                    "SELECT stats FROM attachment WHERE sha256=? AND stats IS NOT NULL",
                    (digest,),
                ).fetchone()
                stats = hit[0] if hit else json.dumps(analyze(data), ensure_ascii=False)
                with db:
                    db.execute(
                        "UPDATE attachment SET sha256=?, stats=?, error=NULL WHERE url=?",
                        (digest, stats, url),
                    )
                print(agency, kind, notice, stats, flush=True)
            except requests.RequestException as exc:
                print("다운로드 실패", notice, exc)
                unavailable.add(agency)
                break
            except (
                ValueError,
                subprocess.SubprocessError,
                ET.ParseError,
                KeyError,
                IndexError,
            ) as exc:
                with db:
                    db.execute(
                        "UPDATE attachment SET error=? WHERE url=?", (str(exc), url)
                    )
                print("검토 필요", notice, exc, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--db", default="data/notices.db")
    parser.add_argument("--limit", type=int, default=1, help="부처·유형별 게시물 수")
    parser.add_argument(
        "--kinds",
        nargs="+",
        default=["지원사업", "채용", "공모·모집", "포상", "입법·행정예고"],
    )
    parser.add_argument("--agency")
    args = parser.parse_args()
    run(database(args.db), Client(), args)
