"""Index the official press archive across years and issuers; resume by date slice."""

from datetime import date, timedelta
from urllib.parse import urlencode, urljoin

from bs4 import BeautifulSoup
from harvest import KOREA, SINCE, TODAY, detail, register


def parse(html):
    for a in BeautifulSoup(html, "html.parser").select(
        'a[href^="/briefing/pressReleaseView.do?newsId="]'
    ):
        source = a.select(".source span")
        if len(source) < 2 or not a.strong:
            continue
        stamp = date.fromisoformat(source[0].get_text(strip=True).replace(".", "-"))
        agency = source[1].get_text(strip=True)
        title = " ".join(a.strong.text.split())
        kind = next(
            (
                kind
                for word, kind in [
                    ("설명", "보도설명"),
                    ("해명", "보도설명"),
                    ("참고", "보도참고"),
                    ("공고", "공고 안내"),
                    ("브리핑", "브리핑"),
                    ("계획", "계획 발표"),
                    ("회의", "회의 결과"),
                    ("간담회", "간담회"),
                    ("조사", "조사 결과"),
                ]
                if word in title
            ),
            "보도자료",
        )
        if SINCE <= stamp <= TODAY:
            yield (
                urljoin(KOREA, a["href"].split("&")[0]),
                agency,
                "정책브리핑",
                stamp,
                title,
                kind,
            )


def press(db, client, limit):
    cutoff = TODAY
    ranges = []
    while cutoff >= SINCE:
        start = max(
            SINCE,
            cutoff.replace(
                year=cutoff.year - 1,
                day=28 if (cutoff.month, cutoff.day) == (2, 29) else cutoff.day,
            )
            + timedelta(days=1),
        )
        ranges.append((start, cutoff))
        cutoff = start - timedelta(days=1)
    ended = set()
    for page in range(1, limit + 1):
        for start, end in ranges:
            board = f"press-{start}-{end}"
            if board in ended:
                continue
            prior = db.execute(
                "select rows from crawl where board_id=? and page=?", (board, page)
            ).fetchone()
            if prior:
                if prior[0] < 20:
                    ended.add(board)
                continue
            url = (
                KOREA
                + "?"
                + urlencode({"startDate": start, "endDate": end, "pageIndex": page})
            )
            rows = list(parse(client.fetch(url)))
            if len(rows) < 20:
                ended.add(board)
            if not rows:
                continue
            if not all(start <= r[3] <= end for r in rows):
                raise ValueError("unexpected date range")
            for r in rows:
                register(db, r)
            with db:
                db.execute(
                    "insert or replace into crawl values(?,?,?,?,?,?)",
                    (board, page, TODAY, len(rows), rows[-1][3], rows[0][3]),
                )
            print(board, page, len(rows), flush=True)
        q = """select n.url,agency,published from notice n where board='정책브리핑' and not exists(select 1 from detail_check d where n.url=d.url)
        order by (select count(*) from notice p join archive a on p.url=a.notice where a.sha256 is not null and p.agency=n.agency and p.board='정책브리핑'),
        case when agency like '%부' then 0 when agency like '%처' then 1 else 2 end,
        (select count(*) from notice p join detail_check d using(url) where p.agency=n.agency and p.board='정책브리핑'),
        (select count(*) from notice p join archive a on p.url=a.notice where a.sha256 is not null and substr(p.published,1,4)=substr(n.published,1,4) and p.board='정책브리핑'),
        n.published desc"""
        for _ in range(12):
            row = db.execute(q).fetchone()
            if not row:
                return
            print(*row, flush=True)
            detail(db, client, "korea", row[0])
