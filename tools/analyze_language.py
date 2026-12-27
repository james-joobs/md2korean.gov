"""Rebuild public aggregate evidence from the local HWP archive. No raw text in output."""
import argparse
import hashlib
import json
import re
import sqlite3
import subprocess
from collections import Counter, defaultdict
from pathlib import Path

PHRASES = """다음과 같이 공고합니다|다음과 같이 모집합니다|많은 참여 바랍니다|제출하여 주시기 바랍니다|문의하여 주시기 바랍니다|의견이 있는|기간 내에|접수된 서류|사실과 다를 경우|기재 착오|해당자에 한함|변경될 수 있음|예산의 범위|별도 안내|개별 통보|서류전형|공고일 현재|증빙서류|세부 추진계획|붙임과 같이|참고하시기 바랍니다|협조하여 주시기 바랍니다|추진 배경|사업 개요|지원 대상|선정 절차|제출 서류|유의 사항|문의처|응시 자격|공적 조서|입찰 참가 자격|개정 이유|주요 내용|의견 제출|신청 방법|담당 부서""".split("|")


def pages(paths, cache):
    if cache:
        for f in sorted(cache.glob("batch.*.ndjson")):
            with f.open(encoding="utf-8") as stream:
                yield from map(json.loads, stream)
        return
    for i in range(0, len(paths), 80):
        result = subprocess.run(
            ["rhwp", "batch", "export-text", "--threads", "4", "--json"],
            input="".join(f"{p}\n" for p in paths[i:i+80]), encoding="utf-8",
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=True, timeout=240,
        )
        yield from map(json.loads, result.stdout.splitlines())


def compact(s):
    return re.sub(r"\s+", "", s)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cache", type=Path, help="Use locally extracted rhwp batch output")
    args = parser.parse_args()
    catalog = Path("catalog")
    jobs = json.loads((catalog / "workflows.json").read_text(encoding="utf-8"))
    sections = [b for w in jobs for b in w["blocks"]]
    terms = set(PHRASES)
    for b in sections:
        terms.update(b["terms"])
    db = sqlite3.connect("file:data/notices.db?mode=ro", uri=True)
    agencies = defaultdict(set)
    kinds = defaultdict(set)
    for sha, agency, kind in db.execute(
        "SELECT sha256,agency,kind FROM archive a JOIN notice n ON a.notice=n.url WHERE sha256 IS NOT NULL"
    ):
        agencies[sha].add(agency)
        kinds[sha].add(kind)
    paths = sorted(Path("data/originals").glob("*.hwp*"))
    for p in paths:
        if p.stem not in agencies or hashlib.sha256(p.read_bytes()).hexdigest() != p.stem:
            raise ValueError(f"원본 대조 실패 {p}")
    by_agency, by_kind = defaultdict(Counter), defaultdict(Counter)
    seen = set()
    formats = Counter()
    chars = 0
    tokens = {k: compact(k) for k in sorted(terms)}
    for d in pages(paths, args.cache):
        f = Path(d["source"])
        sha, text = f.stem, d.get("text", "")
        if not text.strip() or sha in seen or sha not in agencies:
            continue
        seen.add(sha)
        chars += len(text)
        formats[f.suffix[1:]] += 1
        t = compact(text)
        found = {k for k,v in tokens.items() if v in t}
        found.add("전체")
        for key in agencies[sha] | {"전체"}:
            by_agency[key].update(found)
        for key in kinds[sha]:
            by_kind[key].update(found)
    if seen != {p.stem for p in paths}:
        raise ValueError("원본 파일과 추출 결과가 다릅니다.")
    data = dict(formats=formats, chars=chars, agencies=by_agency, kinds=by_kind)
    (catalog/"language.json").write_text(json.dumps(data,ensure_ascii=False,sort_keys=True,indent=2)+"\n",encoding="utf-8")
    top = by_agency.pop("전체")
    lines = [
        "# 보관 원문에서 확인한 문구와 문서 구성", "",
        f"SHA-256으로 대조한 고유 파일 {len(seen):,}개, 기관명 {len(by_agency)}개, 추출 문자 {chars:,}자. HWP {formats['hwp']:,}개와 HWPX {formats['hwpx']:,}개를 rhwp로 읽었다.",
        "기관명은 게시 당시 명칭이며 산하기관을 포함한다. 보관분에 한정한 집계다. 같은 파일이 여러 기관이나 게시 유형에 연결되면 해당 집단마다 한 번, 전체에서는 한 번 센다.",
        "본문·표·붙임의 공백을 지우고 지정한 표현이 한 번 이상 나오는 파일 수를 센다. 제목과 본문을 구분하지 않아 서식 사용 비율이나 공식 지침을 뜻하지 않는다.",
        "문단은 반복 표현과 자료의 구성을 검토해 새로 작성했다. 원문 연락처, 개인 이름, 날짜, 처분이나 의무 조항을 자동 전재하지 않는다.",
        "앱의 문단 검색에서 업무와 기관을 고르면 각 문단에 연결된 표현 중 해당 기관의 문서에서 가장 자주 확인된 표현과 파일 수를 표시한다.",
        "", "## 반복 표현", "", "|표현|파일 수|", "|---|---:|",
        *[f"|{p}|{top[p]:,}|" for p in PHRASES], "",
    ]
    for label, group in [("게시 유형", by_kind), ("기관명", by_agency)]:
        lines += [f"## {label}별 주요 표현", "", f"|{label}|파일 수|표현별 파일 수|", "|---|---:|---|"]
        for name,c in sorted(group.items(),key=lambda p:(-p[1]["전체"],p[0])):
            ranking=sorted((p for p in PHRASES if c[p]),key=lambda p:-c[p])[:6]
            lines.append(f"|{name}|{c['전체']}|"+", ".join(f"{p} {c[p]}" for p in ranking)+"|")
        lines.append("")
    lines += ["## 재현 방법","","저장소 최상위에서 `python3 tools/analyze_language.py`를 실행한다. 로컬 원본과 색인 DB가 필요하다. 상세 수치는 [집계 파일](language.json)에 있다.", ""]
    (catalog/"LANGUAGE.md").write_text("\n".join(lines),encoding="utf-8")
    print(len(seen),len(by_agency),len(terms),len(sections),chars)


if __name__ == "__main__":
    main()
