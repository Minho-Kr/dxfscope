[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# dxfscope — 无需 AutoCAD，即可打开、测量、比较 DXF 图纸并统计工程量

dxfscope 是一个单文件命令行工具，面向收到 DXF 图纸却没有 AutoCAD 的建筑/机电（MEP）工程师、施工方和创客。它用自带的解析器读取 ASCII DXF 文件（R12 及常见的 R2000 以上版本），可导出 SVG/PNG，生成可通过邮件发给任何人的完全离线 HTML 查看器，显示两个版本之间的变化，并输出工程量统计（takeoff）CSV，用于估算传感器、风口和电缆长度。

## 核心功能

1. **离线 HTML 查看器（`view`）** — 只有一个 `.html` 文件，无需联网或插件：鼠标滚轮缩放、拖动平移、图层复选框，以及可吸附到顶点的**两点测距工具**，以图纸单位显示距离、Δx/Δy 和角度。
2. **版本对比（`diff`）** — 比较 `rev_A.dxf` 与 `rev_B.dxf`：新增对象显示为**绿色**，删除为**红色**，未变为**灰色**，输出为 HTML（可切换显示）或 SVG，并按图层给出文字汇总。`--exit-code` 便于在脚本或 CI 中使用。
3. **工程量统计（`takeoff`）** — 生成 CSV：按块名和图层统计块（INSERT）数量，按图层统计直线/圆弧/多段线总长度（凸度圆弧精确计算），按直径统计圆的数量。`--nested` 会统计块内部内容，`--factor 0.001 --unit m` 可把毫米换算为米。

## 功能

- 自带 DXF 解析器（组码对、CRLF/LF、UTF-8 或 `$DWGCODEPAGE` 代码页——如韩文 ANSI_949、日文 ANSI_932、中文 ANSI_936——以及 `\U+XXXX` 转义）。
- 支持的对象：LINE、CIRCLE、ARC、ELLIPSE、LWPOLYLINE（含凸度）、POLYLINE/VERTEX、SPLINE（有理 B 样条求值）、TEXT、MTEXT（去除格式代码）、ATTRIB、POINT、BLOCK 的 INSERT（比例、旋转、MINSERT 阵列、嵌套）、DIMENSION（通过其标注块绘制）。
- 读取 TABLES 中的图层和 ACI 颜色（BYLAYER/BYBLOCK、真彩色 420），关闭或冻结的图层默认隐藏。
- 镜像对象（拉伸方向 0,0,-1）也能放在正确位置。
- `info`：显示版本、单位、图形范围、对象类型、块以及各图层的对象数量。
- `svg` / `png` 导出：支持 `--layers` 过滤、`--dark` 深色背景、PNG 宽度和线宽（使用纯 Rust 光栅化库 tiny-skia）。
- 跳过图纸空间对象；不支持的对象（如 HATCH）会列在 “Not drawn” 中。

## 安装

```sh
cargo build --release
# 可执行文件：target/release/dxfscope   （Windows 上为 dxfscope.exe）
```

## 用法

```sh
dxfscope info floor.dxf
dxfscope view floor.dxf -o floor.html          # 用任意浏览器打开 floor.html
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

说明与限制：不支持二进制 DXF 和 DWG（请另存为 ASCII DXF）。PNG 输出不绘制文字（请使用 `svg` 或 `view`）。不绘制填充图案、图像、三维实体和图纸空间布局。ACI 颜色 10–249 为近似值。对比按几何形状匹配对象，因此被移动的对象会显示为"删除 + 新增"。

## 许可证

可任选 [Apache License 2.0](LICENSE-APACHE) 或 [MIT License](LICENSE-MIT) 使用。
