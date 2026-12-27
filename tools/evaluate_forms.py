"""Offline black-box evaluation of all 317 forms. Run from repository root."""

import argparse
import csv
import json
import os
import random
import re
import subprocess
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

FORMS = json.loads(Path("catalog/originals.json").read_text(encoding="utf8"))
CASES = ("원본본문", "항목명", "변형", "일부", "중간발췌")
# Fixed test vocabulary, independent of the app's editable dictionary.
ALT = {
    "성명": "이름",
    "전화번호": "연락처",
    "전화": "유선전화",
    "생년월일": "출생일",
    "주민등록번호": "주민번호",
    "주소": "거주지",
    "전자우편주소": "이메일",
    "전자우편": "메일주소",
    "휴대전화번호": "휴대폰",
    "사업자등록번호": "사업자번호",
    "대표자성명": "대표자이름",
    "법인등록번호": "법인번호",
    "직위": "직책",
    "업체명": "회사명",
    "연락처": "연락전화",
    "소속": "부서",
    "담당자성명": "담당자이름",
    "팩스번호": "팩스",
    "소재지": "사업장주소",
    "상호": "상호명",
    "대표자": "대표성명",
    "회사명": "기업명",
    "주거": "거주주소",
    "신청사유": "신청이유",
    "공고일": "공고일자",
    "명칭": "명칭",
}


def originals():
    paths = [
        Path("data/originals")
        / (x["origin"]["sha256"] + "." + x["origin"]["format"].lower())
        for x in FORMS
    ]
    assert len(paths) == len(set(paths)) == 317 and all(p.is_file() for p in paths)
    raw = subprocess.check_output(
        ["rhwp", "batch", "export-text", "--threads", "4", "--json"],
        input="".join(f"{p}\n" for p in paths),
        text=True,
        stderr=subprocess.DEVNULL,
    )
    docs = {
        Path(row["source"]).stem: row["text"]
        for row in map(json.loads, raw.splitlines())
    }
    assert len(docs) == 317
    return docs


def norm(text):
    return "".join(c.lower() for c in text if c.isalnum())


def body(rule, text):
    # Strip front matter even for announcements whose actual headline
    # differs from the gallery name. No injected institution, number or law.
    category = rule["origin"]["category"]
    lines = [" ".join(s.split()) for s in text.splitlines() if s.strip()]
    skip = {"law": 2, "notice": 3, "press": 8, "blank": 3}[category]
    lines = lines[skip if len(lines) > skip else 2 :]
    clean = []
    for s in lines:
        k = norm(s)
        if (
            not k
            or norm(rule["name"]) in k
            or "별지" in k
            or re.search(r"제\d+호서식", k)
            or k.startswith(("제목", "공고번호", "보도자료"))
        ):
            continue
        clean.append(s)
    result = "\n".join(clean)
    # Block titles split across line breaks, too.
    while norm(rule["name"]) in norm(result):
        pos = norm(result).index(norm(rule["name"]))
        spans = [i for i, c in enumerate(result) if c.isalnum()]
        result = (
            result[: spans[pos]]
            + " "
            + result[spans[pos + len(norm(rule["name"])) - 1] + 1 :]
        )
    return result


def variants(index, rule, raw):
    title = f"# 내부 검토 메모 {index + 1}\n\n"
    original = body(rule, raw)
    assert norm(original) and norm(rule["name"]) not in norm(original)
    yield CASES[0], title + original, {}
    labels = rule["sections"]
    values = {k: f"값{i:02}" for i, k in enumerate(labels)}
    rng = random.Random(904 + index)
    order = list(labels)
    rng.shuffle(order)
    yield CASES[1], title + "\n".join(f"- **{k}**: {values[k]}" for k in order), values

    def rename(label):
        base, _, num = label.rpartition(" ")
        if not num.isdecimal():
            base, num = label, ""
        if not num and base + " 2" in labels:
            num = "1"
        return ALT.get(base, base) + (f" ({num})" if num else "")

    names = {k: rename(k) for k in order}
    collisions = Counter(map(norm, names.values()))
    for k in order:
        if collisions[norm(names[k])] > 1:
            names[k] = k
    for mode in CASES[2:4]:
        subset = (
            order
            if mode == CASES[2]
            else [k for i, k in enumerate(order) if i % 3 != 0]
        )
        rows = [(names[k], values[k]) for k in subset]
        if index % 3 == 0:
            md = "|항목|기재값|\n|---|---|\n" + "\n".join(f"|{k}|{v}|" for k, v in rows)
        elif index % 3 == 1:
            md = "\n".join(f"- **{k}** ： {v}" for k, v in rows)
        else:
            md = "\n\n".join(
                f"{k}{'은' if 0xAC00 <= ord(k[-1]) <= 0xD7A3 and (ord(k[-1]) - 0xAC00) % 28 else '는'} {v}입니다."
                for k, v in rows
            )
        yield mode, title + md, {k: values[k] for k in subset}
    # Defined after freezing 0.9, to measure sensitivity to short fragments.
    length = min(160, len(original) // 2)
    start = (len(original) - length) // 2
    yield CASES[4], title + original[start : start + length], {}


def evaluate(exe, directory, job, verify):
    idx, r, case, md, expected = job
    path = directory / f"{idx}-{case}.md"
    path.write_text(md, encoding="utf8")

    def run(*args):
        return json.loads(
            subprocess.check_output([exe, *args, path], stderr=subprocess.DEVNULL)
        )

    picks = [x["id"] for x in run("suggest")]
    got = {}
    if expected:
        got = {
            f["label"]: f["value"]
            for f in run("map-form", r["id"])["fields"]
            if f["value"]
        }
    ok = sum(got.get(k) == v for k, v in expected.items())
    verified = ""
    if verify and case == CASES[2]:
        output = path.with_suffix(".hwpx")
        # The renderer also checks table/page counts and all pages of SVG.
        if got:
            subprocess.run(
                [exe, "convert", r["id"], path, output], check=True, capture_output=True
            )
            info = json.loads(
                subprocess.check_output(
                    ["rhwp", "export-text", output, "--json"], stderr=subprocess.DEVNULL
                )
            )
            shown = norm("".join(page["text"] for page in info["pages"]))
            verified = sum(norm(v) in shown for v in got.values())
            if verified != len(got):
                raise ValueError(f"{r['id']} readback mismatch")
        else:
            verified = 0
    return {
        "case": case,
        "id": r["id"],
        "name": r["name"],
        "agency": r["agency"],
        "category": r["origin"]["category"],
        "rank": picks.index(r["id"]) + 1 if r["id"] in picks else 0,
        "picks": " ".join(picks),
        "supplied": len(expected),
        "correct": ok,
        "wrong": len(got) - ok,
        "verified": verified,
        "missed": "|".join(k for k in expected if k not in got),
        "misplaced": "|".join(k for k, v in got.items() if expected.get(k) != v),
    }


def summary(rows):
    for case in CASES:
        group = [x for x in rows if x["case"] == case]
        if not group:
            continue
        assert len(group) == 317
        print(
            case,
            "1위",
            sum(x["rank"] == 1 for x in group),
            "3위 이내",
            sum(x["rank"] > 0 for x in group),
            "미추천",
            sum(not x["picks"] for x in group),
            "정답",
            sum(x["correct"] for x in group),
            "제공",
            sum(x["supplied"] for x in group),
            "오입력",
            sum(x["wrong"] for x in group),
        )


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("exe")
    ap.add_argument(
        "--desktop",
        action="store_true",
        help="also run the current Rust desktop preview worker and read back variant HWPX files",
    )
    ap.add_argument("output", type=Path)
    ap.add_argument("--case", choices=CASES)
    args = ap.parse_args()
    docs = originals()
    jobs = [
        (i, r, *v)
        for i, r in enumerate(FORMS)
        for v in variants(i, r, docs[r["origin"]["sha256"]])
        if args.case is None or v[0] == args.case
    ]
    with (
        tempfile.TemporaryDirectory() as tmp,
        ThreadPoolExecutor(max_workers=5) as pool,
    ):
        rows = list(
            pool.map(lambda j: evaluate(args.exe, Path(tmp), j, args.desktop), jobs)
        )
        if args.desktop:
            path = Path(tmp) / "audit.json"
            path.write_text(
                json.dumps([j[3] for j in jobs], ensure_ascii=False), encoding="utf8"
            )
            log = subprocess.check_output(
                [
                    "cargo",
                    "test",
                    "--release",
                    "--locked",
                    "desktop::tests::audit_form_previews",
                    "--",
                    "--ignored",
                    "--nocapture",
                ],
                text=True,
                env={**os.environ, "MD2GOV_AUDIT_INPUT": str(path)},
            )
            views = json.loads(
                next(
                    s for s in log.splitlines() if s.startswith("MD2GOV_PREVIEWS=")
                ).split("=", 1)[1]
            )
            for row, ids in zip(rows, views, strict=True):
                row["cards"] = " ".join(ids)
                row["card_rank"] = ids.index(row["id"]) + 1 if row["id"] in ids else 0
    with args.output.open("w", encoding="utf-8-sig", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)
    summary(rows)
