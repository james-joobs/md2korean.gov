"""Read role headings beside verified slots in the bundled HWPX grids."""
from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET
from zipfile import ZipFile

ROLES = """신청인 신청자 신청기관 신청업체 신고인 신고자 청구인 피청구인 민원인 신청인본인
본인 대리인 법정대리인 위임인 수임인 위임자 수임자 대상자 피해자 가해자 피의자 피고인
피고 원고 청원인 제출인 대표자 사업자 사업장 사업주 법인 기관정보 업무담당자 담당자 책임자
보호자 보호대상자 가족관계 배우자 부 모 양도인 양수인 양도자 양수자 채권자 채무자
신고의무자 추천인 추천대상자 피추천인 추천기관 소유자 변경전 변경후 종전 변경사항""".split()


def grid(tc):
    addr = tc.find("{*}cellAddr").attrib
    return int(addr["rowAddr"]), int(addr["colAddr"]), int(tc.find("{*}cellSpan").get("rowSpan"))


def read_roles(root, slots):
    indexes = {cell: i for i, cell in enumerate(root.findall(".//{*}tc"))}
    by_cell = {}
    for table in root.findall(".//{*}tbl"):
        headers = []
        for cell in table.findall("{*}tr/{*}tc"):
            row, col, height = grid(cell)
            text = "".join("".join(cell.itertext()).split())
            name = re.split(r"[（(]", text)[0]
            if name in ROLES:
                headers.append((col, row, height, name))
            options = [h for h in headers if h[0] < col and h[1] <= row < h[1]+h[2]]
            if options:
                by_cell[indexes[cell]] = max(options)[3]
    return [by_cell.get(s.get("cell"), "") for s in slots]


if __name__ == "__main__":
    root = Path("catalog")
    data = {}
    with ZipFile(root/"originals.zip") as files:
        for key, form in json.loads((root/"slots.json").read_text()).items():
            with ZipFile(BytesIO(files.read(key+".hwpx"))) as doc:
                roles = read_roles(ET.fromstring(doc.read("Contents/section0.xml")), form["slots"])
            if any(roles):
                data[key] = roles
    (root/"form-roles.json").write_text(json.dumps(data, ensure_ascii=False, indent=1)+"\n")
    print(len(data), Counter(r for group in data.values() for r in group if r))
