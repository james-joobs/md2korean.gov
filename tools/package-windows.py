"""Bundle an existing x64 runtime with the current Windows build."""

import shutil
import tomllib
import unicodedata
from argparse import ArgumentParser
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

parser = ArgumentParser()
parser.add_argument(
    "--runtime", type=Path, help="Runtime directory for a GNU/LLVM cross-build"
)
parser.add_argument(
    "--exe",
    type=Path,
    default=Path("target/release/md2gov.exe"),
)
args = parser.parse_args()
version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf8"))["package"][
    "version"
]
bundle = Path(f"dist/md2gov-{version}-windows-x64")
bundle.mkdir(parents=True, exist_ok=True)
files = []
native = args.runtime is None
if native:
    import os

    runtime = Path(os.environ["RHWP_BIN"])
    files.append(Path(shutil.copy2(runtime / "rhwp.exe", bundle)))
    files.append(Path(shutil.copy2(runtime / "LICENSE", bundle / "LICENSE-rhwp.txt")))
else:
    for name in [
        "LICENSE-llvm.txt",
        "LICENSE-rhwp.txt",
        "WebView2Loader.dll",
        "libunwind.dll",
        "rhwp.exe",
    ]:
        files.append(Path(shutil.copy2(args.runtime / name, bundle)))
for path in [
    args.exe,
    Path("LICENSE"),
    Path("catalog/candidates.json"),
    *sorted(Path("examples").glob("*.md")),
]:
    files.append(Path(shutil.copy2(path, bundle)))
guide = bundle / "사용법.txt"
guide.write_text(
    f"""문서로 {version} · Windows x64
압축을 모두 풀고 md2gov.exe를 실행하세요. 같은 폴더에 rhwp.exe를 유지하세요.
시스템에 WebView2 Runtime과 Visual C++ x64 재배포 패키지가 필요합니다. 두 패키지는 포함되지 않습니다.
왼쪽에서 MD, TXT, HWP, HWPX 파일을 열거나 끌어 놓으세요. 원고에 맞는 서식을 적용하여 오른쪽에 미리보기를 표시합니다.
본문추천-원고.md를 열면 제목이 다른 원고에 맞는 추천 서식이 표시됩니다. 카드에 마우스를 올리거나 크게 비교를 누르고 원하는 카드를 한 번 클릭하세요. 되돌리기로 이전 서식에 돌아갑니다.
문단 추천에서 참고 기관과 업무별 근거를 검토하고 한 문단 또는 모두 채우기를 누르세요. 다른 내용을 편집하기 전까지 되돌릴 수 있습니다.
문단 추가에서 업무와 기관을 고르고 내용을 검토한 뒤 원고에 추가하세요.
간편 작성에서 업무를 고르고 세부 정보와 문서 구성을 조정한 다음 편집기로 가져오세요.
서식 갤러리에서 기관과 유형을 선택한 뒤 첫 쪽을 확인하고 이 서식으로 새 문서를 누르세요.
빈칸 버튼에서 값을 채운 후 원고에 반영을 누르세요. HWPX 저장으로 내보냅니다.
양식자동입력-원고.md를 열면 교원자격증 재교부 신청서에 7칸이 채워집니다.
다른 양식은 서식 갤러리에서 원고로 자동 입력을 누르세요. 입력값 검토에서 미입력과 중복 후보를 확인하세요.
직접 수정한 값은 양식에 반영을 누르세요. 원고 MD와 양식 입력값 MD는 따로 저장할 수 있습니다.
일반 Markdown은 일반 문서 유형을 선택하여 내 원고에 적용을 누르세요.
한글 → MD로 HWPX 또는 HWP를 연 후 MD 저장을 누르세요. 그림 및 병합 셀은 그대로 유지되지 않을 수 있습니다.
게시 당시 로고와 표어가 포함될 수 있습니다. 현재의 지정 서식, 실제 기입 위치와 쪽 나눔을 제출 전에 한컴오피스에서 확인하세요.
""",
    encoding="utf-8-sig",
)
with ZipFile(str(bundle) + ".zip", "w", compression=ZIP_DEFLATED) as z:
    for p in [*files, guide]:
        z.write(p, unicodedata.normalize("NFC", str(p.relative_to(bundle.parent))))
