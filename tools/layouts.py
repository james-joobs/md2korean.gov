"""Compile eligible public blank documents to offline HWPX. Retain only render-equivalent imports."""

import json
import re
import sqlite3
import subprocess
import tempfile
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path
from zipfile import ZIP_STORED, ZipFile

from notices import NOTICES, PRESS, clean

CACHE = Path("target/census/verified4")
# Reviewed blank attachments to public ministry announcements, excluding filled-in examples.
BLANKS = {
    "89b34cdf": "수출기업 지원 우수사례 참가신청서",
    "70715d3f": "스타트업 지원 사업계획서",
    "14d48518": "관광기금 운영자금 특별융자 신청서",
    "6f506f2a": "산불피해 기업 확인서",
    "169bb208": "혁신제품 지정 이의신청서",
    "cae707a2": "사업주 위탁훈련 대표과정 개요서",
    "2d4dd9c1": "예비창업자 지원사업 신청서",
}


def cli(*args):
    p = subprocess.run(
        ["rhwp", *args, "--json"], capture_output=True, check=True, timeout=35
    )
    return json.loads(p.stdout)


def tag(n):
    return n.tag.split("}")[-1]


def fields(xml):
    result = []
    root = ET.fromstring(xml)
    cells = [n for n in root.iter() if tag(n) == "tc"]
    index = {c: i for i, c in enumerate(cells)}
    for tr in root.iter():
        if tag(tr) != "tr":
            continue
        row = [n for n in tr if tag(n) == "tc"]

        def text(n):
            return "".join("".join(t.itertext()) for t in n.iter() if tag(t) == "t")

        def width(n):
            sz = n.find("{*}cellSz")
            return int(sz.get("width", 0)) if sz is not None else 0

        for j, c in enumerate(row):
            if len(result) >= 40:
                break
            if c.find(".//{*}tbl") is not None or c.find(".//{*}pic") is not None:
                continue
            if not list(c.iterfind(".//{*}t")):
                continue
            current = text(c).strip()
            next_blank = (
                j + 1 < len(row)
                and not text(row[j + 1]).strip()
                and width(row[j + 1]) > 4200
            )
            if current and next_blank:
                continue
            if not current and (j == 0 or width(c) < 4200):
                continue
            label = current or text(row[j - 1]).strip()
            label = re.sub(r"^[.\s①-⑳㉠-㉿]+", "", label)
            label = re.sub(r"\s+", "", label).strip("·:：")
            if not re.fullmatch(r"[가-힣A-Za-z0-9()ㆍ·/및-]{2,22}", label):
                continue
            if re.search(
                r"처리기|접수|수수료|담당공무원|처리절차|발급일|등록일자|통보|확인란|결재|확인자|대장|대조|유의사항|서명|신청서|제출서류|첨부|구비|작성|수령인|등록관청|행정기관|처분|경유|^교부|의뢰서|신고서|증명서|신청인$|대리인$|신고인$|재외공관",
                label,
            ):
                continue
            if current:
                if not re.search(
                    r"성명|이름|명칭|주소|소재지|소속|사업장명|사업명|업체명|기관명|법인명|대표자|직위|직급|직책|생년월일|전화|휴대폰|연락처|이메일|전자우편|등록번호|직업|국적|사유|관계|업종|부서명|학교명|자격번호|종목|자격명|신청내용|신청금액|신청기간|신청목적|사업기간|신청일자|설립일|출발지|도착지|출장지|출장목적|담당자|인원|보고내용|자격증번호|근무처|근무지|종류|면허번호|예금주|회사명",
                    label,
                ):
                    continue
                if width(c) < max(8400, (len(label) + 4) * 820) or len(row) < 2:
                    continue
            if not re.search("[가-힣]", label):
                continue
            if re.search(
                "자르는선|귀하|기관의장|확인인$|[0-9]부$|^명부확인|증발급$|여부결정$|^정관$|^조직도$|^관계기관$|^신청인[(]|^신청인성명$|^신청인명$|검토의견|담당$|^인정|^불인정|^신청$|전산입력|^학년|^협조|^소계|^구매|^임차|^리스|^합계|^총계|^기타$|팀장|과장|청장|공사$|통지|등록[(]|자료.*부$|직업안정기관의장|협의$|가부|^[(]|성명생년월일|[0-9]급|^처리|^관리번호|^검토|^명단|심사관|지청장|^보증신청내용|^신청자의|^수리|^시행|^대표이사인",
                label,
            ):
                continue
            result.append({"label": label, "cell": index[c], "inline": bool(current)})
    counts = Counter()
    for f in result:
        counts[f["label"]] += 1
        if counts[f["label"]] > 1:
            f["label"] += " " + str(counts[f["label"]])
    return result


def compare(src, path, folder):
    Path(folder).mkdir(parents=True, exist_ok=True)

    def render(file, side):
        pages = cli("export-svg", file, "-o", Path(folder) / side)["pages"]
        return [Path(p["path"]).read_bytes() for p in pages]

    left = render(src, "source")
    right = render(path, "converted")
    if not left or left != right:
        raise ValueError("svg")
    return len(left)


def build(src, key):
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "form.hwpx"
        if src.suffix == ".hwpx":
            path.write_bytes(src.read_bytes())
        else:
            cli("export-hwpx", src, path, "--verify", "--verify-pages")
        with ZipFile(path) as z:
            if any(
                n.startswith(("Scripts/", "BinData/"))
                and not n.endswith((".js", ".png", ".jpg", ".bmp", ".gif"))
                for n in z.namelist()
            ):
                raise ValueError("asset")
            if any(n.startswith("Scripts/") for n in z.namelist()):
                raise ValueError("scripts")
            if "Contents/section1.xml" in z.namelist():
                raise ValueError("sections")
            slots = fields(z.read("Contents/section0.xml"))
        if len(slots) < 2:
            raise ValueError("slots")
        pages = compare(src, path, folder)
        # Strip the authorship history of source documents from editable copies.
        clean_path = CACHE / (key + ".hwpx")
        with ZipFile(path) as source, ZipFile(clean_path, "w") as output:
            for part in source.infolist():
                data = source.read(part)
                if part.filename == "Contents/content.hpf":
                    data = re.sub(
                        b"<opf:metadata>.*?</opf:metadata>",
                        b"<opf:metadata><opf:language>ko</opf:language></opf:metadata>",
                        data,
                        flags=re.DOTALL,
                    )
                output.writestr(part, data)
        compare(src, clean_path, Path(folder) / "checked")
        return {
            "slots": slots,
            "pages": pages,
            "tables": cli("export-tables", path)["tableCount"],
        }


def compile_pack():
    db = sqlite3.connect("data/notices.db", timeout=30)
    CACHE.mkdir(exist_ok=True, parents=True)
    rows = db.execute("""select n.agency,n.title,n.published,a.sha256,a.format,n.url,a.url,f.statute,t.stats
      from archive a join notice n on a.notice=n.url join attachment t on t.url=a.url left join form f on f.id=n.url
      where a.sha256 is not null order by n.agency,n.title,a.url""").fetchall()
    rules = []
    maps = {}
    skipped = Counter()
    seen = set()
    stage = Path("catalog/.originals.tmp")
    with ZipFile(stage, "w", compression=ZIP_STORED) as z:
        for org, title, stamp, digest, fmt, url, download, law, stats in rows:
            notice = NOTICES.get(digest[:8])
            if not law and not notice and digest[:8] not in BLANKS:
                continue
            if digest in seen:
                continue
            seen.add(digest)
            if re.search("병원체|뇌은행|화학물질|생물작용제|유전자", title):
                continue
            if json.loads(stats)["pages"] > 8:
                skipped["pages"] += 1
                continue
            key = "form-" + digest[:16]
            cache = CACHE / (key + ".json")
            src = Path("data/originals") / (digest + "." + fmt)
            if not cache.exists():
                try:
                    if notice:
                        v = clean(src, CACHE / (key + ".hwpx"), digest, cli, compare)
                    else:
                        v = build(src, key)
                    with tempfile.TemporaryDirectory() as tmp:
                        v["overflow"] = cli(
                            "export-svg", CACHE / (key + ".hwpx"), "-o", tmp
                        )["overflowCellLines"]
                except (
                    ValueError,
                    KeyError,
                    subprocess.SubprocessError,
                    ET.ParseError,
                ) as e:
                    v = {"skip": str(e)[:32]}
                cache.write_text(json.dumps(v, ensure_ascii=False))
            else:
                v = json.loads(cache.read_text())
            if "skip" in v:
                skipped[v["skip"]] += 1
                continue
            if not notice:
                with ZipFile(CACHE / (key + ".hwpx")) as base:
                    xml = base.read("Contents/section0.xml")
                    cells = list(ET.fromstring(xml).iterfind(".//{*}tc"))
                    # A tab/full-width space can have tail text. Avoid appending
                    # to runs with controls or mistaking their tail for a blank.
                    v["slots"] = [
                        slot
                        for slot in fields(xml)
                        if all(
                            len(t) == 0 for t in cells[slot["cell"]].iterfind(".//{*}t")
                        )
                    ]
                    if len(v["slots"]) < 2:
                        skipped["mixed"] += 1
                        continue
            z.write(CACHE / (key + ".hwpx"), key + ".hwpx")
            name = BLANKS.get(digest[:8], re.sub(r"^\[서식 [^\]]+\]\s*", "", title))[
                :53
            ]
            number = title.split("]")[0].replace("[", "") if law else "첨부 양식"
            if notice:
                name = notice[0]
                number = (
                    "첨부 양식" if digest.startswith("9228895e") else "공고 원본 기반"
                )
            if digest[:8] in PRESS:
                number = "보도자료 원본 기반"
            name = name.replace("[", "(").replace("]", ")")
            labels = [x["label"] for x in v["slots"]]
            starter = (
                "# "
                + name
                + "\n\n"
                + "\n".join("- " + l + ": [" + l + "]" for l in labels)
                + "\n"
            )
            meta = {
                "category": (
                    "press"
                    if digest[:8] in PRESS
                    else "blank"
                    if digest.startswith("9228895e")
                    else "notice"
                    if notice
                    else "law"
                    if law
                    else "blank"
                ),
                "statute": law or title,
                "number": number,
                "stamp": stamp,
                "source": (download if law else url),
                "download": download,
                "sha256": digest,
                "format": fmt,
                "pages": v["pages"],
                "tables": v["tables"],
            }
            rules.append(
                {
                    "id": key,
                    "agency": org,
                    "name": name,
                    "starter": starter,
                    "body": 10,
                    "title": 16,
                    "number": "decimal",
                    "bullet": "○",
                    "color": "#223355",
                    "sections": labels,
                    "origin": meta,
                }
            )
            with ZipFile(CACHE / (key + ".hwpx")) as doc:
                v["header_crc"] = doc.getinfo("Contents/header.xml").CRC
                root = ET.fromstring(doc.read("Contents/section0.xml"))
                cells = list(root.iterfind(".//{*}tc"))
                texts = list(root.iterfind(".//{*}t"))
                for slot in v["slots"]:
                    if "run" in slot:
                        slot["text_index"] = slot["run"]
                    else:
                        nodes = list(cells[slot["cell"]].iterfind(".//{*}t"))
                        node = (
                            next(t for t in reversed(nodes) if (t.text or "").strip())
                            if slot["inline"]
                            else nodes[0]
                        )
                        slot["text_index"] = texts.index(node)
            maps[key] = v
    stage.replace("catalog/originals.zip")
    for filename, data in [("originals", rules), ("slots", maps)]:
        Path("catalog/" + filename + ".json").write_text(
            json.dumps(data, ensure_ascii=False, indent=1) + "\n"
        )
    print(
        len(rules),
        "accepted",
        sum(x["origin"]["pages"] for x in rules),
        "pages",
        sum(len(x["sections"]) for x in rules),
        "fields",
        dict(skipped),
    )
    print(Counter(x["agency"] for x in rules))


if __name__ == "__main__":
    compile_pack()
