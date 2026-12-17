//! Transforms, colours and flattening of entities into drawable shapes.

use crate::dxf::{Drawing, Entity, Kind, P};
use std::f64::consts::TAU;

/// 2D affine transform: x' = a x + c y + e, y' = b x + d y + f.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Affine {
    pub const IDENTITY: Affine = Affine { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };
    pub const FLIP_X: Affine = Affine { a: -1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };
    pub fn translate(x: f64, y: f64) -> Affine {
        Affine { e: x, f: y, ..Self::IDENTITY }
    }
    pub fn scale(sx: f64, sy: f64) -> Affine {
        Affine { a: sx, d: sy, ..Self::IDENTITY }
    }
    pub fn rotate_deg(deg: f64) -> Affine {
        let (s, c) = deg.to_radians().sin_cos();
        Affine { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }
    }
    /// `self * o`: apply `o` first, then `self`.
    pub fn then(self, o: Affine) -> Affine {
        Affine {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            e: self.a * o.e + self.c * o.f + self.e,
            f: self.b * o.e + self.d * o.f + self.f,
        }
    }
    pub fn apply(&self, p: P) -> P {
        P::new(self.a * p.x + self.c * p.y + self.e, self.b * p.x + self.d * p.y + self.f)
    }
    pub fn apply_vec(&self, x: f64, y: f64) -> P {
        P::new(self.a * x + self.c * y, self.b * x + self.d * y)
    }
    pub fn det(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }
    /// Uniform scale factor if this transform is a similarity (rotation/mirror + uniform scale).
    pub fn similarity_scale(&self) -> Option<f64> {
        let sx = (self.a * self.a + self.b * self.b).sqrt();
        let sy = (self.c * self.c + self.d * self.d).sqrt();
        let ortho = (self.a * self.c + self.b * self.d).abs();
        if (sx - sy).abs() <= 1e-9 * sx.max(1.0) && ortho <= 1e-9 * sx.max(1.0) {
            Some(sx)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Col {
    Rgb(u8, u8, u8),
    /// ACI 7: black on light backgrounds, white on dark ones.
    Fg,
}

impl Col {
    pub fn css(&self) -> String {
        match self {
            Col::Rgb(r, g, b) => format!("#{:02x}{:02x}{:02x}", r, g, b),
            Col::Fg => "currentColor".into(),
        }
    }
    /// Concrete colour for a background; very light colours are darkened on white.
    pub fn resolve(&self, dark_bg: bool) -> (u8, u8, u8) {
        match *self {
            Col::Fg => {
                if dark_bg {
                    (255, 255, 255)
                } else {
                    (0, 0, 0)
                }
            }
            Col::Rgb(r, g, b) => {
                let lum = 0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64;
                if !dark_bg && lum > 200.0 {
                    let k = 0.6;
                    ((r as f64 * k) as u8, (g as f64 * k) as u8, (b as f64 * k) as u8)
                } else {
                    (r, g, b)
                }
            }
        }
    }
}

/// AutoCAD Colour Index -> colour. 10..249 are approximated from the hue/shade pattern.
pub fn aci(n: i32) -> Col {
    let rgb = |r, g, b| Col::Rgb(r, g, b);
    match n {
        1 => rgb(255, 0, 0),
        2 => rgb(255, 255, 0),
        3 => rgb(0, 255, 0),
        4 => rgb(0, 255, 255),
        5 => rgb(0, 0, 255),
        6 => rgb(255, 0, 255),
        8 => rgb(128, 128, 128),
        9 => rgb(192, 192, 192),
        250..=255 => {
            let v = [51u8, 91, 132, 173, 214, 255][(n - 250) as usize];
            rgb(v, v, v)
        }
        10..=249 => {
            let i = n - 10;
            let hue = (i / 10) as f64 * 15.0;
            let k = (i % 10) as usize;
            let v = [1.0, 1.0, 0.65, 0.65, 0.5, 0.5, 0.3, 0.3, 0.15, 0.15][k];
            let s = if k.is_multiple_of(2) { 1.0 } else { 0.5 };
            let (r, g, b) = hsv(hue, s, v);
            rgb(r, g, b)
        }
        _ => Col::Fg,
    }
}

fn hsv(h: f64, s: f64, v: f64) -> (u8, u8, u8) {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let f = |u: f64| ((u + m) * 255.0).round() as u8;
    (f(r), f(g), f(b))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Geo {
    Poly { pts: Vec<P>, closed: bool },
    Text { pos: P, height: f64, rot: f64, text: String, halign: i32, valign: i32 },
    Dot(P),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Layer name (or a diff status when rendering a comparison).
    pub layer: String,
    pub color: Col,
    pub geo: Geo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: P,
    pub max: P,
}

impl Bounds {
    pub fn empty() -> Bounds {
        Bounds { min: P::new(f64::INFINITY, f64::INFINITY), max: P::new(f64::NEG_INFINITY, f64::NEG_INFINITY) }
    }
    pub fn add(&mut self, p: P) {
        if p.x.is_finite() && p.y.is_finite() {
            self.min.x = self.min.x.min(p.x);
            self.min.y = self.min.y.min(p.y);
            self.max.x = self.max.x.max(p.x);
            self.max.y = self.max.y.max(p.y);
        }
    }
    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x
    }
    pub fn width(&self) -> f64 {
        self.max.x - self.min.x
    }
    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }
    /// Non-degenerate bounds for rendering (adds a margin; never zero-sized).
    pub fn padded(&self) -> Bounds {
        if self.is_empty() {
            return Bounds { min: P::new(0.0, 0.0), max: P::new(1.0, 1.0) };
        }
        let size = self.width().max(self.height()).max(1e-9);
        let m = size * 0.03;
        Bounds { min: P::new(self.min.x - m, self.min.y - m), max: P::new(self.max.x + m, self.max.y + m) }
    }
}

pub fn bounds(shapes: &[Shape]) -> Bounds {
    let mut b = Bounds::empty();
    for s in shapes {
        match &s.geo {
            Geo::Poly { pts, .. } => pts.iter().for_each(|p| b.add(*p)),
            Geo::Text { pos, .. } | Geo::Dot(pos) => b.add(*pos),
        }
    }
    b
}

/// Points of a circular arc (radians, sweep may be negative).
pub fn arc_points(c: P, r: f64, a0: f64, sweep: f64) -> Vec<P> {
    let n = ((sweep.abs() / TAU) * 96.0).ceil().max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let t = a0 + sweep * i as f64 / n as f64;
            P::new(c.x + r * t.cos(), c.y + r * t.sin())
        })
        .collect()
}

/// Centre, radius, start angle and sweep (radians) of a bulged polyline segment.
pub fn bulge_arc(p1: P, p2: P, bulge: f64) -> (P, f64, f64, f64) {
    let theta = 4.0 * bulge.atan();
    let chord = p1.dist(p2);
    let r = chord / (2.0 * (theta / 2.0).sin()).abs();
    let mid = P::new((p1.x + p2.x) / 2.0, (p1.y + p2.y) / 2.0);
    let s = chord * (1.0 - bulge * bulge) / (4.0 * bulge);
    let (dx, dy) = ((p2.x - p1.x) / chord, (p2.y - p1.y) / chord);
    let c = P::new(mid.x - dy * s, mid.y + dx * s);
    let a0 = (p1.y - c.y).atan2(p1.x - c.x);
    (c, r, a0, theta)
}

/// Flatten a polyline with bulges into points in its own coordinates.
pub fn polyline_points(verts: &[(P, f64)], closed: bool) -> Vec<P> {
    let mut pts = Vec::new();
    let n = verts.len();
    let segs = if closed { n } else { n.saturating_sub(1) };
    if n > 0 {
        pts.push(verts[0].0);
    }
    for i in 0..segs {
        let (p1, b) = verts[i];
        let p2 = verts[(i + 1) % n].0;
        if b.abs() > 1e-12 && p1.dist(p2) > 0.0 {
            let (c, r, a0, sw) = bulge_arc(p1, p2, b);
            let mut arc = arc_points(c, r, a0, sw);
            arc.remove(0);
            arc.pop();
            pts.extend(arc);
        }
        pts.push(p2);
    }
    if closed && pts.len() > 1 {
        pts.pop();
    }
    pts
}

/// Evaluate a (rational) B-spline; falls back to fit points or the control polygon.
pub fn spline_points(degree: usize, knots: &[f64], ctrl: &[P], weights: &[f64], fit: &[P]) -> Vec<P> {
    let n = ctrl.len();
    let p = degree;
    if n > p && knots.len() == n + p + 1 {
        let hom: Vec<[f64; 3]> = ctrl
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let w = weights.get(i).copied().filter(|w| *w > 0.0).unwrap_or(1.0);
                [c.x * w, c.y * w, w]
            })
            .collect();
        let (t0, t1) = (knots[p], knots[n]);
        let samples = (n * 10).max(32);
        let mut out = Vec::with_capacity(samples + 1);
        for s in 0..=samples {
            let t = t0 + (t1 - t0) * s as f64 / samples as f64;
            let mut k = p;
            while k < n - 1 && knots[k + 1] <= t {
                k += 1;
            }
            let mut d: Vec<[f64; 3]> = (0..=p).map(|j| hom[j + k - p]).collect();
            for r in 1..=p {
                for j in (r..=p).rev() {
                    let i = j + k - p;
                    let den = knots[i + p - r + 1] - knots[i];
                    let al = if den.abs() < 1e-15 { 0.0 } else { (t - knots[i]) / den };
                    let prev = d[j - 1];
                    for (q, v) in d[j].iter_mut().enumerate() {
                        *v = (1.0 - al) * prev[q] + al * *v;
                    }
                }
            }
            let w = if d[p][2].abs() < 1e-15 { 1.0 } else { d[p][2] };
            out.push(P::new(d[p][0] / w, d[p][1] / w));
        }
        out
    } else if fit.len() >= 2 {
        fit.to_vec()
    } else {
        ctrl.to_vec()
    }
}

/// Local (untransformed) outline points of a curve-like entity, if it has one.
pub fn local_points(kind: &Kind) -> Option<(Vec<P>, bool)> {
    Some(match kind {
        Kind::Line { a, b } => (vec![*a, *b], false),
        Kind::Circle { c, r } => {
            let mut pts = arc_points(*c, *r, 0.0, TAU);
            pts.pop();
            (pts, true)
        }
        Kind::Arc { c, r, start, end } => {
            let mut sw = (end - start).to_radians();
            if sw <= 0.0 {
                sw += TAU;
            }
            (arc_points(*c, *r, start.to_radians(), sw), false)
        }
        Kind::Ellipse { c, major, ratio, start, end } => {
            let mut sw = end - start;
            if sw <= 0.0 {
                sw += TAU;
            }
            let full = (sw - TAU).abs() < 1e-9;
            let n = ((sw / TAU) * 96.0).ceil().max(4.0) as usize;
            let minor = P::new(-major.y * ratio, major.x * ratio);
            let mut pts: Vec<P> = (0..=n)
                .map(|i| {
                    let t = start + sw * i as f64 / n as f64;
                    P::new(c.x + major.x * t.cos() + minor.x * t.sin(), c.y + major.y * t.cos() + minor.y * t.sin())
                })
                .collect();
            if full {
                pts.pop();
            }
            (pts, full)
        }
        Kind::Polyline { verts, closed } => (polyline_points(verts, *closed), *closed),
        Kind::Spline { degree, knots, ctrl, weights, fit, closed } => (spline_points(*degree, knots, ctrl, weights, fit), *closed),
        _ => return None,
    })
}

/// Inherited context when drawing inside a block reference.
#[derive(Clone)]
pub struct Parent {
    pub layer: String,
    pub color: Col,
}

pub fn resolve_layer(e: &Entity, parent: Option<&Parent>) -> String {
    match parent {
        Some(p) if e.layer == "0" => p.layer.clone(),
        _ => e.layer.clone(),
    }
}

pub fn resolve_color(dwg: &Drawing, e: &Entity, layer: &str, parent: Option<&Parent>) -> Col {
    if let Some(tc) = e.true_color {
        return Col::Rgb((tc >> 16) as u8, (tc >> 8) as u8, tc as u8);
    }
    match e.color {
        0 => parent.map(|p| p.color).unwrap_or(Col::Fg),
        256 => aci(dwg.layer(layer).map(|l| l.color).unwrap_or(7)),
        c => aci(c.abs()),
    }
}

/// The block-to-world transform of one array cell of an INSERT.
#[allow(clippy::too_many_arguments)]
pub fn insert_transform(dwg: &Drawing, name: &str, pos: P, sx: f64, sy: f64, rot: f64, col: u32, row: u32, cs: f64, rs: f64) -> Affine {
    let base = dwg.block(name).map(|b| b.base).unwrap_or_default();
    Affine::translate(pos.x, pos.y)
        .then(Affine::rotate_deg(rot))
        .then(Affine::translate(col as f64 * cs, row as f64 * rs))
        .then(Affine::scale(sx, sy))
        .then(Affine::translate(-base.x, -base.y))
}

const MAX_DEPTH: usize = 16;

/// Flatten one entity (recursively through blocks) into world-space shapes.
pub fn flatten_entity(dwg: &Drawing, e: &Entity, m: Affine, parent: Option<&Parent>, depth: usize, out: &mut Vec<Shape>) {
    if depth > MAX_DEPTH {
        return;
    }
    let layer = resolve_layer(e, parent);
    let color = resolve_color(dwg, e, &layer, parent);
    let m = if e.ocs_flip { m.then(Affine::FLIP_X) } else { m };
    let push = |out: &mut Vec<Shape>, geo: Geo| out.push(Shape { layer: layer.clone(), color, geo });
    match &e.kind {
        Kind::Point { p } => push(out, Geo::Dot(m.apply(*p))),
        Kind::Text { pos, height, rot, text, halign, valign } => {
            let up = m.apply_vec(0.0, 1.0);
            let h = height * (up.x * up.x + up.y * up.y).sqrt();
            let dir = m.apply_vec(rot.to_radians().cos(), rot.to_radians().sin());
            let wrot = dir.y.atan2(dir.x).to_degrees();
            let p0 = m.apply(*pos);
            let lines: Vec<&str> = text.lines().collect();
            let (rs, rc) = wrot.to_radians().sin_cos();
            for (i, line) in lines.iter().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                let off = -(i as f64) * h * 1.5;
                let p = P::new(p0.x - rs * off, p0.y + rc * off);
                push(out, Geo::Text { pos: p, height: h, rot: wrot, text: line.to_string(), halign: *halign, valign: *valign });
            }
        }
        Kind::Insert { name, pos, sx, sy, rot, cols, rows, cs, rs, attribs } => {
            if let Some(block) = dwg.block(name) {
                let me = Parent { layer: layer.clone(), color };
                for ci in 0..*cols {
                    for ri in 0..*rows {
                        let bm = m.then(insert_transform(dwg, name, *pos, *sx, *sy, *rot, ci, ri, *cs, *rs));
                        for be in &block.entities {
                            flatten_entity(dwg, be, bm, Some(&me), depth + 1, out);
                        }
                    }
                }
            }
            let me = Parent { layer: layer.clone(), color };
            for a in attribs {
                flatten_entity(dwg, a, if e.ocs_flip { m.then(Affine::FLIP_X) } else { m }, Some(&me), depth + 1, out);
            }
        }
        Kind::Dimension { block } => {
            if let Some(b) = dwg.block(block) {
                let me = Parent { layer: layer.clone(), color };
                for be in &b.entities {
                    flatten_entity(dwg, be, m, Some(&me), depth + 1, out);
                }
            }
        }
        k => {
            if let Some((pts, closed)) = local_points(k) {
                if !pts.is_empty() {
                    push(out, Geo::Poly { pts: pts.into_iter().map(|p| m.apply(p)).collect(), closed });
                }
            }
        }
    }
}

/// Flatten all model-space entities.
pub fn flatten(dwg: &Drawing) -> Vec<Shape> {
    let mut out = Vec::new();
    for e in &dwg.entities {
        flatten_entity(dwg, e, Affine::IDENTITY, None, 0, &mut out);
    }
    out
}

/// Exact length of a curve entity under a transform (arcs exact for similarity transforms).
pub fn entity_length(kind: &Kind, m: Affine) -> f64 {
    let poly_len = |pts: &[P], closed: bool| -> f64 {
        let mut l: f64 = pts.windows(2).map(|w| m.apply(w[0]).dist(m.apply(w[1]))).sum();
        if closed && pts.len() > 2 {
            l += m.apply(pts[pts.len() - 1]).dist(m.apply(pts[0]));
        }
        l
    };
    let sim = m.similarity_scale();
    match kind {
        Kind::Line { a, b } => m.apply(*a).dist(m.apply(*b)),
        Kind::Circle { r, .. } if sim.is_some() => TAU * r * sim.unwrap(),
        Kind::Arc { r, start, end, .. } if sim.is_some() => {
            let mut sw = (end - start).to_radians();
            if sw <= 0.0 {
                sw += TAU;
            }
            r * sw * sim.unwrap()
        }
        Kind::Polyline { verts, closed } => {
            let n = verts.len();
            let segs = if *closed { n } else { n.saturating_sub(1) };
            (0..segs)
                .map(|i| {
                    let (p1, b) = verts[i];
                    let p2 = verts[(i + 1) % n].0;
                    if b.abs() < 1e-12 || p1.dist(p2) == 0.0 {
                        m.apply(p1).dist(m.apply(p2))
                    } else if let Some(s) = sim {
                        let (_, r, _, sw) = bulge_arc(p1, p2, b);
                        r * sw.abs() * s
                    } else {
                        let (c, r, a0, sw) = bulge_arc(p1, p2, b);
                        poly_len(&arc_points(c, r, a0, sw), false)
                    }
                })
                .sum()
        }
        k => match local_points(k) {
            Some((pts, closed)) => poly_len(&pts, closed),
            None => 0.0,
        },
    }
}

