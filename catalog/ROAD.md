# 영상 사례와 공개자료를 바탕으로 만든 서식

2026년 12월 23일 조사. [공유 영상](https://www.threads.com/share/GdHqd37U7)의 작성 과정을 참고해 한글에서 직접 편집할 수 있는 표와 문단으로 재구성했다. 영상에 나온 문서와 동일한 원본 파일이나 한국도로공사 내부 표준 서식은 확보하지 못했다. 예시의 부서, 일정, 내용은 시연용이다.

## 화면에서 확인한 작업

| 영상 구간 | 화면에 보이는 내용 | 앱에서 재현하는 방법 |
|---|---|---|
| 시작~약 10초 | 제목 위아래 선, 오른쪽 날짜와 담당자, 로마숫자 소제목, 연노란 요약, 붙임, 경과 상자, 단계별 표 | 한국도로공사 → 사업 추진계획. [미리보기](../examples/추진계획.png)와 [편집 가능한 HWPX](../examples/추진계획.hwpx) |
| 약 11~20초 | 한 줄에 제목·부서·내선 입력, 두 번째 제목, 요약과 붙임, 꺽쇠박스, 단계별로 한 줄씩 입력한 순서표 | [추진계획 원고](../examples/추진계획.md). 단계별 내용을 여러 행으로 나누고, 각 단계를 한 열로 배치한다. |
| 약 21초~끝 | 교육 개요와 주요 내용, 향후 계획에 네모·원·바 기호를 적용 | 한국도로공사 → 직원 교육계획. [원고](../examples/교육계획.md), [미리보기](../examples/교육계획.png), [HWPX](../examples/교육계획.hwpx) |

영상에서 보이는 버튼의 존재와 실제 동작을 구분했다. 앱은 요약·목차·결재·붙임·별첨·글상자·꺾쇠박스·3~5단 순서표를 넣는다. 목차는 큰 소제목의 목록이고, 결재는 빈 표다. 전자결재 연동, 쪽 번호가 있는 목차, 별도 표지 생성, 단계 사이의 화살표 도형은 구현 범위에서 제외했다. 제목선, 여백, 색상, 글자 크기는 시범값이다.

## 자료를 찾고 분류한 방법

[건설기술정보시스템 원가절감 사례](https://www.codil.or.kr/viewCostSave.do?gr=spub&searchText=%ED%95%9C%EA%B5%AD%EB%8F%84%EB%A1%9C%EA%B3%B5%EC%82%AC)에서 한국도로공사 명칭이 있는 발행처를 대상으로 목록 114쪽을 확인했다. [목록과 상세 출처](road.json)에 자료 코드, 출처 URL, 제목, 발행처, 제목 기준 분류와 일부 상세 항목을 보관했다. 자료 코드 기준 1,140건이다. 5년보다 오래된 기술자료를 포함하므로 [부처 게시물 3,479건](REPORT.md)과 구분해 집계한다.

| 기술검토 | 개선방안 | 기타 기술자료 | 업무기준 | 안전관리 | 적용방안 | 추진계획 |
|---:|---:|---:|---:|---:|---:|---:|
| 339 | 322 | 203 | 97 | 82 | 74 | 23 |

제목에 여러 유형이 있으면 계획, 안전, 검토, 개선, 기준, 적용 순으로 한 번만 분류했다. 계획·안전·표지·점검 등을 우선해 상세 페이지 99건을 읽었다. 92건에서 미리 정한 항목 표현이 발견됐다. 나머지 7건은 일치하는 표현이 없었다. JSON에서 fields가 null인 1,041건은 목록만 수집했고 빈 배열은 상세에서 일치 항목을 찾지 못했다는 뜻이다. 로그인이 필요한 첨부파일을 수집하거나 배포하지 않았다.

공개 상세의 첫 번째 표에서 공백을 제거하고 항목 이름을 대조했다. 92건 모두에서 사업개요, 일반현황, 현황 및 문제점, 개선내용, 결론 등의 표현을 확인했다. 적용방안 28건, 개선방안 25건, 추진계획 20건, 추진경위 16건, 기대효과 14건, 추진경과 8건, 추진일정 5건이다. 사이트 공통 항목명과 본문 중 언급도 포함하므로 이 빈도를 원문 서식의 실제 소제목 비율로 해석할 수 없다.

## 서식별 근거

| 추가 서식 | 근거와 편집 판단 |
|---|---|
| 사업 추진계획, 직원 교육계획 | 영상에서 직접 확인한 두 사례. 추진 절차와 교육 하위 목록을 각각 예시로 구성했다. |
| 안내표지 개선계획 | [표지체계 개선 추진계획](https://www.codil.or.kr/viewDtlCostSave.do?gubun=costsave&pMetaCode=EDGCODA00231)과 [안내표지 세부 추진계획](https://www.codil.or.kr/viewDtlCostSave.do?gubun=costsave&pMetaCode=EDGCODA00526)을 참고해 배경·경위·문제점·개선 방안·일정으로 나눴다. |
| 설계 개선 검토서 | [교각 설계 개선 검토](https://www.codil.or.kr/viewDtlCostSave.do?gubun=costsave&pMetaCode=EDGCODA01026)를 참고해 기존안과 개선안을 대조하는 표를 만들었다. |
| 현장 안전점검 계획, 시설물 유지관리 대책 | [확장공사 현장 안전관리](https://www.codil.or.kr/viewDtlCostSave.do?pMetaCode=EDGCODA00958&gubun=costSave)와 [방음시설 유지관리](https://www.codil.or.kr/viewDtlCostSave.do?pMetaCode=EDGCODA01067&gubun=costSave)를 주제로 점검표와 조치 이력을 설계했다. |
| 터널 방재교육 운영계획, 교육 운영 결과보고 | [한국도로공사 터널 방재교육 안내](https://ex.co.kr/portal/edu/AntiDisaEduList.do)와 [교육운영계획 공개자료](https://www.data.go.kr/data/15105424/fileData.do?recommendDataYn=Y)를 참고했다. 시간표와 수료 현황표는 새로 구성했다. |
| 기술개발 지원 공고 | [중소기업 기술개발 지원 공고](https://www.bizinfo.go.kr/sii/siia/selectSIIA200Detail.do?pblancId=PBLN_000000000128516)와 [창업·벤처기업 모집 공고](https://www.bizinfo.go.kr/sii/siia/selectSIIA200Detail.do?pblancId=PBLN_000000000127016)를 대조했다. 금액과 기간은 빈칸으로 두었다. |
| 에너지 절약 개선계획, 시설 설치기준 검토 | [영업소 에너지 절약 계획](https://www.codil.or.kr/viewDtlCostSave.do?pMetaCode=EDGCODA01070&gubun=costSave)과 [휴게소 안전시설 설치기준](https://www.codil.or.kr/viewDtlCostSave.do?pMetaCode=EDGCODA01043&gubun=costSave)을 참고해 기준·변경안과 산출 근거를 비교하는 표를 구성했다. |
| 과제별 시행계획 | [성과관리 시행계획 PDF 155쪽](https://evaluation.go.kr/upload2/atch/eval/20230307134745105.pdf#page=155)의 기호 위계와 절차표를 참고했다. 제목 띠와 요약 배치는 [국무조정실 공개자료 PDF 3쪽](https://www.opm.go.kr/opm/news/press-release.do?articleNo=145095&attachNo=126362&mode=download#page=3)과도 대조했다. |

## 검증

20종의 기본 원고를 실제 HWPX로 만들고 rhwp로 조판 이상 여부와 표의 각 셀을 확인했다. 역변환한 MD를 같은 서식으로 파싱했을 때 제목·문단·표의 구조가 일치했다. 원고에서 자동으로 생성된 항목 번호나 줄 간격은 추출된 MD에 다르게 나타날 수 있다. 한컴오피스에서 편집 후 다시 저장한 결과까지 보장하지 않는다.

외부 [문화체육관광부 행정예고](https://www.mcst.go.kr/site/s_notice/notice/noticeView.jsp?pSeq=18879)의 HWPX도 시험했다. 굵은 번호 문단 4개를 소제목으로 추출했다. 공고번호와 서문 뒤에 나오는 문서 제목은 본문에 남아 있어 다시 변환할 때 사용자가 제목 위치를 조정해야 한다. 그림·수식·도형·병합 셀과 복잡한 결재 양식의 보존에는 한계가 있다.
