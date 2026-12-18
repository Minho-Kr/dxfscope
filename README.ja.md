[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# dxfscope — AutoCAD なしで DXF 図面を開き、測り、比較し、数量を拾う

dxfscope は、DXF 図面を受け取るものの AutoCAD を持っていない建築・設備（MEP）エンジニア、施工会社、メイカー向けの単一バイナリ CLI ツールです。ASCII DXF（R12 および一般的な R2000 以降）を独自パーサーで読み込み、SVG/PNG に書き出し、誰にでもメールで送れる完全オフラインの HTML ビューアを生成します。さらに 2 つの改訂版の差分を表示し、センサー・吹出口・ケーブル長の積算に使える数量拾い（takeoff）CSV を作成します。

## 主な機能

1. **オフライン HTML ビューア（`view`）** — インターネットもプラグインも不要な `.html` ファイル 1 つ。マウスホイールでズーム、ドラッグでパン、レイヤーのチェックボックス、そして頂点にスナップする **2 点間測定ツール**で、図面単位の距離・Δx/Δy・角度を表示します。
2. **改訂差分（`diff`）** — `rev_A.dxf` と `rev_B.dxf` を比較し、追加は**緑**、削除は**赤**、変更なしは**グレー**で HTML（切り替え付き）または SVG に出力し、レイヤーごとのテキスト要約も表示します。`--exit-code` でスクリプトや CI でも使えます。
3. **数量拾い（`takeoff`）** — ブロック名・レイヤー別のブロック（INSERT）個数、レイヤー別の線・円弧・ポリライン総延長（バルジ円弧は正確に計算）、直径別の円の個数を CSV に出力します。`--nested` でブロック内部も集計し、`--factor 0.001 --unit m` で mm を m に換算できます。

## 機能一覧

- 独自 DXF パーサー（グループコードの組、CRLF/LF、UTF-8 または `$DWGCODEPAGE` のコードページ — 韓国語 ANSI_949、日本語 ANSI_932、中国語 ANSI_936 など — と `\U+XXXX` エスケープに対応）。
- エンティティ：LINE、CIRCLE、ARC、ELLIPSE、LWPOLYLINE（バルジ付き）、POLYLINE/VERTEX、SPLINE（有理 B スプラインを評価）、TEXT、MTEXT（書式コードを除去）、ATTRIB、POINT、BLOCK の INSERT（尺度・回転・MINSERT 配列・入れ子）、DIMENSION（寸法ブロックで描画）。
- TABLES のレイヤーと ACI 色（BYLAYER/BYBLOCK、トゥルーカラー 420）。非表示・フリーズのレイヤーは既定で隠します。
- 鏡像（押し出し方向 0,0,-1）のエンティティも正しい位置に描画します。
- `info`：バージョン、単位、図面範囲、エンティティ種別、ブロック、レイヤー別エンティティ数を表示。
- `svg` / `png` 書き出し：`--layers` フィルター、`--dark` 背景、PNG の幅と線幅を指定可能（純 Rust のラスタライザー tiny-skia を使用）。
- ペーパー空間のエンティティはスキップし、未対応のエンティティ（例：HATCH）は「Not drawn」に表示します。

## インストール

```sh
cargo build --release
# 実行ファイル: target/release/dxfscope   （Windows では dxfscope.exe）
```

## 使い方

```sh
dxfscope info floor.dxf
dxfscope view floor.dxf -o floor.html          # floor.html を任意のブラウザで開きます
dxfscope svg  floor.dxf --layers WALL,HVAC -o hvac.svg
dxfscope png  floor.dxf --width 3000 --dark -o floor.png
dxfscope diff rev_a.dxf rev_b.dxf -o changes.html
dxfscope takeoff floor.dxf --nested --factor 0.001 --unit m -o takeoff.csv
```

`dxfscope info tests/fixtures/floor_r12.dxf`：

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

`dxfscope diff tests/fixtures/rev_a.dxf tests/fixtures/rev_b.dxf`：

```
LAYER  unchanged  removed  added
HVAC           1        1      2  *
TEXT           0        1      1  *
WALL           4        0      1  *
TOTAL          5        2      4
wrote rev_a_vs_rev_b.html (14487 bytes)
```

`dxfscope takeoff tests/fixtures/floor_r12.dxf --nested --factor 0.001 --unit m`：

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

注意と制限：バイナリ DXF と DWG には対応していません（ASCII DXF で保存してください）。PNG 出力では文字を描画しません（`svg` または `view` をお使いください）。ハッチ、画像、3D ソリッド、ペーパー空間レイアウトは描画しません。ACI 色 10–249 は近似値です。差分は形状でエンティティを照合するため、移動したエンティティは削除 + 追加として表示されます。

## ライセンス

[Apache License 2.0](LICENSE-APACHE) または [MIT License](LICENSE-MIT) のいずれかを選んで利用できます。
