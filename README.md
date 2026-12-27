<h1 align="center">
  <img src="ui/icon.svg" width="76" alt=""><br>
  문서로
</h1>

<p align="center">
  <strong>메모와 표를 공문서 양식에 맞춰 편집 가능한 한글 파일로 만드세요.</strong><br>
  원고를 넣으면 본문에 맞는 서식을 추천하고, 선택한 양식의 입력란을 채웁니다.<br>
  인터넷 연결이나 AI 계정 없이 내 컴퓨터에서 작동합니다.
</p>

<p align="center">
  <a href="https://github.com/james-joobs/md2korean.gov/releases/latest/download/md2gov-windows-x64.zip"><img src="docs/windows.svg" width="284" alt="Windows x64 최신 ZIP 다운로드"></a>
  <a href="https://github.com/james-joobs/md2korean.gov/releases/latest/download/md2gov-mac-arm64.zip"><img src="docs/macos.svg" width="284" alt="macOS Apple Silicon 최신 ZIP 다운로드"></a>
</p>

<p align="center">
  <a href="#설치와-실행">설치 방법</a> ·
  <a href="#빠진-문단-한-번에-채우기">문단 추천 시연</a> ·
  <a href="#hwpx를-markdown으로-변환하기">HWPX → MD 시연</a> ·
  <a href="https://github.com/james-joobs/md2korean.gov/releases/latest">최신 릴리스</a> ·
  <a href="https://github.com/james-joobs/md2korean.gov/releases/latest/download/SHA256SUMS.txt">SHA-256 확인</a> ·
  <a href="docs/guide.md">사용 설명서</a>
</p>

![문서로 Windows 앱에서 심사 메모.md를 열고 추천 카드 세 개 중 ‘보조사업자 선정 공고’를 한 번 클릭해 7칸을 채운 뒤 공문서.hwpx를 저장하는 과정](docs/md2gov-demo.gif)

**‘심사 메모’를 열고 ‘보조사업자 선정 공고’ 카드를 한 번 누르면 7칸이 채워집니다.** 왼쪽 원고의 사업명과 선정기관이 오른쪽 공고문 표에 들어가는 모습을 확인해 보세요.

[완성 화면 보기](examples/windows-preview.png) · [예시 원고 보기](examples/본문추천-원고.md) · [완성한 HWPX 보기](examples/본문추천-결과.hwpx) · [다른 예제 둘러보기](examples/)

## 설치와 실행

| 내 컴퓨터 | 다운로드한 다음 |
|---|---|
| [**Windows x64**](https://github.com/james-joobs/md2korean.gov/releases/latest/download/md2gov-windows-x64.zip) | ZIP 전체를 풀고 `md2gov.exe`를 실행하세요. 같은 폴더의 `rhwp.exe`도 필요합니다. |
| [**macOS · Apple Silicon**](https://github.com/james-joobs/md2korean.gov/releases/latest/download/md2gov-mac-arm64.zip) | ZIP을 풀고 **문서로** 앱을 응용 프로그램 폴더로 옮겨 실행하세요. M 시리즈 Mac용입니다. |

- **Windows**에서 창이 열리지 않으면 [WebView2 Runtime](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)과 [Visual C++ x64 재배포 패키지](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170)를 확인하세요. 두 구성 요소는 ZIP에 들어 있지 않습니다.
- **macOS** 앱은 로컬 서명만 되어 있고 Apple 공증을 받지 않아 첫 실행 때 경고가 표시될 수 있습니다. Intel Mac용은 제공하지 않습니다.
- **폐쇄망**에서는 인터넷이 되는 PC에서 ZIP과 필요한 구성 요소를 받아 기관의 반입 절차를 따르세요. 문서 처리에 필요한 [rhwp](https://github.com/edwardkim/rhwp)는 앱에 포함됩니다. 망분리 환경의 보안 적합성은 기관별로 확인해야 합니다.

## 첫 공고문 만들어 보기

### 1. 원고를 넣습니다

왼쪽에 아래 예시를 붙여넣거나 [심사 메모 파일](examples/본문추천-원고.md)을 끌어 놓으세요. Markdown은 제목 앞에 `#`을, 목록 앞에 `-`를 쓰는 텍스트 형식입니다. 서식 이름을 몰라도 시작할 수 있습니다.

```md
# 지역문화 기록 프로젝트 심사 메모

- 공고번호: 예시기관 공고 제0000-00호
- 사업 제목: 지역문화 기록 지원사업
- 공고 내용: 지역문화 기록 지원사업의 보조사업자 선정 결과를 다음과 같이 공고합니다.
- 사업명: 지역문화 기록 지원
- 선정기관: 예시문화재단
- 공고일: 20XX년 3월 15일
- 발행 명의: 예시기관장
```

### 2. 내 원고가 들어간 서식을 비교합니다

**추천 서식**에서 **보조사업자 선정 공고** 카드에 마우스를 올리면 첫 쪽이 보입니다. 카드를 한 번 누르면 바로 적용됩니다. 잘못 골랐다면 **되돌리기**로 이전 서식에 돌아갑니다.

후보를 나란히 보려면 **크게 비교**를 누르세요. 최대 세 가지 서식을 비교할 수 있습니다.

![같은 심사 메모를 서로 다른 세 서식에 적용한 화면. 각 후보의 기관명과 채워진 칸 수를 비교할 수 있습니다.](examples/본문추천-비교.png)

### 3. 입력값을 검토하고 저장합니다

**입력값 검토**에서 원고의 어느 부분이 각 칸에 들어갔는지 확인하세요. 예시에서는 **7칸 중 7칸**이 채워집니다. 고친 값은 **양식에 반영**을 누른 뒤 오른쪽에서 위치와 쪽 나눔을 확인합니다.

- **HWPX 저장**으로 한글에서 편집할 수 있는 문서를 만듭니다.
- **MD 저장**으로 메모를 포함한 원고를 보관합니다. 양식에 들어간 값만 필요하면 검토 창의 **입력값 MD 저장**을 사용하세요.

> [!IMPORTANT]
> 자동 저장은 없습니다. 원고와 HWPX는 각각 저장하세요. 제출 전에는 기관의 최신 지정 서식, 입력 위치, 서명과 체크 표시를 한글에서 확인하세요.

## 어떤 작업을 할 수 있나요?

| 하고 싶은 일 | 시작하는 곳 | 직접 볼 수 있는 예시 |
|---|---|---|
| 신청서의 정해진 칸 채우기 | **서식 갤러리 → 원고로 자동 입력** | [교원자격증 재교부 신청서](examples/양식자동입력-원고.md) |
| [공고문에서 빠진 내용 찾기](#빠진-문단-한-번에-채우기) | **문단 추천 → 모두 채우기** | [지원사업 원고](examples/문단추천-원고.md) · [보완한 원고](examples/문단추천-결과.md) |
| 빈 화면에서 계획서 시작하기 | **간편 작성 → 업무 선택 → 편집기로 가져오기** | [교육계획 첫 쪽](examples/업무별-교육-1.png) · [교육계획 둘째 쪽](examples/업무별-교육-2.png) |
| [기존 한글 문서의 본문 재사용하기](#hwpx를-markdown으로-변환하기) | **••• → 한글 → MD → MD 저장** | [추진계획 HWPX](examples/추진계획.hwpx) · [추출한 원고](examples/추진계획-복원.md) |
| 자주 쓰는 기관 서식 등록하기 | **서식 만들기 → JSON 저장 후 등록** | [사용자 서식 안내](docs/guide.md#사용자-서식) |

**원본 기반 양식 317종**은 공고문과 신청서 등의 기존 배치를 유지하면서 지정된 칸에 값을 넣습니다. **일반 서식 20종**은 보고서와 계획서처럼 문단을 추가하거나 순서를 바꾸는 작업에 적합합니다. 두 유형 모두 **서식 갤러리**에서 찾을 수 있습니다.

## 빠진 문단 한 번에 채우기

일반 서식에서 원고를 열면 문서로가 본문과 표를 읽고 빠진 문단을 추천합니다. 예시 공고에는 **지원 내용**과 **구비 서류**가 이미 있어 두 항목은 다시 추천하지 않습니다.

![Windows 앱에서 지원사업 공고를 열고 사업 개요, 지원 제외 대상, 신청 방법 등 추천 초안을 검토한 뒤 모두 채우기를 한 번 눌러 8개 문단을 추가하는 과정](docs/md2gov-advice.gif)

**문단 추천**에서 초안을 검토한 뒤 **모두 채우기**를 한 번 누르면 사업 개요, 신청 방법, 문의처 등 8개 문단이 추가됩니다. 필요한 문단만 골라 넣으려면 해당 항목의 **＋ 문단 추가**를 누르세요.

원고 표에 있던 ‘디지털전환지원팀’은 사업 개요의 주관 부서에 들어갑니다. 원고에 없던 `[사업 기간]`은 **빈칸**에서 직접 입력하세요.

[처음 원고](examples/문단추천-원고.md) · [문단을 채운 원고](examples/문단추천-결과.md) · [결과 HWPX](examples/문단추천-결과.hwpx) · [문단 추천 사용법](docs/guide.md#원고에-빠진-문단-채우기)

## HWPX를 Markdown으로 변환하기

기존 계획서를 다음 업무의 초안으로 쓰려면 오른쪽 위 **••• → 한글 → MD**에서 HWPX 파일을 여세요. 왼쪽에 제목과 본문이 Markdown으로 표시됩니다.

![Windows 앱에서 한글 → MD를 선택해 추진계획.hwpx를 열고, 왼쪽에서 변환한 제목과 본문을 확인한 뒤 MD 저장으로 원고.md를 만드는 과정](docs/md2gov-extract.gif)

오른쪽은 추출한 내용을 현재 서식에 맞춰 다시 조판한 미리보기입니다. 왼쪽 원고를 확인하고 상단의 **MD 저장**을 누르면 별도의 `.md` 파일이 만들어집니다. 그림이나 병합 셀은 그대로 복원되지 않을 수 있으니 원본도 보관하세요.

[원본 추진계획 HWPX](examples/추진계획.hwpx) · [변환한 Markdown](examples/추진계획-복원.md) · [한글 문서 가져오기 안내](docs/guide.md#한글-문서를-markdown으로-가져오기)

## 자주 묻는 질문

<details>
<summary><strong>원고에 없는 값은 어떻게 처리하나요?</strong></summary>

교원자격증 재교부 신청서 예시에서는 ‘이름’을 ‘성명’에, ‘거주지’를 ‘주소’에 연결합니다. 원고에 없는 주민등록번호는 비워 둡니다. **미입력만**을 켜면 확인할 칸을 추려서 볼 수 있습니다.

![교원자격증 재교부 신청서 입력값 검토 화면. 여덟 칸 중 일곱 칸을 채우고 원고에 없는 한 칸을 비워 둔 모습](examples/양식자동입력-검토.png)

일반 서식의 문단 추천에서는 확인되지 않은 일시나 연락처를 `[담당자 연락처]`처럼 표시합니다. **빈칸**에서 실제 값을 입력하세요.

</details>

<details>
<summary><strong>추천이 없거나 엉뚱한 서식이 나오면 어떻게 하나요?</strong></summary>

이름과 전화번호만으로는 신청 목적을 구분하기 어렵습니다. ‘이사 중 자격증을 분실해 재교부를 신청합니다’처럼 목적을 적거나 `## 신청인`, `## 대리인`으로 역할을 나눠 보세요. 기관을 알고 있다면 **서식 갤러리**에서 직접 고를 수도 있습니다.

</details>

<details>
<summary><strong>한글 파일을 가져오면 무엇이 유지되나요?</strong></summary>

HWP와 HWPX에서 본문과 표를 읽어 Markdown으로 저장할 수 있습니다. 그림, 병합 셀, 수식, 머리말, 글꼴과 여백은 그대로 복원되지 않을 수 있습니다. 오른쪽에는 현재 서식으로 다시 만든 결과가 표시됩니다. 원본 파일을 따로 보관하세요.

텍스트 파일은 UTF-8 기준 2 MB 이하, 한글 파일은 32 MB 이하이면서 500쪽 이내여야 합니다. [문법과 변환 범위](docs/guide.md#일반-문서-변환-규칙)

</details>

## 본문만으로 얼마나 잘 찾을까요?

내장 양식 317종을 각각 다섯 가지 방식으로 바꿔 시험했습니다. 제목을 뺀 원본에서는 **316종**을 첫 번째로 찾았고, 표현을 바꾸고 일부 항목까지 뺀 원고에서는 **225종**을 찾았습니다.

![각 조건에서 첫 번째 추천이 맞은 비율. 원본 본문 99.7%, 중간 발췌 86.1%, 순서 변경 81.7%, 유사어와 표·목록 81.4%, 변형 후 일부 항목 삭제 71.0%](docs/recommendation.svg)

이 수치는 내장 양식을 변형한 시험에서 **서식을 찾은 비율**입니다. 실제 사용자 원고의 정확도나 각 칸에 값을 올바르게 넣은 비율은 다를 수 있습니다. 이름이 비슷하면 기관명과 서식 번호도 함께 확인하세요.

[추천과 자동 입력 평가 방법](catalog/FORM-EVALUATION.md) · [1,585건 결과표](catalog/form-evaluation.csv) · [서식별 원본 출처](catalog/templates.csv) · [공개 자료 조사 범위](catalog/CENSUS.md)

## 더 알아보기

문서로는 Rust로 만든 데스크톱 앱입니다. 내장 규칙과 공개 자료에서 집계한 표현을 사용해 원고를 분석합니다. 편집기는 원고를 외부 서버에 보내지 않으며, 온라인 자료 수집 도구는 별도로 실행합니다.

[사용 설명서](docs/guide.md) · [개발·테스트·자동 배포](docs/development.md) · [GitHub Actions](https://github.com/james-joobs/md2korean.gov/actions/workflows/release.yml) · [문제 신고](https://github.com/james-joobs/md2korean.gov/issues) · [라이선스](LICENSE)

오류를 제보할 때는 운영체제와 앱 버전, 재현 순서를 적어 주세요. 원고와 화면 예시의 개인정보나 내부 자료는 가상 값으로 바꿔 주세요.
