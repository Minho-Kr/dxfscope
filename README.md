[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# dxfscope — open, measure, compare and count DXF drawings without AutoCAD

dxfscope is a single-binary command-line tool for building/MEP engineers, contractors and makers who receive DXF drawings but don't own AutoCAD. It reads ASCII DXF files itself (R12 and common R2000+ files), exports SVG/PNG, writes a fully offline HTML viewer you can email to anyone, shows what changed between two revisions, and produces a quantity takeoff CSV for estimating sensors, diffusers and cable runs.

## Killer features

1. **Offline HTML viewer (`view`)** — one self-contained `.html` file (no internet, no plugins): mouse-wheel zoom, drag to pan, layer checkboxes, and a **two-point measuring tool** that snaps to vertices and shows distance, Δx/Δy and angle in drawing units.
2. **Revision diff (`diff`)** — compare `rev_A.dxf` with `rev_B.dxf`: added entities in **green**, removed in **red**, unchanged in **grey**, as HTML (with toggles) or SVG, plus a per-layer text summary. `--exit-code` makes it usable in scripts/CI.
3. **Quantity takeoff (`takeoff`)** — CSV with block (INSERT) counts by block name and layer, total line/arc/polyline length per layer (bulges measured exactly), and circle counts by diameter. `--nested` counts inside blocks too; `--factor 0.001 --unit m` converts mm to m.

## Features

- Own DXF parser (group-code pairs, CRLF/LF, UTF-8 or `$DWGCODEPAGE` code pages such as ANSI_949 Korean, ANSI_932 Japanese, ANSI_936 Chinese, plus `\U+XXXX` escapes).
- Entities: LINE, CIRCLE, ARC, ELLIPSE, LWPOLYLINE (with bulges), POLYLINE/VERTEX, SPLINE (rational B-spline evaluation), TEXT, MTEXT (formatting codes stripped), ATTRIB, POINT, INSERT of BLOCKs (scale, rotation, MINSERT arrays, nesting), DIMENSION (drawn via its block).
- Layers from TABLES with ACI colours (BYLAYER/BYBLOCK, true colour 420), off/frozen layers hidden by default.
- Mirrored entities (extrusion 0,0,-1) placed correctly.
- `info`: version, units, extents, entity types, blocks, layer table with entity counts.
- `svg` / `png` export with `--layers` filter, `--dark` background, PNG width and line width (pure-Rust rasterizer, tiny-skia).
- Paper-space entities are skipped; unsupported entities (e.g. HATCH) are listed under "Not drawn".

## Install

```sh
cargo build --release
# binary: target/release/dxfscope   (dxfscope.exe on Windows)
```

## Usage

```sh
dxfscope info floor.dxf
dxfscope view floor.dxf -o floor.html          # open floor.html in any browser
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

Notes and limits: binary DXF and DWG are not supported (save as ASCII DXF). PNG output does not draw text (use `svg` or `view`). Hatches, images, 3D solids and paper-space layouts are not drawn. ACI colours 10–249 are close approximations. The diff matches entities by geometry, so a moved entity shows as removed + added.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option. Unless you explicitly state otherwise, any contribution you submit for inclusion in this project, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
