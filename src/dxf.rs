//! Minimal ASCII DXF reader: group-code pairs -> layers, blocks and entities.

use anyhow::{bail, Result};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

impl P {
    pub fn new(x: f64, y: f64) -> P {
        P { x, y }
    }
    pub fn dist(self, o: P) -> f64 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Line { a: P, b: P },
    Circle { c: P, r: f64 },
    /// Angles in degrees, counter-clockwise from start to end.
    Arc { c: P, r: f64, start: f64, end: f64 },
    /// `major` is the major-axis endpoint relative to the centre; params in radians.
    Ellipse { c: P, major: P, ratio: f64, start: f64, end: f64 },
    /// Vertices with the bulge of the segment that starts at that vertex.
    Polyline { verts: Vec<(P, f64)>, closed: bool },
    Spline { degree: usize, knots: Vec<f64>, ctrl: Vec<P>, weights: Vec<f64>, fit: Vec<P>, closed: bool },
    /// halign 0 left / 1 centre / 2 right; valign 0 baseline / 1 bottom / 2 middle / 3 top.
    Text { pos: P, height: f64, rot: f64, text: String, halign: i32, valign: i32 },
    Point { p: P },
    Insert { name: String, pos: P, sx: f64, sy: f64, rot: f64, cols: u32, rows: u32, cs: f64, rs: f64, attribs: Vec<Entity> },
    /// Dimensions are drawn through their anonymous block (already in world coordinates).
    Dimension { block: String },
}

impl Kind {
    pub fn type_name(&self) -> &'static str {
        match self {
            Kind::Line { .. } => "LINE",
            Kind::Circle { .. } => "CIRCLE",
            Kind::Arc { .. } => "ARC",
            Kind::Ellipse { .. } => "ELLIPSE",
            Kind::Polyline { .. } => "POLYLINE",
            Kind::Spline { .. } => "SPLINE",
            Kind::Text { .. } => "TEXT",
            Kind::Point { .. } => "POINT",
            Kind::Insert { .. } => "INSERT",
            Kind::Dimension { .. } => "DIMENSION",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entity {
    pub kind: Kind,
    pub layer: String,
    /// ACI colour: 0 = BYBLOCK, 256 = BYLAYER.
    pub color: i32,
    pub true_color: Option<u32>,
    pub handle: String,
    /// Extrusion (0,0,-1): object coordinates are mirrored in X.
    pub ocs_flip: bool,
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub name: String,
    pub color: i32,
    pub off: bool,
    pub frozen: bool,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub name: String,
    pub base: P,
    pub entities: Vec<Entity>,
}

#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub version: String,
    pub insunits: i32,
    pub layers: Vec<Layer>,
    /// Keyed by upper-case block name.
    pub blocks: HashMap<String, Block>,
    pub entities: Vec<Entity>,
    pub skipped: HashMap<String, usize>,
}

impl Drawing {
    pub fn layer(&self, name: &str) -> Option<&Layer> {
        self.layers.iter().find(|l| l.name.eq_ignore_ascii_case(name))
    }
    pub fn block(&self, name: &str) -> Option<&Block> {
        self.blocks.get(&name.to_uppercase())
    }
    pub fn units_name(&self) -> &'static str {
        units_name(self.insunits).0
    }
    pub fn units_abbr(&self) -> &'static str {
        units_name(self.insunits).1
    }
    pub fn version_name(&self) -> &'static str {
        match self.version.as_str() {
            "AC1009" => "R11/R12",
            "AC1012" => "R13",
            "AC1014" => "R14",
            "AC1015" => "AutoCAD 2000",
            "AC1018" => "AutoCAD 2004",
            "AC1021" => "AutoCAD 2007",
            "AC1024" => "AutoCAD 2010",
            "AC1027" => "AutoCAD 2013",
            "AC1032" => "AutoCAD 2018+",
            "" => "unknown (no $ACADVER)",
            _ => "other",
        }
    }
}

pub fn units_name(code: i32) -> (&'static str, &'static str) {
    match code {
        1 => ("Inches", "in"),
        2 => ("Feet", "ft"),
        3 => ("Miles", "mi"),
        4 => ("Millimeters", "mm"),
        5 => ("Centimeters", "cm"),
        6 => ("Meters", "m"),
        7 => ("Kilometers", "km"),
        10 => ("Yards", "yd"),
        14 => ("Decimeters", "dm"),
        _ => ("Unitless", "units"),
    }
}

/// Decode raw file bytes. R2007+ files are UTF-8; older ones use $DWGCODEPAGE.
pub fn decode(raw: &[u8]) -> String {
    let raw = raw.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(raw);
    if let Ok(s) = std::str::from_utf8(raw) {
        return s.to_string();
    }
    let page = find_codepage(raw).unwrap_or_default().to_ascii_uppercase();
    let enc = match page.as_str() {
        "ANSI_949" => encoding_rs::EUC_KR,
        "ANSI_932" => encoding_rs::SHIFT_JIS,
        "ANSI_936" => encoding_rs::GBK,
        "ANSI_950" => encoding_rs::BIG5,
        "ANSI_1251" => encoding_rs::WINDOWS_1251,
        _ => encoding_rs::WINDOWS_1252,
    };
    enc.decode(raw).0.into_owned()
}

fn find_codepage(raw: &[u8]) -> Option<String> {
    let pos = raw.windows(12).position(|w| w == b"$DWGCODEPAGE")?;
    let rest = &raw[pos..raw.len().min(pos + 80)];
    let text = String::from_utf8_lossy(rest);
    let mut lines = text.lines().skip(2);
    lines.next().map(|s| s.trim().to_string())
}

type Pairs = Vec<(i32, String)>;

fn tokenize(text: &str) -> Result<Pairs> {
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let mut out = Vec::with_capacity(lines.len() / 2);
    let mut i = 0;
    while i + 1 < lines.len() {
        let code_str = lines[i].trim();
        if code_str.is_empty() && i + 2 >= lines.len() {
            break;
        }
        let code: i32 = match code_str.parse() {
            Ok(c) => c,
            Err(_) => bail!("line {}: expected a group code, found {:?}", i + 1, code_str),
        };
        out.push((code, lines[i + 1].to_string()));
        i += 2;
    }
    Ok(out)
}

/// Parse a DXF file from bytes.
pub fn parse_bytes(raw: &[u8]) -> Result<Drawing> {
    if raw.starts_with(b"AutoCAD Binary DXF") {
        bail!("binary DXF is not supported; save the drawing as ASCII DXF");
    }
    parse_str(&decode(raw))
}

pub fn parse_str(text: &str) -> Result<Drawing> {
    let pairs = tokenize(text)?;
    let mut d = Drawing::default();
    let mut i = 0;
    while i < pairs.len() {
        if pairs[i].0 == 0 && pairs[i].1.trim() == "SECTION" && i + 1 < pairs.len() {
            let name = pairs[i + 1].1.trim().to_string();
            i += 2;
            match name.as_str() {
                "HEADER" => i = parse_header(&pairs, i, &mut d),
                "TABLES" => i = parse_tables(&pairs, i, &mut d),
                "BLOCKS" => i = parse_blocks(&pairs, i, &mut d),
                "ENTITIES" => {
                    let (ents, ni) = parse_entity_list(&pairs, i, &["ENDSEC"], &mut d.skipped);
                    d.entities = ents.into_iter().filter(|(_, paper)| !paper).map(|(e, _)| e).collect();
                    i = ni;
                }
                _ => i = skip_to(&pairs, i, "ENDSEC"),
            }
        } else {
            i += 1;
        }
    }
    normalize_layers(&mut d);
    Ok(d)
}

fn skip_to(pairs: &Pairs, mut i: usize, marker: &str) -> usize {
    while i < pairs.len() && !(pairs[i].0 == 0 && pairs[i].1.trim() == marker) {
        i += 1;
    }
    i + 1
}

fn parse_header(pairs: &Pairs, mut i: usize, d: &mut Drawing) -> usize {
    while i < pairs.len() {
        let (c, v) = &pairs[i];
        if *c == 0 && v.trim() == "ENDSEC" {
            return i + 1;
        }
        if *c == 9 && i + 1 < pairs.len() {
            let val = pairs[i + 1].1.trim();
            match v.trim() {
                "$ACADVER" => d.version = val.to_string(),
                "$INSUNITS" => d.insunits = val.parse().unwrap_or(0),
                _ => {}
            }
        }
        i += 1;
    }
    i
}

/// Groups of one record: from `i` (a code-0 pair) up to the next code-0 pair.
fn record(pairs: &Pairs, i: usize) -> (&[(i32, String)], usize) {
    let mut j = i + 1;
    while j < pairs.len() && pairs[j].0 != 0 {
        j += 1;
    }
    (&pairs[i + 1..j], j)
}

fn parse_tables(pairs: &Pairs, mut i: usize, d: &mut Drawing) -> usize {
    while i < pairs.len() {
        let v = pairs[i].1.trim();
        if pairs[i].0 == 0 && v == "ENDSEC" {
            return i + 1;
        }
        if pairs[i].0 == 0 && v == "LAYER" {
            let (g, j) = record(pairs, i);
            let name = gs(g, 2).trim().to_string();
            let color = gi(g, 62, 7);
            let flags = gi(g, 70, 0);
            if !name.is_empty() {
                d.layers.push(Layer { name, color: color.abs(), off: color < 0, frozen: flags & 1 != 0 });
            }
            i = j;
        } else {
            i += 1;
        }
    }
    i
}

fn parse_blocks(pairs: &Pairs, mut i: usize, d: &mut Drawing) -> usize {
    while i < pairs.len() {
        let v = pairs[i].1.trim();
        if pairs[i].0 == 0 && v == "ENDSEC" {
            return i + 1;
        }
        if pairs[i].0 == 0 && v == "BLOCK" {
            let (g, j) = record(pairs, i);
            let name = gs(g, 2).trim().to_string();
            let base = P::new(gf(g, 10, 0.0), gf(g, 20, 0.0));
            let (ents, ni) = parse_entity_list(pairs, j, &["ENDBLK"], &mut d.skipped);
            let up = name.to_uppercase();
            if !up.starts_with("*MODEL_SPACE") && !up.starts_with("*PAPER_SPACE") {
                d.blocks.insert(up, Block { name, base, entities: ents.into_iter().map(|(e, _)| e).collect() });
            }
            i = ni;
        } else {
            i += 1;
        }
    }
    i
}

fn gs(g: &[(i32, String)], code: i32) -> &str {
    g.iter().find(|(c, _)| *c == code).map(|(_, v)| v.as_str()).unwrap_or("")
}
fn gf(g: &[(i32, String)], code: i32, def: f64) -> f64 {
    g.iter().find(|(c, _)| *c == code).and_then(|(_, v)| v.trim().parse().ok()).unwrap_or(def)
}
fn gi(g: &[(i32, String)], code: i32, def: i32) -> i32 {
    g.iter()
        .find(|(c, _)| *c == code)
        .and_then(|(_, v)| v.trim().parse::<f64>().ok())
        .map(|f| f as i32)
        .unwrap_or(def)
}
fn gp(g: &[(i32, String)], cx: i32) -> P {
    P::new(gf(g, cx, 0.0), gf(g, cx + 10, 0.0))
}

/// Parse entities from `i` until a code-0 pair whose value is in `end` (consumed).
/// Returns (entity, is_paper_space) pairs.
fn parse_entity_list(pairs: &Pairs, mut i: usize, end: &[&str], skipped: &mut HashMap<String, usize>) -> (Vec<(Entity, bool)>, usize) {
    let mut out = Vec::new();
    while i < pairs.len() {
        let ty = pairs[i].1.trim().to_string();
        if pairs[i].0 != 0 {
            i += 1;
            continue;
        }
        if end.contains(&ty.as_str()) || ty == "ENDSEC" {
            let (_, j) = record(pairs, i);
            return (out, if ty == "ENDSEC" && !end.contains(&"ENDSEC") { i } else { j });
        }
        let (g, mut j) = record(pairs, i);
        let mut kind = match ty.as_str() {
            "LINE" => Some(Kind::Line { a: gp(g, 10), b: gp(g, 11) }),
            "CIRCLE" => Some(Kind::Circle { c: gp(g, 10), r: gf(g, 40, 0.0) }),
            "ARC" => Some(Kind::Arc { c: gp(g, 10), r: gf(g, 40, 0.0), start: gf(g, 50, 0.0), end: gf(g, 51, 360.0) }),
            "ELLIPSE" => Some(Kind::Ellipse {
                c: gp(g, 10),
                major: gp(g, 11),
                ratio: gf(g, 40, 1.0),
                start: gf(g, 41, 0.0),
                end: gf(g, 42, std::f64::consts::TAU),
            }),
            "POINT" => Some(Kind::Point { p: gp(g, 10) }),
            "LWPOLYLINE" => Some(lwpolyline(g)),
            "SPLINE" => Some(spline(g)),
            "TEXT" | "ATTRIB" => text(g),
            "MTEXT" => Some(mtext(g)),
            "DIMENSION" => Some(Kind::Dimension { block: gs(g, 2).trim().to_string() }),
            "INSERT" => Some(Kind::Insert {
                name: gs(g, 2).trim().to_string(),
                pos: gp(g, 10),
                sx: gf(g, 41, 1.0),
                sy: gf(g, 42, 1.0),
                rot: gf(g, 50, 0.0),
                cols: gi(g, 70, 1).max(1) as u32,
                rows: gi(g, 71, 1).max(1) as u32,
                cs: gf(g, 44, 0.0),
                rs: gf(g, 45, 0.0),
                attribs: Vec::new(),
            }),
            "POLYLINE" => {
                let flags = gi(g, 70, 0);
                let mut verts = Vec::new();
                while j < pairs.len() && pairs[j].0 == 0 && pairs[j].1.trim() == "VERTEX" {
                    let (vg, nj) = record(pairs, j);
                    let vf = gi(vg, 70, 0);
                    if vf & 128 == 0 || vf & 64 != 0 {
                        verts.push((gp(vg, 10), gf(vg, 42, 0.0)));
                    }
                    j = nj;
                }
                if j < pairs.len() && pairs[j].1.trim() == "SEQEND" {
                    j = record(pairs, j).1;
                }
                if flags & 16 != 0 {
                    None // polygon meshes are not drawn
                } else {
                    Some(Kind::Polyline { verts, closed: flags & 1 != 0 })
                }
            }
            _ => None,
        };
        // Attributes that follow an INSERT.
        if let Some(Kind::Insert { attribs, .. }) = &mut kind {
            if gi(g, 66, 0) == 1 && j < pairs.len() && pairs[j].1.trim() == "ATTRIB" {
                let (atts, nj) = parse_entity_list(pairs, j, &["SEQEND"], skipped);
                attribs.extend(atts.into_iter().map(|(e, _)| e));
                j = nj;
            }
        }
        let invisible_attrib = ty == "ATTRIB" && gi(g, 70, 0) & 1 != 0;
        match kind {
            Some(kind) if !invisible_attrib => {
                let ext_z = gf(g, 230, 1.0);
                let wcs = matches!(kind, Kind::Line { .. } | Kind::Point { .. } | Kind::Ellipse { .. } | Kind::Spline { .. } | Kind::Dimension { .. });
                let e = Entity {
                    kind,
                    layer: {
                        let l = gs(g, 8).trim();
                        if l.is_empty() { "0".to_string() } else { l.to_string() }
                    },
                    color: gi(g, 62, 256),
                    true_color: g.iter().find(|(c, _)| *c == 420).and_then(|(_, v)| v.trim().parse::<u32>().ok()),
                    handle: gs(g, 5).trim().to_string(),
                    ocs_flip: !wcs && ext_z < 0.0,
                };
                out.push((e, gi(g, 67, 0) == 1));
            }
            Some(_) => {}
            None => {
                if ty != "SEQEND" && ty != "ATTDEF" && ty != "VERTEX" {
                    *skipped.entry(ty).or_insert(0) += 1;
                }
            }
        }
        i = j;
    }
    (out, i)
}

fn lwpolyline(g: &[(i32, String)]) -> Kind {
    let mut verts: Vec<(P, f64)> = Vec::new();
    for (c, v) in g {
        let f: f64 = v.trim().parse().unwrap_or(0.0);
        match c {
            10 => verts.push((P::new(f, 0.0), 0.0)),
            20 => {
                if let Some(last) = verts.last_mut() {
                    last.0.y = f
                }
            }
            42 => {
                if let Some(last) = verts.last_mut() {
                    last.1 = f
                }
            }
            _ => {}
        }
    }
    Kind::Polyline { verts, closed: gi(g, 70, 0) & 1 != 0 }
}

fn spline(g: &[(i32, String)]) -> Kind {
    let (mut knots, mut weights, mut ctrl, mut fit) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (c, v) in g {
        let f: f64 = v.trim().parse().unwrap_or(0.0);
        match c {
            40 => knots.push(f),
            41 => weights.push(f),
            10 => ctrl.push(P::new(f, 0.0)),
            20 => {
                if let Some(p) = ctrl.last_mut() {
                    p.y = f
                }
            }
            11 => fit.push(P::new(f, 0.0)),
            21 => {
                if let Some(p) = fit.last_mut() {
                    p.y = f
                }
            }
            _ => {}
        }
    }
    Kind::Spline { degree: gi(g, 71, 3).max(1) as usize, knots, ctrl, weights, fit, closed: gi(g, 70, 0) & 1 != 0 }
}

fn text(g: &[(i32, String)]) -> Option<Kind> {
    let h = gi(g, 72, 0);
    let v = gi(g, 73, gi(g, 74, 0));
    let pos = if h != 0 || v != 0 { gp(g, 11) } else { gp(g, 10) };
    let (halign, valign) = match h {
        1 => (1, v),
        2 => (2, v),
        4 => (1, 2),
        _ => (0, v),
    };
    let raw = gs(g, 1);
    if raw.trim().is_empty() {
        return None;
    }
    Some(Kind::Text { pos, height: gf(g, 40, 1.0), rot: gf(g, 50, 0.0), text: clean_text(raw), halign, valign })
}

fn mtext(g: &[(i32, String)]) -> Kind {
    let mut raw = String::new();
    for (c, v) in g {
        if *c == 3 {
            raw.push_str(v);
        }
    }
    raw.push_str(gs(g, 1));
    let att = gi(g, 71, 1).clamp(1, 9);
    let rot = if g.iter().any(|(c, _)| *c == 11) {
        let d = gp(g, 11);
        d.y.atan2(d.x).to_degrees()
    } else {
        gf(g, 50, 0.0)
    };
    Kind::Text { pos: gp(g, 10), height: gf(g, 40, 1.0), rot, text: clean_mtext(&raw), halign: (att - 1) % 3, valign: 3 - (att - 1) / 3 }
}

/// Replace %%-codes and \U+XXXX escapes.
pub fn clean_text(s: &str) -> String {
    let s = decode_unicode_escapes(s);
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '%' && it.peek() == Some(&'%') {
            it.next();
            match it.next().map(|c| c.to_ascii_lowercase()) {
                Some('d') => out.push('°'),
                Some('c') => out.push('⌀'),
                Some('p') => out.push('±'),
                Some('%') => out.push('%'),
                Some('u') | Some('o') | None => {}
                Some(o) => {
                    out.push_str("%%");
                    out.push(o)
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn decode_unicode_escapes(s: &str) -> String {
    let mut out = String::new();
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '\\' && i + 6 < b.len() + 1 && b.get(i + 1).map(|c| c.eq_ignore_ascii_case(&'U')) == Some(true) && b.get(i + 2) == Some(&'+') {
            let hex: String = b[i + 3..(i + 7).min(b.len())].iter().collect();
            if hex.len() == 4 {
                if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(ch);
                    i += 7;
                    continue;
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// Strip MTEXT inline formatting codes; `\P` becomes a newline.
pub fn clean_mtext(s: &str) -> String {
    let s = clean_text(s);
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' | '}' => {}
            '\\' => match it.next() {
                Some('P') | Some('X') => out.push('\n'),
                Some('~') => out.push(' '),
                Some(c @ ('\\' | '{' | '}')) => out.push(c),
                Some('S') => {
                    for c in it.by_ref() {
                        if c == ';' {
                            break;
                        }
                        out.push(if c == '^' || c == '#' { '/' } else { c });
                    }
                }
                Some('f' | 'F' | 'H' | 'C' | 'W' | 'Q' | 'T' | 'A' | 'p' | 'c') => {
                    for c in it.by_ref() {
                        if c == ';' {
                            break;
                        }
                    }
                }
                Some(_) | None => {}
            },
            _ => out.push(c),
        }
    }
    out
}

/// Use the layer table's spelling for entity layers (DXF layer names are case-insensitive)
/// and add missing layers referenced by entities.
fn normalize_layers(d: &mut Drawing) {
    let mut map: HashMap<String, String> = d.layers.iter().map(|l| (l.name.to_uppercase(), l.name.clone())).collect();
    let mut extra = Vec::new();
    fn fix(ents: &mut [Entity], map: &mut HashMap<String, String>, extra: &mut Vec<String>) {
        for e in ents {
            let up = e.layer.to_uppercase();
            match map.get(&up) {
                Some(n) => e.layer = n.clone(),
                None => {
                    map.insert(up, e.layer.clone());
                    extra.push(e.layer.clone());
                }
            }
            if let Kind::Insert { attribs, .. } = &mut e.kind {
                fix(attribs, map, extra);
            }
        }
    }
    fix(&mut d.entities, &mut map, &mut extra);
    for b in d.blocks.values_mut() {
        fix(&mut b.entities, &mut map, &mut extra);
    }
    for name in extra {
        d.layers.push(Layer { name, color: 7, off: false, frozen: false });
    }
    if d.layer("0").is_none() {
        d.layers.insert(0, Layer { name: "0".into(), color: 7, off: false, frozen: false });
    }
}
