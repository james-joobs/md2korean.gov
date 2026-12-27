"""Take a consistent SQLite snapshot while the online workers continue."""

import csv
import hashlib
import json
import sqlite3
import subprocess
import sys
from collections import Counter
from datetime import datetime
from pathlib import Path

from harvest import SINCE, TODAY
from report import index_templates
from source_pack import CATEGORIES


def write_csv(name, columns, rows):
    with Path(name).open("w", encoding="utf-8-sig", newline="") as file:
        writer = csv.writer(file)
        writer.writerow(columns)
        for row in rows:
            writer.writerow(
                [
                    "'" + v
                    if isinstance(v, str)
                    and v.lstrip().startswith(("=", "-", "+", "@"))
                    else v
                    for v in row
                ]
            )


def snapshot():
    root = Path("catalog")
    stamp = datetime.now().astimezone().isoformat(timespec="seconds")
    path = "data/snapshot-0.3.db"
    live = sqlite3.connect("data/notices.db", timeout=30)
    db = sqlite3.connect(path)
    live.backup(db)
    subprocess.run(
        [
            sys.executable,
            "tools/report.py",
            "--db",
            path,
            "--drafts",
            "catalog/candidates.json",
        ],
        check=True,
    )
    index_templates(live, json.loads((root / "candidates.json").read_text()))
    assert db.execute("pragma integrity_check").fetchone()[0] == "ok"
    rules = json.loads((root / "originals.json").read_text())
    total = len(rules) + len(json.loads((root / "rules.json").read_text()))
    byagency = Counter(x["agency"] for x in rules)
    categories = Counter(x["origin"]["category"] for x in rules)
    pages = sum(x["origin"]["pages"] for x in rules)
    fields = sum(len(x["sections"]) for x in rules)
    ids = {x["origin"]["sha256"]: x["id"] for x in rules}
    rows = db.execute("""select a.sha256,a.format,a.bytes,n.agency,n.board,n.published,n.kind,n.title,n.url,a.url,t.stats
        from archive a join notice n on n.url=a.notice join attachment t on t.url=a.url where a.sha256 is not null order by n.agency,n.published,a.sha256""").fetchall()
    unique = {}
    manifest = []
    formats = Counter()
    years = range(SINCE.year, TODAY.year + 1)
    for digest, fmt, size, org, board, stamp0, kind, title, url, link, stats in rows:
        f = Path("data/originals") / (digest + "." + fmt)
        s = json.loads(stats)
        if digest not in unique:
            assert (
                f.stat().st_size == size
                and hashlib.sha256(f.read_bytes()).hexdigest() == digest
            )
            unique[digest] = size
            formats[fmt] += 1
        manifest.append(
            [
                org,
                board,
                stamp0,
                kind,
                title,
                fmt,
                s["pages"],
                s["tables"],
                s.get("body_pt"),
                s.get("font"),
                size,
                digest,
                str(f),
                ids.get(digest, ""),
                link if kind == "법정서식" else url,
            ]
        )
    assert set(ids) <= set(unique)
    write_csv(
        "data/manifest-0.3.csv",
        [
            "기관명",
            "출처",
            "게시일 또는 시행일",
            "분류",
            "문서명",
            "형식",
            "쪽",
            "표",
            "대표 크기(pt)",
            "대표 서체",
            "바이트",
            "SHA-256",
            "로컬 경로",
            "서식 ID",
            "원문 또는 다운로드",
        ],
        manifest,
    )
    agency_rows = []
    year_rows = []
    for org, count, law in db.execute(
        "select agency,count(*),sum(kind='법정서식') from notice group by agency order by agency"
    ):
        sub = [row for row in rows if row[3] == org]

        def distinct(sub):
            return len({r[0] for r in sub})

        agency_rows.append(
            [
                org,
                count - law,
                law,
                distinct(sub),
                *[distinct([r for r in sub if r[1] == k]) for k in ("hwp", "hwpx")],
                byagency[org],
                *[distinct([r for r in sub if r[5].startswith(str(y))]) for y in years],
            ]
        )
    write_csv(
        "catalog/coverage.csv",
        [
            "기관명",
            "게시물",
            "법정서식",
            "고유 원본",
            "HWP",
            "HWPX",
            "내장 원본 서식",
            *[str(y) + " 원본" for y in years],
        ],
        agency_rows,
    )
    for y in years:
        sub = [r for r in rows if r[5].startswith(str(y))]
        year_rows.append(
            "| "
            + str(y)
            + " | "
            + " | ".join(
                str(len({r[0] for r in sub if cond(r)}))
                for cond in (
                    lambda r: r[6] != "법정서식",
                    lambda r: r[6] == "법정서식",
                    lambda r: r[1] == "hwp",
                    lambda r: r[1] == "hwpx",
                )
            )
            + " |"
        )
    n = sum(a[1] for a in agency_rows)
    law = sum(a[2] for a in agency_rows)
    failures = db.execute(
        "select count(*) from archive where error is not null"
    ).fetchone()[0]
    orgs = len({r[3] for r in rows})
    stats = f"""# 공문서 원본 조사와 서식 검증

집계 시각 {stamp} · 조사 기간 {SINCE} ~ {TODAY} 양 끝 포함

공개 자료의 **부분 조사**입니다. 기관명 {len(agency_rows)}개에서 일반 게시물 {n:,}건과 법정서식 {law:,}건을 색인했습니다. 게시물에는 직접 공고, 지원사업 안내, 보도자료가 함께 들어 있습니다. 기관명은 출처에 적힌 그대로 집계하므로 과거·현재 명칭, 위원회와 산하기관이 섞여 있습니다. 게시물과 법정서식의 합계는 공고문 수를 뜻하지 않습니다.

## 원본 파일

기관명 {orgs}개에서 첨부 {len(rows):,}건을 받아 SHA-256 기준으로 중복을 제거한 결과 **{len(unique):,}개**입니다. HWP {formats["hwp"]:,}개와 HWPX {formats["hwpx"]:,}개, 합계 {sum(unique.values()) / 1e6:.1f} MB입니다. 보관 파일의 크기와 해시를 다시 대조했습니다. 처리 실패·검토 보류 {failures}건과 미방문 게시물, 비공개 자료, PDF·ZIP·HML은 이 수치에서 제외했습니다.

| 연도 | 게시물 첨부 | 법정서식 | HWP | HWPX |
|---|---:|---:|---:|---:|
{chr(10).join(year_rows)}

연도와 기관 안에서 각각 중복을 제거했습니다. 여러 해나 기관에 같은 첨부가 있으면 행 합계가 전체 고유 파일 수보다 클 수 있습니다. 첫해와 마지막 해는 일부 기간입니다. 법정서식 날짜는 모법령 시행일입니다. 서식의 최초 작성일이나 개별 개정일과 다를 수 있습니다.

## 앱에 포함된 서식

기존 일반 서식과 합쳐 **{total}종**입니다. 원본 기반 {len(rules)}종은 기관명 {len(byagency)}개, {pages:,}쪽, 지정 입력란 {fields:,}개입니다.

| 분류 | 종수 |
|---|---:|
{chr(10).join(f"| {v} | {categories[k]} |" for k, v in CATEGORIES.items())}
| 기존 일반 문서 | {total - len(rules)} |

1. rhwp 0.8.6으로 사전 검사한 후 쪽 수, 표와 셀, 첫 쪽 글꼴과 크기, 정해진 항목명을 추출했습니다. 원본은 수집용 PC에 보관합니다.
2. HWP는 검증 옵션으로 HWPX로 변환하고, HWPX는 본래 패키지를 읽습니다. 입력란을 처리하기 전 원본과 변환본의 **모든 쪽 SVG 바이트**가 일치해야 합니다. HWPX를 그대로 읽는 경우 이 비교는 별도 편집기와의 호환성 검증이 아닙니다.
3. 공고문과 보도자료는 지정한 제목·표 머리글을 남기고 문단과 셀의 가변 문구를 바꿨습니다. 당시 로고나 표어가 남을 수 있습니다. 법정서식은 표의 셀 크기와 이름으로 편집 대상을 추정합니다. 자동 대응은 일부 항목에 한정되며 빈칸 위치와 의미에 대한 사람의 검수가 남아 있습니다.
4. 원고 왕복 테스트는 내장 서식마다 모든 입력란에 구별되는 짧은 한글 값을 넣고 쪽 수·표 수, 새로 발생하는 표 넘침, 렌더링 텍스트, 복원한 입력값을 대조합니다. 일반적인 장문과 모든 화면 해상도에 대한 보증은 없습니다. 개인 PC의 글꼴과 한컴오피스의 조판 결과는 다를 수 있습니다.

## 출처와 남은 범위

- [국가법령정보센터 법령 별표·서식](https://www.law.go.kr/LSW/lsBylSc.do?menuId=9&subMenuId=55&tabMenuId=261&bylCls=110202&outmax=150)에서 소관 기관별 목록을 읽고 신청·신고·보고·의뢰·요청 서식을 우선 확보했습니다. 현행 목록만으로 폐지·변경된 과거 모든 판본을 확인할 수 없습니다.
- [정책브리핑](https://www.korea.kr/briefing/pressReleaseList.do), [기업마당](https://www.bizinfo.go.kr/), [문화체육관광부](https://www.mcst.go.kr/site/s_notice/notice/noticeList.jsp), [중소벤처기업부](https://www.mss.go.kr/site/smba/ex/bbs/List.do?cbIdx=310), [행정안전부](https://www.mois.go.kr/frt/bbs/type013/commonSelectBoardList.do?bbsId=BBSMSTR_000000000006), [고용노동부](https://www.moel.go.kr/news/notice/noticeList.do), [금융위원회](https://www.fsc.go.kr/po040200), [해양수산부](https://www.mof.go.kr/doc/ko/selectDocList.do?menuSeq=375&bbsSeq=9)에서 공개 목록과 일부 첨부를 확인했습니다. 기관별 직영 게시판과 연도별 페이지에 공백이 남습니다. 전체 대상 건수와 수집률은 확정할 수 없습니다.
- [기관·연도별 현황](coverage.csv), [서식 목록](templates.csv), [파일별 출처와 분석 결과](../data/manifest-0.3.csv), [고정 시점 DB](../data/snapshot-0.3.db), [원본 보관소](../data/originals). 원본에는 공고 당시 이름과 연락처가 있을 수 있습니다. 자료 재배포 시 기관별 이용 조건을 확인하세요.
"""
    (root / "CENSUS.md").write_text(stats)
    print(
        stamp,
        n,
        law,
        len(unique),
        formats,
        orgs,
        len(byagency),
        categories,
        total,
        fields,
        pages,
    )
    db.close()
    live.close()


if __name__ == "__main__":
    snapshot()
