# 문서로 개발과 배포

[처음으로](../README.md) · [사용 설명서](guide.md) · [버전 태그로 배포](#github-actions로-배포하기) · [수집 도구](#인터넷-연결-수집-pc)

이 문서의 명령은 저장소 최상위 폴더에서 실행합니다.

## 빌드 및 테스트

Rust 2024 에디션을 사용합니다. 기본 GUI 빌드는 Windows와 macOS용입니다. CLI 전용 빌드는 `--no-default-features`로 선택합니다. 빌드 시 공개 의존성을 받아야 하므로 개발망에서 빌드한 뒤 실행 패키지만 반입하는 방식을 권장합니다.

```sh
cargo build --release --locked
cargo run --release -- list
cargo run --release -- suggest examples/본문추천-원고.md
cargo run --release -- convert mss-support examples/지원사업.md 결과.hwpx
cargo run --release -- extract examples/추진계획.hwpx 복원.md
cargo test --release -- --include-ignored
node --test tools/test_preview.mjs
MD2GOV_BENCH=1 cargo test --release editor_timing -- --ignored --nocapture
cargo clippy --release --all-targets -- -D warnings
```

통합 테스트에는 rhwp 0.8.6이 필요합니다. macOS 패키징은 Python 3.11 이상이 설치된 환경에서 `tools/package-macos.sh`를 실행합니다. rhwp 라이선스 파일 경로는 `RHWP_LICENSE`로 지정할 수 있습니다. Windows에서 소스 빌드 후 실행할 경우 `rhwp.exe`를 실행 파일 옆에 둡니다. 콘솔 출력이 필요한 Windows CLI는 `cargo build --release --locked --no-default-features`로 빌드하세요.

### GitHub Actions로 배포하기

배포할 커밋에서 새 버전 태그를 만들어 푸시합니다. 아래 예시의 버전은 배포할 때마다 올려 주세요.

```sh
git tag v0.9.2
git push origin v0.9.2
```

[Desktop release](https://github.com/james-joobs/md2korean.gov/actions/workflows/release.yml)는 `v주.부.패치` 형식의 태그에서 버전을 가져옵니다. 각 숫자는 0~65535 범위의 정수로 앞에 0을 붙이지 않습니다. 빌드용 복사본에서만 Cargo 패키지와 Windows 파일 정보, macOS 앱 정보 및 ZIP 이름을 맞춥니다. 소스의 버전 번호를 미리 수정할 필요가 없습니다.

1. Windows x64(MSVC)와 macOS Apple Silicon에서 각각 rhwp 0.8.6의 SHA-256을 확인하고 빌드합니다.
2. 원본 서식 317종을 포함한 Rust 테스트와 편집기 및 수집 도구 테스트를 실행합니다. 압축을 푼 앱으로 한글과 공백이 있는 경로에서 문서 변환을 확인합니다. Windows에서는 실제 편집기 창도 조작해 원고 입력부터 서식 적용과 되돌리기까지 검사합니다.
3. 두 운영체제의 테스트가 통과하면 ZIP 두 개의 버전과 압축 상태를 검사합니다. GitHub Releases에는 `md2gov-windows-x64.zip`, `md2gov-mac-arm64.zip`과 `SHA256SUMS.txt`를 게시합니다. README의 `releases/latest/download/` 링크가 이 파일 이름을 사용합니다. ZIP 내부와 Actions 빌드 산출물에는 버전이 남습니다.

기존 릴리스를 덮어쓰지 않습니다. 릴리스가 게시된 뒤에는 [최신 릴리스](https://github.com/james-joobs/md2korean.gov/releases/latest)의 버전과 README의 두 직접 다운로드 링크를 확인하세요.

게시 없이 확인하려면 GitHub Actions의 **Desktop release → Run workflow**에서 브랜치를 선택합니다. 선택 입력란 `test_tag`에 `v0.9.2`처럼 입력하면 실제 태그를 만들지 않고 버전 반영까지 검증합니다. 비워 두면 Cargo.toml의 버전으로 빌드합니다. 실행 결과의 **Artifacts**에서 두 ZIP과 Windows 미리보기 화면을 받을 수 있습니다.

게시된 Windows 앱은 [Test published Windows ZIP](https://github.com/james-joobs/md2korean.gov/actions/workflows/check-windows.yml)에서 다시 검사할 수 있습니다. **Run workflow**를 누르면 README의 최신 ZIP과 체크섬 파일을 내려받아 해시를 대조한 뒤 압축을 풀고 앱을 실행합니다.

## 인터넷 연결 수집 PC

수집·분석 도구는 Python 3.11 이상과 rhwp를 사용합니다. 수집 PC의 문서 원본이나 SQLite를 편집기에 연결할 필요가 없습니다. 기관별 수집 정책을 확인하고 소량부터 실행하세요. 도구는 허용된 공개 도메인과 robots.txt를 확인하고 순차적으로 요청합니다. 요청 사이의 최소 간격은 2.1초입니다.

```sh
python3 -m venv .venv
. .venv/bin/activate
python3 -m pip install -r tools/requirements.txt
python3 -m unittest discover -s tools
python3 tools/collect.py --boards job notice 310 83 126 81 125 --pages 1
python3 tools/bizinfo.py --pages 1
python3 tools/analyze.py --limit 2
python3 tools/report.py --drafts catalog/candidates.json
python3 tools/road.py --pages 1 --details 2
```

- `road.py`는 CODIL의 별도 기술자료 목록과 공개 항목만 가져옵니다. curl을 사용하며 연도 필터를 적용하지 않습니다. `--start`로 목록 시작 쪽을, `--pages 0 --details 10`으로 기존 목록에서 상세 10건을 지정합니다. `--export-only`로 SQLite의 road 테이블을 JSON으로 내보냅니다.
- 부처 목록 수집의 기본 기간은 실행일 기준 최근 5년입니다. `--since 2021-12-23 --until 2026-12-23`으로 기준일을 고정할 수 있습니다. 페이지 수는 게시판마다 적용됩니다. `--resume`은 게시판별 마지막 저장 페이지 다음부터 진행합니다. 페이지가 이동하는 게시판은 `--start`로 일부 구간을 다시 읽으세요. URL 기반으로 갱신합니다. 다른 기간을 새로 수집할 때는 `--db`로 별도 데이터베이스를 지정하세요.
- `collect.py`는 중기부와 문체부의 7개 게시판을 다룹니다. `bizinfo.py`는 기업마당의 중앙부처 지원사업 메타데이터를 수집합니다. `--status Y`는 종료 사업, `--status N`은 진행 사업입니다.
- `analyze.py`의 `--limit`은 부처·유형별 최신 게시물 수입니다. `--kinds`와 `--agency`로 범위를 고릅니다. 부처 직영 게시판의 HWP·HWPX만 분석하며 기업마당 원문 추적, PDF·ZIP 분석은 제외합니다. 12 MB를 넘거나 rhwp 검사에서 검토가 필요한 파일은 건너뜁니다. 분석이 끝난 원본은 보관하지 않습니다.
- `report.py`는 집계와 서식 후보를 생성하고 SQLite의 파생 테이블 `template`을 갱신합니다. 원본 규칙은 `catalog/rules.json`에서 관리합니다. 검토한 JSON만 폐쇄망으로 옮겨 **서식 불러오기**를 사용하세요. 사용자 서식에는 기본 원고가 들어갑니다.
- `data/notices.db`와 `dist/`는 로컬 산출물로 Git에서 제외합니다. SQLite의 `notice`는 원문 URL·제목·게시일·기관·유형, `attachment`는 첨부 URL·파일 해시·분석 결과·오류, `crawl`은 게시판별 페이지 기록, `template`은 시범 및 검토용 규칙을 담습니다.

배포용 예시 파일은 macOS에서 release 빌드 후 `python3 tools/sample_pack.py`로 재생성합니다. rhwp와 rsvg-convert가 필요합니다.

### 원본 수집과 서식 검증 재개

온라인 작업 PC의 프로젝트 최상위에서 실행합니다. curl, rhwp, Python 의존성이 필요하며 갤러리 PNG 변환에 rsvg-convert를 사용합니다. 같은 호스트의 수집기가 이미 동작 중이면 해당 작업이 끝난 뒤 재개하세요.

```sh
sh tools/resume.sh forms
sh tools/resume.sh korea
sh tools/resume.sh mois
python3 tools/layouts.py
python3 tools/snapshot.py
python3 tools/archive_index.py
python3 -m unittest discover -s tools
cargo test --release -- --include-ignored
python3 tools/source_pack.py
```

- `resume.sh`에 `moel`, `fsc`, `mof`, `mcst`, `mss`, `biz`도 지정할 수 있습니다. `all`은 모든 수집기를 한 번씩 순차 실행합니다. `PAGES`와 `FILES`로 목록 페이지 범위와 원본 수집 작업량을 조절합니다. 목록이 비면 `collect.py --resume`과 `bizinfo.py --resume`으로 추가 색인합니다. `boards.py --refresh`는 목록을 재방문하고 아직 확인하지 않은 상세 페이지를 수집합니다.
- `harvest.py`는 공개 HWP·HWPX를 최대 32 MB까지 받아 rhwp 검사·분석을 통과한 것만 `data/originals`에 보관합니다. 정상 파일은 SHA-256으로 중복을 제거합니다. `archive` 테이블에서 실패와 보류를 별도로 추적합니다.
- `layouts.py`는 법정서식 후보와 해시를 지정한 공고문·기관 양식만 묶습니다. 원문이 달라진 공고는 `tools/notices.py`에서 문단과 표의 위치를 다시 확인해야 합니다. 규칙을 바꿀 때는 `CACHE`의 버전도 올려 재검증하세요. 원본 패키지와 입력란 정의는 빌드 시 포함됩니다. 수집 원본 전체 및 조사 DB는 앱에서 사용하지 않습니다.
- `snapshot.py`는 고정 시점 DB와 보고서, 기관별 CSV 및 원본 대조표를 생성합니다. 이후 앱에 반영하려면 테스트를 통과한 버전으로 다시 빌드합니다. Windows MSVC 패키징은 `RHWP_BIN`을 `rhwp.exe`와 `LICENSE`가 있는 폴더로 설정하고 Python 3.11 이상으로 `python tools/package-windows.py`를 실행합니다. GNU/LLVM 교차 빌드의 경우 rhwp, WebView2Loader, libunwind와 라이선스가 있는 런타임 폴더를 `python3 tools/package-windows.py --runtime 폴더 --exe 실행파일`로 지정합니다.
