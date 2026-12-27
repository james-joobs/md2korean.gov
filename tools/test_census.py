import io
import json
import unittest
import zipfile
from pathlib import Path

from boards import files
from bs4 import BeautifulSoup
from forms import parse
from harvest import TODAY, Reader
from press import parse as press


class Census(unittest.TestCase):
    def test_hangul_only(self):
        markup = """<a href="/common/downloadFile.do?seq=1">안내.hwp</a>
            <a href="/cmm/fms/FileDown.do?f=2">본문.HWPX</a>
            <a href="/common/downloadFile.do?seq=3">안내.pdf</a>"""
        self.assertEqual(
            set(
                files(
                    "https://www.moel.go.kr", BeautifulSoup(markup, "html.parser")
                ).values()
            ),
            {"안내", "본문"},
        )
        with self.assertRaises(ValueError):
            Reader().fetch("https://www.moel.go.kr.invalid/download")

    def test_statute(self):
        stamp = TODAY.strftime("%Y. %m. %d.")
        html = f"""<tr class="dt"><td class="tit">시행규칙<span>시행 {stamp}</span></td>
        <td class="subTit"><a onclick="showDetailLsByl('9','3','Y')">[서식 4] 확인서</a></td>
        <td><button class="btnHwp" onclick="file('flSeq=77')"></button></td></tr>"""
        item = next(parse(html, "소관부처"))
        self.assertEqual(item[3], TODAY)
        self.assertTrue(item[6].endswith("flSeq=77"))
        self.assertEqual(item[7], "시행규칙")
        self.assertFalse(list(parse(html.replace(stamp, "2000. 1. 1."), "이전")))

    def test_press(self):
        html = f"""<a href="/briefing/pressReleaseView.do?newsId=1&amp;tracking=abc">
        <strong>회의 결과</strong><div class="source"><span>{TODAY.strftime("%Y.%m.%d")}</span><span>기관</span></div></a>"""
        r = next(press(html))
        self.assertTrue(r[0].endswith("newsId=1"))
        self.assertEqual(r[1], "기관")

    def test_pack(self):
        rules = json.loads(Path("catalog/originals.json").read_text())
        slots = json.loads(Path("catalog/slots.json").read_text())
        self.assertEqual(len(rules), len(slots))
        with zipfile.ZipFile("catalog/originals.zip") as z:
            self.assertEqual(len(z.namelist()), len(rules))
            for rule in rules:
                key = rule["id"]
                o = rule["origin"]
                self.assertEqual(key, "form-" + o["sha256"][:16])
                self.assertEqual(len(set(rule["sections"])), len(rule["sections"]))
                self.assertNotIn("downloadToken", str(o))
                with zipfile.ZipFile(io.BytesIO(z.read(key + ".hwpx"))) as doc:
                    self.assertEqual(
                        doc.getinfo("Contents/header.xml").CRC, slots[key]["header_crc"]
                    )
                    self.assertFalse(
                        any(x.startswith("Scripts/") for x in doc.namelist())
                    )
                    if any("run" in slot for slot in slots[key]["slots"]):
                        if "Preview/PrvText.txt" in doc.namelist():
                            self.assertEqual(
                                doc.read("Preview/PrvText.txt").decode(), rule["name"]
                            )
                        self.assertNotIn(b"creator", doc.read("Contents/content.hpf"))
