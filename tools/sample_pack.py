"""로컬 규칙에서 한글 예시, 원고와 첫 쪽 이미지를 함께 배포한다."""

import json
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile


def build():
    path = Path("catalog/rules.json")
    rules = json.loads(path.read_text(encoding="utf8"))
    Path("dist").mkdir(exist_ok=True)
    with (
        TemporaryDirectory() as folder,
        ZipFile(
            "dist/md2gov-0.2-templates.zip", "w", compression=ZIP_DEFLATED
        ) as archive,
    ):
        root = Path(folder)
        archive.write(path, "서식목록.json")
        archive.writestr(
            "사용법.txt",
            "문서로 0.2 시범 서식입니다. 원고와 한글 문서는 가상 예시입니다.\n기관의 최신 원본과 대조하세요. 대괄호를 실제 값으로 바꾸세요.\n서식목록.json은 앱의 서식 불러오기에서 선택할 수 있습니다.\n",
        )
        for r in rules:
            stem = root / r["id"]
            source = stem.with_suffix(".md")
            file = stem.with_suffix(".hwpx")
            source.write_text(r["starter"], encoding="utf8")
            run(["target/release/md2gov", "convert", r["id"], source, file], check=True)

            def rhwp(command, *args, file=file):
                return json.loads(
                    run(
                        ["rhwp", command, file, *args, "--json"],
                        capture_output=True,
                        check=True,
                    ).stdout
                )

            if rhwp("layout-anomaly")["hasSignal"]:
                raise ValueError("조판 확인 필요 " + r["id"])
            rendered = rhwp("export-svg", "-o", root, "-p", "0")
            if rendered["overflowCellLines"]:
                raise ValueError("셀 표시 범위 초과 " + r["id"])
            run(
                [
                    "rsvg-convert",
                    "-w",
                    "860",
                    rendered["pages"][0]["path"],
                    "-o",
                    stem.with_suffix(".png"),
                ],
                check=True,
            )
            for ext in [".md", ".hwpx", ".png"]:
                archive.write(
                    stem.with_suffix(ext), r["agency"] + "/" + r["name"] + ext
                )


if __name__ == "__main__":
    build()
