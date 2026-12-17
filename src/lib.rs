//! dxfscope: read ASCII DXF drawings and turn them into SVG, PNG, an offline HTML viewer,
//! revision diffs and quantity takeoffs.

pub mod diff;
pub mod dxf;
pub mod geom;
pub mod render;
pub mod takeoff;
pub mod viewer;

use geom::{Col, Shape};
use render::Group;

/// Groups (one per drawing layer that has shapes), in layer-table order.
pub fn layer_groups(d: &dxf::Drawing, shapes: &[Shape], include_hidden: bool) -> Vec<Group> {
    let mut out = Vec::new();
    for (i, l) in d.layers.iter().enumerate() {
        let count = shapes.iter().filter(|s| s.layer == l.name).count();
        if count == 0 {
            continue;
        }
        let hidden = l.off || l.frozen;
        if hidden && !include_hidden {
            continue;
        }
        let (r, g, b) = geom::aci(l.color).resolve(true);
        out.push(Group { id: format!("L{}", i), name: l.name.clone(), swatch: format!("#{:02x}{:02x}{:02x}", r, g, b), count, visible: !hidden });
    }
    out
}

/// Keep only shapes on the given layers (case-insensitive), if a filter is given.
pub fn filter_layers(shapes: Vec<Shape>, layers: Option<&[String]>) -> Vec<Shape> {
    match layers {
        None => shapes,
        Some(ls) => shapes.into_iter().filter(|s| ls.iter().any(|l| l.eq_ignore_ascii_case(&s.layer))).collect(),
    }
}

/// Drop shapes on layers that are off or frozen.
pub fn visible_only(d: &dxf::Drawing, shapes: Vec<Shape>) -> Vec<Shape> {
    shapes.into_iter().filter(|s| d.layer(&s.layer).map(|l| !l.off && !l.frozen).unwrap_or(true)).collect()
}

pub fn swatch(c: Col) -> String {
    let (r, g, b) = c.resolve(true);
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}
