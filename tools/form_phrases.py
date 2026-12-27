"""Extract short distinguishing expressions from bundled, unfilled forms.
Uses no evaluation files, submitted values or external corpus.
"""

import json
import re
import subprocess
import tempfile
from collections import Counter
from pathlib import Path
from zipfile import ZipFile

CAT = Path("catalog")
ENDING = re.compile(
    r"(?:으로부터|으로서|에서는|에게|으로|에서|까지|부터|에도|과의|에|을|를|은|는|의|와|과|이|가)$"
)
STOP = re.compile(
    r"별지|서식|시행규칙|개정|접수번호|귀하|처리기간|서명|해당하는|하십시오|합니다|바랍니다|적습니다|적지|신청인|담당공무원|작성방법|주민등록번호|생년월일|전화번호|법인등록번호|사업자등록번호|전자우편|첨부서류|수수료|없음|백상지|미기재|따라|바탕색|연락처|대표자|소재지|개인정보|동의합니다|주십시오"
)


def expressions(text):
    terms = Counter()
    for line in text.splitlines():
        # Eliminate bracketed prompts, date/number fragments and page furniture.
        line = re.sub(r"\[[^\]]*\]", " ", line)
        for piece in re.split(r"[^가-힣 \t]+", line):
            words = piece.split()
            if not words:
                continue
            if all(len(w) == 1 for w in words):
                words = ["".join(words)]
            for i, w in enumerate(words):
                for n in (1, 2, 3):
                    if i + n > len(words):
                        break
                    token = "".join(words[i : i + n])
                    if len(token) > 4:
                        token = ENDING.sub("", token)
                    if 4 <= len(token) <= 15 and not STOP.search(token):
                        terms[token] += 1
    return terms


def generate():
    rules = json.loads((CAT / "originals.json").read_text(encoding="utf8"))
    with tempfile.TemporaryDirectory() as temp, ZipFile(CAT / "originals.zip") as z:
        paths = [z.extract(r["id"] + ".hwpx", temp) for r in rules]
        raw = subprocess.check_output(
            ["rhwp", "batch", "export-text", "--threads", "4", "--json"],
            input="".join(p + "\n" for p in paths),
            text=True,
            stderr=subprocess.DEVNULL,
        )
    docs = {
        Path(d["source"]).stem: d["text"] for d in map(json.loads, raw.splitlines())
    }
    terms = {}
    for r in rules:
        text = docs[r["id"]]
        # For releases, the editable body has already been removed. Source metadata
        # contains event-specific names, which should not become rules.
        terms[r["id"]] = expressions(text)
    freq = Counter(k for doc in terms.values() for k in doc)
    result = {}
    for identifier, doc in terms.items():

        def weight(k, doc=doc):
            return (-min(3, doc[k]), freq[k], abs(6 - len(k)), k)

        chosen = []
        for k in sorted(doc, key=weight):
            if freq[k] > 10 or any(k in other or other in k for other in chosen):
                continue
            chosen.append(k)
            if len(chosen) >= 28:
                break
        if chosen:
            result[identifier] = chosen
    (CAT / "form-phrases.json").write_text(
        json.dumps(result, ensure_ascii=False, sort_keys=True) + "\n", encoding="utf8"
    )
    print(len(result), "forms,", sum(map(len, result.values())), "expressions")


if __name__ == "__main__":
    generate()
