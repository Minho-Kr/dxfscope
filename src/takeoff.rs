//! Quantity takeoff: block counts, lengths per layer, circle counts by diameter.

use crate::dxf::{Drawing, Entity, Kind};
use crate::geom::{entity_length, insert_transform, resolve_layer, Affine, Parent};
use std::collections::BTreeMap;

#[derive(Default, Debug)]
pub struct Takeoff {
    /// (layer, block name) -> count
    pub blocks: BTreeMap<(String, String), usize>,
    /// (layer, entity type) -> (count, length)
    pub lengths: BTreeMap<(String, String), (usize, f64)>,
    /// (layer, diameter rounded to 1e-3) -> count
    pub circles: BTreeMap<(String, i64), usize>,
    /// layer -> count
    pub points: BTreeMap<String, usize>,
}

pub struct Opts<'a> {
    pub nested: bool,
    pub layers: Option<&'a [String]>,
}

pub fn takeoff(d: &Drawing, o: &Opts) -> Takeoff {
    let mut t = Takeoff::default();
    walk(d, &d.entities, Affine::IDENTITY, None, 0, o, &mut t);
    t
}

fn layer_ok(o: &Opts, layer: &str) -> bool {
    o.layers.is_none_or(|ls| ls.iter().any(|l| l.eq_ignore_ascii_case(layer)))
}

fn walk(d: &Drawing, ents: &[Entity], m: Affine, parent: Option<&Parent>, depth: usize, o: &Opts, t: &mut Takeoff) {
    if depth > 16 {
        return;
    }
    for e in ents {
        let layer = resolve_layer(e, parent);
        let m = if e.ocs_flip { m.then(Affine::FLIP_X) } else { m };
        let ok = layer_ok(o, &layer);
        match &e.kind {
            Kind::Insert { name, pos, sx, sy, rot, cols, rows, cs, rs, .. } => {
                if ok {
                    *t.blocks.entry((layer.clone(), name.clone())).or_default() += (*cols * *rows) as usize;
                }
                if o.nested {
                    if let Some(b) = d.block(name) {
                        let me = Parent { layer: layer.clone(), color: crate::geom::Col::Fg };
                        for ci in 0..*cols {
                            for ri in 0..*rows {
                                let bm = m.then(insert_transform(d, name, *pos, *sx, *sy, *rot, ci, ri, *cs, *rs));
                                walk(d, &b.entities, bm, Some(&me), depth + 1, o, t);
                            }
                        }
                    }
                }
            }
            _ if !ok => {}
            Kind::Circle { r, .. } => {
                let s = m.det().abs().sqrt();
                *t.circles.entry((layer, (2.0 * r * s * 1000.0).round() as i64)).or_default() += 1;
            }
            Kind::Point { .. } => *t.points.entry(layer).or_default() += 1,
            Kind::Line { .. } | Kind::Arc { .. } | Kind::Polyline { .. } | Kind::Spline { .. } | Kind::Ellipse { .. } => {
                let len = entity_length(&e.kind, m);
                let ent = t.lengths.entry((layer, e.kind.type_name().to_string())).or_default();
                ent.0 += 1;
                ent.1 += len;
            }
            _ => {}
        }
    }
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn num(v: f64) -> String {
    let s = format!("{:.3}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// CSV with columns: type,layer,item,count,length,unit
pub fn to_csv(t: &Takeoff, factor: f64, unit: &str) -> String {
    let mut s = String::from("type,layer,item,count,length,unit\n");
    for ((l, n), c) in &t.blocks {
        s.push_str(&format!("BLOCK,{},{},{},,\n", csv_field(l), csv_field(n), c));
    }
    let mut per_layer: BTreeMap<&str, (usize, f64)> = BTreeMap::new();
    for ((l, ty), (c, len)) in &t.lengths {
        s.push_str(&format!("LENGTH,{},{},{},{},{}\n", csv_field(l), ty, c, num(len * factor), csv_field(unit)));
        let e = per_layer.entry(l).or_default();
        e.0 += c;
        e.1 += len;
    }
    for (l, (c, len)) in &per_layer {
        s.push_str(&format!("LENGTH_TOTAL,{},ALL,{},{},{}\n", csv_field(l), c, num(len * factor), csv_field(unit)));
    }
    for ((l, d), c) in &t.circles {
        s.push_str(&format!("CIRCLE,{},D={},{},,{}\n", csv_field(l), num(*d as f64 / 1000.0 * factor), c, csv_field(unit)));
    }
    for (l, c) in &t.points {
        s.push_str(&format!("POINT,{},POINT,{},,\n", csv_field(l), c));
    }
    s
}
