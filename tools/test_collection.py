import unittest
from datetime import date
from types import SimpleNamespace

import bizinfo
import collect
import report


class CollectionTest(unittest.TestCase):
    def test_mss(self):
        html = """<tbody><tr onclick="doBbsFView('310','10','1','10')" title="참여기업 모집">
        <td class="subject"><a title="제목">...</a></td>
        <td><span class="single-file" data-href="/a.hwpx"></span></td>
        <td class="mobile"><span class="single-file" data-href="/b.hwp"></span></td>
        <td>2025.03.01</td></tr></tbody>"""
        result = list(collect.parse(html, "310"))
        self.assertEqual(result[0][3], ["https://www.mss.go.kr/a.hwpx"])
        self.assertEqual(result[0][1], date(2025, 3, 1))
        self.assertEqual(collect.classify(result[0][2], "사업공고"), "공모·모집")

    def test_mcst_date_filter_and_idempotence(self):
        class Client:
            def fetch(self, url):
                return """<tbody><tr><td class="tit_wrap"><a title="채용" onclick="fnView(7)"></a>
                    </td><td aria-label="게시일">2023.10.10.</td></tr></tbody>""".encode()

        args = SimpleNamespace(
            since=date(2024, 1, 1),
            until=date(2026, 12, 23),
            pages=1,
            start=1,
            resume=False,
        )
        db = collect.database(":memory:")
        collect.index(db, Client(), "job", args)
        self.assertEqual(db.execute("SELECT count(*) FROM notice").fetchone()[0], 0)
        args.since = date(2023, 1, 1)
        for _ in range(2):
            collect.index(db, Client(), "job", args)
        self.assertEqual(report.aggregate(db)[0]["total"], 1)

    def test_bizinfo(self):
        html = """<tbody><tr><td>1</td><td>경영</td><td><a href="?pblancId=PBLN_123">지원사업</a></td>
        <td>기간</td><td>기관명</td><td>기관</td><td>2025-04-06</td><td>1</td></tr></tbody>"""
        result = next(iter(bizinfo.parse(html)))
        self.assertEqual(result[1], "기관명")
        self.assertEqual(result[5], "지원사업")

    def test_draft_thresholds(self):
        row = {
            "agency": "기관",
            "kinds": [
                {
                    "kind": "채용",
                    "files": 5,
                    "median_pt": 20,
                    "labels": {"제출서류": 4, "접수기간": 3, "주요내용": 1},
                }
            ],
        }
        draft = next(iter(report.candidates([row])))
        self.assertEqual(draft["sections"], ["제출서류", "접수기간"])
        self.assertEqual(draft["body"], 15)
        row["kinds"][0]["files"] = 4
        self.assertEqual(list(report.candidates([row])), [])

    def test_date_boundaries(self):
        self.assertEqual(collect.five_years_back(date(2024, 2, 29)), date(2019, 2, 28))
