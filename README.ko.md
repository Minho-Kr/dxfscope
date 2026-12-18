[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# dxfscope — AutoCAD 없이 DXF 도면을 열고, 재고, 비교하고, 수량을 세요

dxfscope는 DXF 도면을 받지만 AutoCAD가 없는 건축·설비(MEP) 엔지니어, 시공사, 메이커를 위한 단일 실행 파일 CLI 도구예요. ASCII DXF 파일(R12 및 일반적인 R2000 이상)을 자체 파서로 읽고, SVG/PNG로 내보내고, 누구에게나 메일로 보낼 수 있는 완전 오프라인 HTML 뷰어를 만들어요. 또 두 리비전 사이에서 무엇이 바뀌었는지 보여 주고, 센서·디퓨저·케이블 물량 산출을 위한 수량 산출(takeoff) CSV도 만들어 드려요.

## 핵심 기능

1. **오프라인 HTML 뷰어 (`view`)** — 인터넷도 플러그인도 필요 없는 `.html` 파일 하나예요. 마우스 휠로 확대/축소, 드래그로 이동, 레이어 체크박스, 그리고 꼭짓점에 스냅되는 **두 점 거리 측정 도구**로 도면 단위의 거리, Δx/Δy, 각도를 보여 줘요.
2. **리비전 비교 (`diff`)** — `rev_A.dxf`와 `rev_B.dxf`를 비교해서 추가된 객체는 **초록색**, 삭제된 객체는 **빨간색**, 변경 없는 객체는 **회색**으로 HTML(토글 포함) 또는 SVG로 보여 주고, 레이어별 텍스트 요약도 출력해요. `--exit-code`를 쓰면 스크립트나 CI에서도 활용할 수 있어요.
3. **수량 산출 (`takeoff`)** — 블록 이름·레이어별 블록(INSERT) 개수, 레이어별 선/호/폴리라인 총길이(벌지 호 길이는 정확히 계산), 지름별 원 개수를 CSV로 만들어요. `--nested`로 블록 내부까지 세고, `--factor 0.001 --unit m`으로 mm를 m로 바꿀 수 있어요.

## 기능

- 자체 DXF 파서(그룹 코드 쌍, CRLF/LF, UTF-8 또는 `$DWGCODEPAGE` 코드 페이지 — 한국어 ANSI_949, 일본어 ANSI_932, 중국어 ANSI_936 등 — 와 `\U+XXXX` 이스케이프 지원).
- 객체: LINE, CIRCLE, ARC, ELLIPSE, LWPOLYLINE(벌지 포함), POLYLINE/VERTEX, SPLINE(유리 B-스플라인 계산), TEXT, MTEXT(서식 코드 제거), ATTRIB, POINT, BLOCK의 INSERT(축척, 회전, MINSERT 배열, 중첩), DIMENSION(치수 블록으로 그림).
- TABLES의 레이어와 ACI 색상(BYLAYER/BYBLOCK, 트루컬러 420)을 지원하고, 꺼지거나 동결된 레이어는 기본적으로 숨겨요.
- 대칭(돌출 방향 0,0,-1)된 객체도 올바른 위치에 그려요.
- `info`: 버전, 단위, 도면 범위, 객체 종류, 블록, 레이어별 객체 수를 보여 줘요.
- `svg` / `png` 내보내기: `--layers` 필터, `--dark` 배경, PNG 너비와 선 두께 지정(순수 Rust 래스터라이저 tiny-skia 사용).
- 도면 공간(paper space) 객체는 건너뛰고, 지원하지 않는 객체(예: HATCH)는 "Not drawn"에 표시해요.

## 설치

```sh
cargo build --release
# 실행 파일: target/release/dxfscope   (Windows에서는 dxfscope.exe)
```

## 사용법

```sh
dxfscope info floor.dxf
dxfscope view floor.dxf -o floor.html          # 아무 브라우저에서 floor.html을 여세요
dxfscope svg  floor.dxf --layers WALL,HVAC -o hvac.svg
dxfscope png  floor.dxf --width 3000 --dark -o floor.png
dxfscope diff rev_a.dxf rev_b.dxf -o changes.html
dxfscope takeoff floor.dxf --nested --factor 0.001 --unit m -o takeoff.csv
```

`dxfscope info tests/fixtures/floor_r12.dxf`:

```
Version:   AC1009 (R11/R12)
Units:     Millimeters ($INSUNITS=4)
Extents:   (0.000, 0.000) - (10000.000, 6000.000)   size 10000.000 x 6000.000 mm
Entities:  17 in model space (ARC 1, CIRCLE 3, INSERT 5, LINE 5, POINT 1, POLYLINE 1, TEXT 1)
Blocks:    2  DIFFUSER, SENSOR
Layers:    8
  NAME    COLOR  STATE    ENTITIES
  WALL        7  on              6
  HVAC        4  on              3
  ...
  HIDDEN      8  frozen          0
```

`dxfscope diff tests/fixtures/rev_a.dxf tests/fixtures/rev_b.dxf`:

```
LAYER  unchanged  removed  added
HVAC           1        1      2  *
TEXT           0        1      1  *
WALL           4        0      1  *
TOTAL          5        2      4
wrote rev_a_vs_rev_b.html (14487 bytes)
```

`dxfscope takeoff tests/fixtures/floor_r12.dxf --nested --factor 0.001 --unit m`:

```
type,layer,item,count,length,unit
BLOCK,CTRL,SENSOR,2,,
BLOCK,HVAC,DIFFUSER,3,,
LENGTH,CABLE,POLYLINE,1,9.142,m
LENGTH,WALL,LINE,5,38,m
LENGTH_TOTAL,WALL,ALL,6,39.571,m
CIRCLE,PIPE,D=0.2,2,,m
...
```

참고 및 제한: 바이너리 DXF와 DWG는 지원하지 않아요(ASCII DXF로 저장해 주세요). PNG 출력에는 문자가 그려지지 않아요(`svg`나 `view`를 써 주세요). 해치, 이미지, 3D 솔리드, 도면 공간 레이아웃은 그리지 않아요. ACI 색상 10–249는 근사값이에요. 비교는 형상 기준으로 객체를 맞추기 때문에, 이동한 객체는 삭제 + 추가로 표시돼요.

## 라이선스

[Apache License 2.0](LICENSE-APACHE)과 [MIT 라이선스](LICENSE-MIT) 중 원하는 쪽을 골라 쓸 수 있어요.
