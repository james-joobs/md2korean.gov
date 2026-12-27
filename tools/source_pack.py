"""Produce a portable, offline, searchable preview of the same forms as the app."""

import csv
import io
import json
import subprocess
import tempfile
from hashlib import sha256
from html import escape
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

from layouts import cli

CATEGORIES = {
    "notice": "공고문",
    "press": "보도자료",
    "blank": "기관 양식",
    "law": "법정서식",
}
HTML = """<!doctype html><html lang="ko"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>문서로 | 원본 기반 서식</title>
<style>
*{box-sizing:border-box}body{font:15px/1.55 -apple-system,BlinkMacSystemFont,'Malgun Gothic',sans-serif;background:#edf1f6;color:#142538;margin:0}
header{padding:28px 5% 12px;background:#fff}h1{font-size:23px;margin:0}p{margin:6px 0;color:#506278}
nav{position:sticky;top:0;z-index:1;background:#fff;border-bottom:1px solid #ced8e5;padding:12px 5%;display:flex;gap:8px;align-items:center;flex-wrap:wrap}
select,input{font:inherit;min-width:110px;padding:7px 12px;border:1px solid #c4ccd4;border-radius:6px;background:white;color:inherit}
input{flex:1}main{display:grid;grid-template-columns:repeat(auto-fill,minmax(254px,1fr));gap:20px;padding:25px 5%}
article{background:white;border-radius:10px;overflow:hidden;border:1px solid #d4dce6;padding:14px;display:flex;flex-direction:column}
article[hidden]{display:none}img{background:white;border:1px solid #e0e3ea;object-fit:contain;width:100%;height:269px;display:block}
small{display:block;color:#586981;font-size:12px;margin:10px 0 3px}b{font-size:16px;word-break:keep-all}summary{cursor:pointer}
details{margin:6px 0 13px;color:#627287;font-size:13px}footer{margin-top:auto;display:flex;gap:7px}
a{text-decoration:none;color:#2454aa}footer a{border:1px solid #d3deea;padding:6px 12px;border-radius:6px;font-weight:600}footer a:first-child{background:#1e51b2;color:white}
</style>
<header><h1>문서로　/　원본 기반 서식</h1>
<p>첫 쪽을 누르면 확대됩니다. HWPX는 편집용이고 MD는 앱에서 같은 서식을 선택해 채울 수 있는 원고입니다.</p>
<p>각 기관의 게시 당시 표기와 표어가 포함될 수 있습니다. 제출 전에 최신 양식, 입력 위치와 쪽 나눔을 확인하세요.</p></header>
<nav><select id="type" aria-label="유형"><option value="">전체 유형</option>_TYPES_</select>
<select id="org" aria-label="기관"><option value="">전체 기관</option>_ORGS_</select>
<input id="q" type="search" aria-label="서식 검색" placeholder="서식명 · 근거 법령 · 입력란 검색"><b id="count"></b></nav><main>_CARDS_</main>
<script>
const $=id=>document.getElementById(id), cards=document.querySelectorAll('article');
function search(){let n=0;for(const c of cards){c.hidden=!!(($('org').value&&$('org').value!==c.dataset.org)||($('type').value&&$('type').value!==c.dataset.type)||!c.textContent.toLowerCase().replace(/\\s/g,'').includes($('q').value.toLowerCase().replace(/\\s/g,''))); if(!c.hidden)n++} $('count').textContent=n+'종';}
for (const id of ['q','type','org'])$(id).oninput=search;search();
</script></html>"""


def thumbnail(data):
    path = Path("target/census/thumbs") / (sha256(data).hexdigest() + ".png")
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "form.hwpx"
            source.write_bytes(data)
            svg = cli("export-svg", source, "-p", "0", "-o", folder)["pages"][0]["path"]
            subprocess.run(
                ["rsvg-convert", "-b", "white", "-w", "800", svg, "-o", path],
                check=True,
            )
    return path.read_bytes()


def build():
    rules = json.loads(Path("catalog/originals.json").read_text())
    cards = []
    index = io.StringIO()
    writer = csv.writer(index)
    writer.writerow(
        [
            "서식ID",
            "유형",
            "기관",
            "이름",
            "출전",
            "구분",
            "게시일 또는 시행일",
            "원본형식",
            "쪽",
            "표",
            "입력란",
            "원본 게시물",
            "SHA256",
            "파일 위치",
        ]
    )
    output = Path("dist/md2gov-0.3-originals.zip")
    output.parent.mkdir(exist_ok=True)
    with (
        ZipFile("catalog/originals.zip") as src,
        ZipFile(output, "w", compression=ZIP_DEFLATED) as z,
    ):
        for r in sorted(
            rules, key=lambda r: list(CATEGORIES).index(r["origin"]["category"])
        ):
            o = r["origin"]
            kind = CATEGORIES[o["category"]]
            org = r["agency"]
            key = r["id"]
            name = r["name"]
            path = f"{kind}/{org}/{key}"
            data = src.read(key + ".hwpx")
            z.writestr(path + ".hwpx", data)
            z.writestr(path + ".md", r["starter"])
            z.writestr(path + ".png", thumbnail(data))
            writer.writerow(
                [
                    key,
                    kind,
                    org,
                    name,
                    o["statute"],
                    o["number"],
                    o["stamp"],
                    o["format"],
                    o["pages"],
                    o["tables"],
                    len(r["sections"]),
                    o["source"],
                    o["sha256"],
                    path,
                ]
            )
            stamp = o["stamp"] + (" 시행" if kind == "법정서식" else " 게시")
            cards.append(f"""<article data-org="{escape(org)}" data-type="{kind}"><a href="{path}.png" target="_blank"><img loading="lazy" src="{path}.png" alt="{escape(name)} 첫 쪽"></a>
            <small>{escape(org)} · {kind} · {o["pages"]}쪽</small><b>{escape(name)}</b>
            <details><summary>{stamp} · 입력 {len(r["sections"])}개</summary>{escape(o["statute"])} · {escape(o["number"])}<p>{escape(" / ".join(r["sections"]))}</p>{key}</details>
            <footer><a download href="{path}.hwpx">HWPX</a><a download href="{path}.md">MD</a></footer></article>""")

        def options(seq):
            return "".join(f"<option>{escape(v)}</option>" for v in seq)

        html = (
            HTML.replace("_TYPES_", options(CATEGORIES.values()))
            .replace("_ORGS_", options(sorted({r["agency"] for r in rules})))
            .replace("_CARDS_", "".join(cards))
        )
        z.writestr("index.html", html)
        z.writestr("서식목록.csv", index.getvalue().encode("utf-8-sig"))
    Path("catalog/templates.csv").write_bytes(index.getvalue().encode("utf-8-sig"))
    print(output, len(cards))


if __name__ == "__main__":
    build()
