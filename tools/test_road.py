import unittest

import road


class RoadTest(unittest.TestCase):
    def test_listing(self):
        sample = """<table><tr onclick="go('viewDtlCostSave.do?pMetaCode=EDGCODA001')"><td>1. 표지 개선 추진계획</td></tr>
        <tr><td><dd>한국도로공사</dd></td></tr></table>"""
        items = list(road.listing(sample))
        self.assertEqual(items[0][0], "EDGCODA001")
        self.assertEqual(
            items[0][2:], ("표지 개선 추진계획", "한국도로공사", "추진계획")
        )
        self.assertFalse(
            list(road.listing(sample.replace("한국도로공사", "다른 기관")))
        )

    def test_detail(self):
        sample = "<table><tr><td>한국도로공사</td><td>발행일 2023년</td><td>추진 경위</td></tr></table>"
        self.assertEqual(road.extract(sample), ("2023", ["추진경위"]))
        with self.assertRaises(ValueError):
            road.extract(sample.replace("한국도로공사", "다른 기관"))
