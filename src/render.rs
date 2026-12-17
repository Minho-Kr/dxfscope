//! SVG and PNG output.

use crate::geom::{Bounds, Geo, Shape};
use anyhow::{anyhow, Result};

pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Number formatter with precision suited to the drawing size.
pub struct Fmt {
    prec: usize,
}

impl Fmt {
    pub fn for_bounds(b: &Bounds) -> Fmt {
        let size = b.width().max(b.height()).max(1e-9);
        let prec = (5.0 - size.log10().floor()).clamp(0.0, 8.0) as usize;
        Fmt { prec }
    }
    pub fn n(&self, v: f64) -> String {
        let s = format!("{:.*}", self.prec, v);
        let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
        if s == "-0" {
            "0".into()
        } else {
            s
        }
    }
}

/// A named group of shapes (a layer, or a diff status), in drawing order.
pub struct Group {
    pub id: String,
    pub name: String,
    pub swatch: String,
    pub count: usize,
    pub visible: bool,
}

/// SVG body elements (no outer <svg>) for shapes, grouped by `groups`.
/// Y is negated so the drawing appears upright in SVG coordinates.
pub fn svg_groups(shapes: &[Shape], groups: &[Group], b: &Bounds) -> String {
    let f = Fmt::for_bounds(b);
    let dot_r = f.n(b.width().max(b.height()) * 0.002);
    let mut out = String::new();
    for g in groups {
        out.push_str(&format!(
            "<g id=\"{}\" data-name=\"{}\"{}>\n",
            g.id,
            xml_escape(&g.name),
            if g.visible { "" } else { " style=\"display:none\"" }
        ));
        for s in shapes.iter().filter(|s| s.layer == g.name) {
            let col = s.color.css();
            match &s.geo {
                Geo::Poly { pts, closed } => {
                    let pts: Vec<String> = pts.iter().map(|p| format!("{},{}", f.n(p.x), f.n(-p.y))).collect();
                    let tag = if *closed { "polygon" } else { "polyline" };
                    out.push_str(&format!("<{} points=\"{}\" stroke=\"{}\"/>\n", tag, pts.join(" "), col));
                }
                Geo::Dot(p) => out.push_str(&format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>\n", f.n(p.x), f.n(-p.y), dot_r, col)),
                Geo::Text { pos, height, rot, text, halign, valign } => {
                    let anchor = ["start", "middle", "end"][(*halign).clamp(0, 2) as usize];
                    let base = match valign {
                        3 => " dominant-baseline=\"hanging\"",
                        2 => " dominant-baseline=\"central\"",
                        _ => "",
                    };
                    let (x, y) = (f.n(pos.x), f.n(-pos.y));
                    let tr = if rot.abs() > 1e-9 { format!(" transform=\"rotate({} {} {})\"", f.n(-rot), x, y) } else { String::new() };
                    out.push_str(&format!(
                        "<text x=\"{}\" y=\"{}\" font-size=\"{}\" text-anchor=\"{}\"{}{} fill=\"{}\">{}</text>\n",
                        x,
                        y,
                        f.n(*height * 1.4),
                        anchor,
                        base,
                        tr,
                        col,
                        xml_escape(text)
                    ));
                }
            }
        }
        out.push_str("</g>\n");
    }
    out
}

pub const SVG_STYLE: &str = "polyline,polygon{fill:none;stroke-width:1;vector-effect:non-scaling-stroke;stroke-linejoin:round}text{font-family:Arial,Helvetica,sans-serif;white-space:pre}";

pub fn view_box(b: &Bounds) -> String {
    let f = Fmt::for_bounds(b);
    format!("{} {} {} {}", f.n(b.min.x), f.n(-b.max.y), f.n(b.width()), f.n(b.height()))
}

/// A standalone SVG document.
pub fn svg_document(shapes: &[Shape], groups: &[Group], dark: bool) -> String {
    let b = crate::geom::bounds(shapes).padded();
    let (bg, fg) = if dark { ("#1e1e1e", "#ffffff") } else { ("#ffffff", "#000000") };
    let shapes: Vec<Shape> = if dark {
        shapes.to_vec()
    } else {
        // darken colours that would vanish on white
        shapes
            .iter()
            .map(|s| {
                let mut s = s.clone();
                if let crate::geom::Col::Rgb(..) = s.color {
                    let (r, g, bb) = s.color.resolve(false);
                    s.color = crate::geom::Col::Rgb(r, g, bb);
                }
                s
            })
            .collect()
    };
    let w = 1000.0;
    let h = (w * b.height() / b.width()).clamp(50.0, 4000.0);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" viewBox=\"{}\" style=\"background:{};color:{}\">\n<style>{}</style>\n{}</svg>\n",
        w,
        h,
        view_box(&b),
        bg,
        fg,
        SVG_STYLE,
        svg_groups(&shapes, groups, &b)
    )
}

/// Rasterize shapes into a PNG (text is not rendered).
pub fn png(shapes: &[Shape], width: u32, line_width: f32, dark: bool) -> Result<Vec<u8>> {
    use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
    let b = crate::geom::bounds(shapes).padded();
    let width = width.clamp(16, 16384);
    let s = width as f64 / b.width();
    let height = ((b.height() * s).ceil() as u32).clamp(16, 16384);
    let mut pm = Pixmap::new(width, height).ok_or_else(|| anyhow!("cannot allocate {}x{} image", width, height))?;
    pm.fill(if dark { Color::from_rgba8(30, 30, 30, 255) } else { Color::WHITE });
    let tx = |p: &crate::dxf::P| ((p.x - b.min.x) * s) as f32;
    let ty = |p: &crate::dxf::P| ((b.max.y - p.y) * s) as f32;
    let stroke = Stroke { width: line_width, line_join: tiny_skia::LineJoin::Round, ..Stroke::default() };
    for sh in shapes {
        let (r, g, bl) = sh.color.resolve(dark);
        let mut paint = Paint::default();
        paint.set_color_rgba8(r, g, bl, 255);
        paint.anti_alias = true;
        match &sh.geo {
            Geo::Poly { pts, closed } if pts.len() >= 2 => {
                let mut pb = PathBuilder::new();
                pb.move_to(tx(&pts[0]), ty(&pts[0]));
                for p in &pts[1..] {
                    pb.line_to(tx(p), ty(p));
                }
                if *closed {
                    pb.close();
                }
                if let Some(path) = pb.finish() {
                    pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                }
            }
            Geo::Dot(p) => {
                if let Some(path) = PathBuilder::from_circle(tx(p), ty(p), (line_width * 1.5).max(1.5)) {
                    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
                }
            }
            _ => {}
        }
    }
    pm.encode_png().map_err(|e| anyhow!("PNG encoding failed: {}", e))
}
