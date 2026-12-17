//! Revision comparison: geometric matching of entities between two drawings.

use crate::dxf::{Drawing, Entity, Kind, P};
use crate::geom::{flatten_entity, Affine, Col, Shape};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Status {
    Unchanged,
    Removed,
    Added,
}

impl Status {
    pub fn name(&self) -> &'static str {
        match self {
            Status::Unchanged => "unchanged",
            Status::Removed => "removed",
            Status::Added => "added",
        }
    }
    pub fn color(&self) -> Col {
        match self {
            Status::Unchanged => Col::Rgb(150, 150, 150),
            Status::Removed => Col::Rgb(230, 40, 40),
            Status::Added => Col::Rgb(30, 190, 60),
        }
    }
}

/// Canonical, tolerance-rounded description of an entity used for matching.
pub fn entity_key(e: &Entity, tol: f64) -> String {
    let q = |v: f64| format!("{}", (v / tol).round() as i64);
    let qp = |p: &P| format!("{},{}", q(p.x), q(p.y));
    let geo = match &e.kind {
        Kind::Line { a, b } => {
            let (a, b) = (qp(a), qp(b));
            if a <= b {
                format!("{};{}", a, b)
            } else {
                format!("{};{}", b, a)
            }
        }
        Kind::Circle { c, r } => format!("{};{}", qp(c), q(*r)),
        Kind::Arc { c, r, start, end } => format!("{};{};{};{}", qp(c), q(*r), q(start.rem_euclid(360.0)), q(end.rem_euclid(360.0))),
        Kind::Ellipse { c, major, ratio, start, end } => format!("{};{};{};{};{}", qp(c), qp(major), q(*ratio), q(*start), q(*end)),
        Kind::Polyline { verts, closed } => {
            let v: Vec<String> = verts.iter().map(|(p, b)| format!("{}@{}", qp(p), q(*b))).collect();
            format!("{};{}", closed, v.join(" "))
        }
        Kind::Spline { ctrl, fit, .. } => {
            let v: Vec<String> = ctrl.iter().chain(fit.iter()).map(qp).collect();
            v.join(" ")
        }
        Kind::Text { pos, height, rot, text, .. } => format!("{};{};{};{}", qp(pos), q(*height), q(*rot), text),
        Kind::Point { p } => qp(p),
        Kind::Insert { name, pos, sx, sy, rot, cols, rows, attribs, .. } => {
            let a: Vec<String> = attribs.iter().map(|a| entity_key(a, tol)).collect();
            format!("{};{};{};{};{};{}x{};[{}]", name.to_uppercase(), qp(pos), q(*sx), q(*sy), q(rot.rem_euclid(360.0)), cols, rows, a.join("|"))
        }
        Kind::Dimension { block } => format!("dim:{}", block),
    };
    format!("{}|{}|{}|{:?}|{}|{}", e.kind.type_name(), e.layer.to_uppercase(), e.color, e.true_color, e.ocs_flip, geo)
}

pub struct DiffResult {
    /// (status, index into a or b entities): Unchanged/Removed index into A, Added into B.
    pub items: Vec<(Status, usize)>,
    /// layer -> [unchanged, removed, added]
    pub per_layer: BTreeMap<String, [usize; 3]>,
}

impl DiffResult {
    pub fn totals(&self) -> [usize; 3] {
        let mut t = [0; 3];
        for v in self.per_layer.values() {
            for i in 0..3 {
                t[i] += v[i];
            }
        }
        t
    }
    pub fn has_changes(&self) -> bool {
        let t = self.totals();
        t[1] + t[2] > 0
    }
}

pub fn diff(a: &Drawing, b: &Drawing, tol: f64) -> DiffResult {
    // Dimension block names change between saves; compare dimensions by their geometry instead.
    let key = |d: &Drawing, e: &Entity| -> String {
        if let Kind::Dimension { .. } = e.kind {
            let mut shapes = Vec::new();
            flatten_entity(d, e, Affine::IDENTITY, None, 0, &mut shapes);
            let s: Vec<String> = shapes.iter().map(|s| format!("{:?}", round_geo(&s.geo, tol))).collect();
            format!("DIM|{}|{}", e.layer.to_uppercase(), s.join(";"))
        } else {
            entity_key(e, tol)
        }
    };
    let mut pool: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, e) in b.entities.iter().enumerate() {
        pool.entry(key(b, e)).or_default().push(i);
    }
    let mut items = Vec::new();
    let mut per_layer: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    for (i, e) in a.entities.iter().enumerate() {
        let st = match pool.get_mut(&key(a, e)).and_then(|v| v.pop()) {
            Some(_) => Status::Unchanged,
            None => Status::Removed,
        };
        items.push((st, i));
        per_layer.entry(e.layer.clone()).or_default()[st as usize] += 1;
    }
    let mut added: Vec<usize> = pool.into_values().flatten().collect();
    added.sort_unstable();
    for i in added {
        items.push((Status::Added, i));
        per_layer.entry(b.entities[i].layer.clone()).or_default()[2] += 1;
    }
    DiffResult { items, per_layer }
}

fn round_geo(g: &crate::geom::Geo, tol: f64) -> Vec<i64> {
    use crate::geom::Geo;
    let r = |v: f64| (v / (tol * 1000.0)).round() as i64;
    match g {
        Geo::Poly { pts, .. } => pts.iter().flat_map(|p| [r(p.x), r(p.y)]).collect(),
        Geo::Text { pos, .. } | Geo::Dot(pos) => vec![r(pos.x), r(pos.y)],
    }
}

/// Shapes coloured by status; each shape's `layer` is the status name.
pub fn diff_shapes(a: &Drawing, b: &Drawing, res: &DiffResult) -> Vec<Shape> {
    let mut out = Vec::new();
    for (st, i) in &res.items {
        let (d, e) = if *st == Status::Added { (b, &b.entities[*i]) } else { (a, &a.entities[*i]) };
        let mut tmp = Vec::new();
        flatten_entity(d, e, Affine::IDENTITY, None, 0, &mut tmp);
        for mut s in tmp {
            s.layer = st.name().to_string();
            s.color = st.color();
            out.push(s);
        }
    }
    out
}

pub fn summary_text(res: &DiffResult) -> String {
    let w = res.per_layer.keys().map(|k| k.chars().count()).max().unwrap_or(5).max(5);
    let mut s = format!("{:<w$}  {:>9}  {:>7}  {:>5}\n", "LAYER", "unchanged", "removed", "added", w = w);
    for (l, c) in &res.per_layer {
        if c[1] + c[2] > 0 || c[0] > 0 {
            s.push_str(&format!("{:<w$}  {:>9}  {:>7}  {:>5}{}\n", l, c[0], c[1], c[2], if c[1] + c[2] > 0 { "  *" } else { "" }, w = w));
        }
    }
    let t = res.totals();
    s.push_str(&format!("{:<w$}  {:>9}  {:>7}  {:>5}\n", "TOTAL", t[0], t[1], t[2], w = w));
    s
}
