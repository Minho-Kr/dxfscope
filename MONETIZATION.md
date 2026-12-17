# Monetization — dxfscope

## English

**Who pays:** building services / MEP engineers, estimators and subcontractors (HVAC, electrical, fire, BMS/controls integrators) who receive DXF drawings from architects and need to view, check revisions and count devices without buying a full CAD seat. Also makers and small fabrication shops.

**Model:** free CLI (this repo's features, binary releases) + paid **dxfscope Pro** one-time license (e.g. Gumroad or itch.io; Microsoft Store for a Windows GUI build). Optional company license for teams. Platform and payment fees must be checked on each store before pricing.

**Suggested price:** Pro personal one-time license around USD 29–49; team/company license around USD 149–299 per site. Adjust after talking to first users.

**Pro ideas:**
1. Desktop GUI (drag & drop DXF, viewer with annotations/markups saved back to a review PDF/HTML for site meetings).
2. Takeoff templates: map block names/layers to item codes and unit prices → priced BOM in Excel; per-room counts using closed room polylines.
3. Batch revision report: compare whole folders of drawing revisions and produce one change report (HTML/PDF) with per-sheet thumbnails; DWG import via a licensed converter.

**To do before launch (your steps):**
- [ ] Test with 10–20 real DXF files from your projects (R12, 2000, 2010, 2018; Korean text) and fix gaps.
- [ ] Decide the free vs. Pro split and write a short EULA for the paid build.
- [ ] Set up builds for Windows/macOS/Linux and code signing (Windows signing certificate cost must be checked).
- [ ] Create a store page (Gumroad/itch.io) with screenshots of the viewer, diff and takeoff CSV; check fees and tax handling.
- [ ] Record a 1-minute demo video (open DXF → measure → diff → takeoff).
- [ ] Share in building-services communities and ask 3–5 estimators for feedback before setting the final price.

## 한국어

**누가 돈을 내나요:** 건축사로부터 DXF 도면을 받아서 CAD 정품 없이 도면을 보고, 리비전을 확인하고, 장비 개수를 세야 하는 기계·전기·소방·자동제어(BMS) 설계자, 적산 담당자, 협력업체예요. 메이커와 소규모 제작 업체도 대상이에요.

**수익 모델:** 무료 CLI(이 저장소의 기능, 실행 파일 배포) + 유료 **dxfscope Pro** 1회 구매 라이선스(예: Gumroad, itch.io, Windows GUI 버전은 Microsoft Store). 팀용 회사 라이선스도 선택적으로 운영해요. 가격을 정하기 전에 각 스토어의 플랫폼·결제 수수료를 꼭 확인해 주세요.

**제안 가격:** Pro 개인 1회 라이선스 약 29–49 USD, 팀/회사 라이선스는 사업장당 약 149–299 USD. 초기 사용자와 이야기해 본 뒤 조정하세요.

**Pro 아이디어:**
1. 데스크톱 GUI(DXF 끌어다 놓기, 메모·마크업을 현장 회의용 검토 PDF/HTML로 저장하는 뷰어).
2. 수량 산출 템플릿: 블록 이름·레이어를 품목 코드와 단가에 연결해 엑셀 견적 BOM 생성, 닫힌 실(room) 폴리라인 기준 실별 개수 집계.
3. 일괄 리비전 보고서: 폴더 단위로 도면 리비전을 비교해 도면별 썸네일이 있는 변경 보고서(HTML/PDF) 하나로 만들기, 라이선스된 변환기를 통한 DWG 가져오기.

**출시 전 할 일 (직접 하실 일):**
- [ ] 실제 프로젝트 DXF 10–20개(R12, 2000, 2010, 2018, 한글 문자 포함)로 테스트하고 부족한 부분 고치기.
- [ ] 무료/Pro 기능 경계를 정하고 유료 버전용 간단한 EULA 작성하기.
- [ ] Windows/macOS/Linux 빌드와 코드 서명 준비하기(Windows 서명 인증서 비용은 확인 필요).
- [ ] 뷰어·비교·수량 산출 CSV 스크린샷을 넣은 스토어 페이지(Gumroad/itch.io) 만들기, 수수료와 세금 처리 확인하기.
- [ ] 1분 데모 영상 녹화하기(DXF 열기 → 측정 → 비교 → 수량 산출).
- [ ] 설비 분야 커뮤니티에 공유하고, 최종 가격을 정하기 전에 적산 담당자 3–5명에게 의견 받기.
