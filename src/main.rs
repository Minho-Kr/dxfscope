use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use dxfscope::{diff, dxf, geom, render, takeoff, viewer};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "dxfscope", version, about = "View, convert, compare and take off quantities from DXF drawings")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show version, units, extents, layers (with entity counts) and blocks
    Info { file: PathBuf },
    /// Export to SVG
    Svg {
        file: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Comma-separated layer names to include
        #[arg(long, value_delimiter = ',')]
        layers: Option<Vec<String>>,
        /// Dark background (CAD style)
        #[arg(long)]
        dark: bool,
        /// Also draw layers that are off or frozen
        #[arg(long)]
        all: bool,
    },
    /// Rasterize to PNG (text is not drawn; use svg/view for text)
    Png {
        file: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long, value_delimiter = ',')]
        layers: Option<Vec<String>>,
        /// Image width in pixels
        #[arg(long, default_value_t = 2000)]
        width: u32,
        /// Stroke width in pixels
        #[arg(long, default_value_t = 1.0)]
        line_width: f32,
        #[arg(long)]
        dark: bool,
        #[arg(long)]
        all: bool,
    },
    /// Write a self-contained offline HTML viewer (pan/zoom, layer toggles, measuring)
    View {
        file: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long, value_delimiter = ',')]
        layers: Option<Vec<String>>,
    },
    /// Compare two revisions: added = green, removed = red, unchanged = grey
    Diff {
        old: PathBuf,
        new: PathBuf,
        /// Output .html (default) or .svg
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Coordinate tolerance for treating entities as identical
        #[arg(long, default_value_t = 1e-6)]
        tol: f64,
        /// Exit with status 1 when the drawings differ
        #[arg(long)]
        exit_code: bool,
    },
    /// Quantity takeoff CSV: blocks by name/layer, lengths per layer, circles by diameter
    Takeoff {
        file: PathBuf,
        /// Output CSV (default: stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Also count blocks and geometry nested inside blocks
        #[arg(long)]
        nested: bool,
        /// Multiply lengths and diameters by this factor (e.g. 0.001 for mm -> m)
        #[arg(long, default_value_t = 1.0)]
        factor: f64,
        /// Unit label for the CSV (default: drawing units)
        #[arg(long)]
        unit: Option<String>,
        #[arg(long, value_delimiter = ',')]
        layers: Option<Vec<String>>,
    },
}

/// Print to stdout without panicking when the reader goes away (e.g. `| head`).
macro_rules! outln { ($($t:tt)*) => {{ use std::io::Write; let _ = writeln!(std::io::stdout(), $($t)*); }} }
macro_rules! out { ($($t:tt)*) => {{ use std::io::Write; let _ = write!(std::io::stdout(), $($t)*); }} }

fn load(p: &Path) -> Result<dxf::Drawing> {
    let raw = std::fs::read(p).with_context(|| format!("cannot read {}", p.display()))?;
    dxf::parse_bytes(&raw).with_context(|| format!("cannot parse {}", p.display()))
}

fn out_path(o: Option<PathBuf>, input: &Path, ext: &str) -> PathBuf {
    o.unwrap_or_else(|| input.with_extension(ext))
}

fn write(p: &Path, data: &[u8]) -> Result<()> {
    std::fs::write(p, data).with_context(|| format!("cannot write {}", p.display()))?;
    eprintln!("wrote {} ({} bytes)", p.display(), data.len());
    Ok(())
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::Info { file } => info(&file),
        Cmd::Svg { file, output, layers, dark, all } => {
            let d = load(&file)?;
            let shapes = prepare(&d, layers.as_deref(), all);
            let groups = dxfscope::layer_groups(&d, &shapes, true);
            write(&out_path(output, &file, "svg"), render::svg_document(&shapes, &groups, dark).as_bytes())
        }
        Cmd::Png { file, output, layers, width, line_width, dark, all } => {
            let d = load(&file)?;
            let shapes = prepare(&d, layers.as_deref(), all);
            write(&out_path(output, &file, "png"), &render::png(&shapes, width, line_width, dark)?)
        }
        Cmd::View { file, output, layers } => {
            let d = load(&file)?;
            let shapes = dxfscope::filter_layers(geom::flatten(&d), layers.as_deref());
            let groups = dxfscope::layer_groups(&d, &shapes, true);
            let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let html = viewer::html(&shapes, &groups, &viewer::ViewerOpts { title: &name, units: d.units_abbr(), extra_html: String::new(), panel_title: "Layers" });
            write(&out_path(output, &file, "html"), html.as_bytes())
        }
        Cmd::Diff { old, new, output, tol, exit_code } => {
            let (a, b) = (load(&old)?, load(&new)?);
            let res = diff::diff(&a, &b, tol);
            let summary = diff::summary_text(&res);
            out!("{}", summary);
            let shapes = diff::diff_shapes(&a, &b, &res);
            let t = res.totals();
            let groups: Vec<render::Group> = [diff::Status::Unchanged, diff::Status::Removed, diff::Status::Added]
                .iter()
                .enumerate()
                .map(|(i, s)| render::Group { id: format!("S{}", i), name: s.name().into(), swatch: dxfscope::swatch(s.color()), count: t[i], visible: true })
                .collect();
            let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let out = output.unwrap_or_else(|| PathBuf::from(format!("{}_vs_{}.html", stem(&old), stem(&new))));
            let is_svg = out.extension().map(|e| e.eq_ignore_ascii_case("svg")).unwrap_or(false);
            let data = if is_svg {
                render::svg_document(&shapes, &groups, false)
            } else {
                let title = format!("{} → {}", stem(&old), stem(&new));
                let extra = format!("<h2>Changes per layer</h2><pre>{}</pre>", render::xml_escape(&summary));
                viewer::html(&shapes, &groups, &viewer::ViewerOpts { title: &title, units: b.units_abbr(), extra_html: extra, panel_title: "Show" })
            };
            write(&out, data.as_bytes())?;
            if exit_code && res.has_changes() {
                std::process::exit(1);
            }
            Ok(())
        }
        Cmd::Takeoff { file, output, nested, factor, unit, layers } => {
            let d = load(&file)?;
            let t = takeoff::takeoff(&d, &takeoff::Opts { nested, layers: layers.as_deref() });
            let unit = unit.unwrap_or_else(|| d.units_abbr().to_string());
            let csv = takeoff::to_csv(&t, factor, &unit);
            let inserts: usize = t.blocks.values().sum();
            let total_len: f64 = t.lengths.values().map(|v| v.1).sum::<f64>() * factor;
            let circles: usize = t.circles.values().sum();
            eprintln!(
                "takeoff: {} block types ({} inserts), total length {:.3} {}, {} circles",
                t.blocks.len(),
                inserts,
                total_len,
                unit,
                circles
            );
            match output {
                Some(p) => write(&p, csv.as_bytes()),
                None => {
                    out!("{}", csv);
                    Ok(())
                }
            }
        }
    }
}

fn prepare(d: &dxf::Drawing, layers: Option<&[String]>, all: bool) -> Vec<geom::Shape> {
    let shapes = dxfscope::filter_layers(geom::flatten(d), layers);
    if all {
        shapes
    } else {
        dxfscope::visible_only(d, shapes)
    }
}

fn info(file: &Path) -> Result<()> {
    let d = load(file)?;
    let shapes = geom::flatten(&d);
    let b = geom::bounds(&shapes);
    outln!("File:      {}", file.display());
    outln!("Version:   {} ({})", if d.version.is_empty() { "-" } else { &d.version }, d.version_name());
    outln!("Units:     {} ($INSUNITS={})", d.units_name(), d.insunits);
    if b.is_empty() {
        outln!("Extents:   (empty drawing)");
    } else {
        outln!(
            "Extents:   ({:.3}, {:.3}) - ({:.3}, {:.3})   size {:.3} x {:.3} {}",
            b.min.x,
            b.min.y,
            b.max.x,
            b.max.y,
            b.width(),
            b.height(),
            d.units_abbr()
        );
    }
    let mut types: BTreeMap<&str, usize> = BTreeMap::new();
    let mut per_layer: BTreeMap<String, usize> = BTreeMap::new();
    for e in &d.entities {
        *types.entry(e.kind.type_name()).or_default() += 1;
        *per_layer.entry(e.layer.to_uppercase()).or_default() += 1;
    }
    let tl: Vec<String> = types.iter().map(|(k, v)| format!("{} {}", k, v)).collect();
    outln!("Entities:  {} in model space ({})", d.entities.len(), tl.join(", "));
    if !d.skipped.is_empty() {
        let sk: Vec<String> = d.skipped.iter().map(|(k, v)| format!("{} {}", k, v)).collect();
        outln!("Not drawn: {}", sk.join(", "));
    }
    let mut blocks: Vec<&str> = d.blocks.values().filter(|b| !b.name.starts_with('*')).map(|b| b.name.as_str()).collect();
    blocks.sort_unstable();
    outln!("Blocks:    {}{}{}", blocks.len(), if blocks.is_empty() { "" } else { "  " }, blocks.join(", "));
    outln!("Layers:    {}", d.layers.len());
    let w = d.layers.iter().map(|l| l.name.chars().count()).max().unwrap_or(4).max(5);
    outln!("  {:<w$}  {:>5}  {:<7}  {:>8}", "NAME", "COLOR", "STATE", "ENTITIES", w = w);
    for l in &d.layers {
        let state = if l.frozen { "frozen" } else if l.off { "off" } else { "on" };
        outln!("  {:<w$}  {:>5}  {:<7}  {:>8}", l.name, l.color, state, per_layer.get(&l.name.to_uppercase()).copied().unwrap_or(0), w = w);
    }
    Ok(())
}
