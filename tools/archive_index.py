"""Searchable local index of the snapshot. No remote assets or API calls."""

import csv
import re
from html import escape
from pathlib import Path

HTML = """<!doctype html><html lang="ko"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none';style-src 'unsafe-inline';script-src 'unsafe-inline';base-uri 'none'">
<title>문서로 | 수집 원본</title><style>
*{box-sizing:border-box}body{margin:0;background:#f4f6fa;color:#1e3149;font:14px/1.55 system-ui,sans-serif}
header{background:#142743;color:white;padding:26px 5%}h1{font-size:22px;margin:0}p{margin:4px 0;color:#c1d2eb}
nav{position:sticky;top:0;z-index:2;display:flex;gap:8px;padding:16px 5%;align-items:center;flex-wrap:wrap;background:white;border-bottom:1px solid #d6e0ef}
select,input{padding:8px;font:inherit;min-width:95px;border:1px solid #c1cadd;background:white;border-radius:5px;color:inherit}
input{flex:1}main{padding:18px 5%}table{width:100%;border-collapse:collapse;background:white}
th{color:#657795;background:#e6edf5;text-align:left}th,td{padding:11px;border-bottom:1px solid #d6e0ef;white-space:nowrap}
td:nth-child(3){white-space:normal;min-width:18em}small{display:block;color:#546880;margin-top:3px}
a{color:#134da7;text-decoration:none}a:hover{text-decoration:underline}
</style><header><h1>문서로　 /　 수집 원본</h1><p>공개 문서 조사본　·　법정서식의 날짜는 소관 법령 시행일입니다. 같은 파일이 여러 게시물에 첨부될 수 있습니다.</p>
<p>문서명을 누르면 보관 원본이 열립니다. 원본에는 게시 당시 이름과 연락처가 포함될 수 있습니다.</p></header>
<nav>FILTERS<input id="q" placeholder="기관명, 공고명, 유형, 서식 ID 검색" type="search"><b id="count"></b></nav>
<main><table><thead><tr><th>게시·시행일</th><th>기관</th><th>문서명 / 출처</th><th>원본</th><th>분량</th><th>표</th></tr></thead><tbody>ROWS</tbody></table></main>
<script>
const rows=[...document.querySelectorAll('tbody tr')],filters=[...document.querySelectorAll('select')],q=document.getElementById('q'),normalize=x=>x.toLowerCase().replace(/\\s/g,'');
const labels=rows.map(r=>normalize(r.textContent));function render(){let n=0,unique=new Set();const query=normalize(q.value);rows.forEach((r,i)=>{r.hidden=filters.some((f,j)=>f.value&&r.getAttribute('data-f'+j)!==f.value)||!labels[i].includes(query);if(!r.hidden){n++;unique.add(r.querySelector('a').href)}});document.getElementById('count').textContent=n+'건 · 고유 '+unique.size+'개'}
for(const input of [...filters,q])input.oninput=render;render()
</script></html>"""


def build():
    with Path("data/manifest-0.3.csv").open(encoding="utf-8-sig", newline="") as file:
        rows = sorted(list(csv.reader(file))[1:], key=lambda r: r[2], reverse=True)

    def props(r):
        return [r[0], r[2][:4], r[3], r[5].upper()]

    filters = ""
    for i, label in enumerate(["기관", "연도", "분류", "형식"]):
        options = sorted({props(r)[i] for r in rows})
        filters += (
            f'<select aria-label="{label}"><option value="">전체 {label}</option>'
            + "".join(f"<option>{escape(v)}</option>" for v in options)
            + "</select>"
        )
    cards = []
    for r in rows:
        attrs = " ".join(f'data-f{i}="{escape(v)}"' for i, v in enumerate(props(r)))
        org, board, stamp, kind, title, fmt, pages, tables = [escape(v) for v in r[:8]]
        path = r[12].removeprefix("data/")
        assert re.fullmatch(r"originals/[a-f0-9]{64}\.hwpx?", path)
        assert (Path("data") / path).is_file()
        cards.append(
            f'<tr {attrs}><td>{stamp}</td><td>{org}</td><td><a href="{path}">{title}</a><small>{board} · {kind}　 {escape(r[13])}</small></td><td>{fmt.upper()}</td><td>{pages}쪽</td><td>{tables}개</td></tr>'
        )
    Path("data/원본찾기.html").write_text(
        HTML.replace("FILTERS", filters).replace("ROWS", "".join(cards)),
        encoding="utf8",
    )


if __name__ == "__main__":
    build()
