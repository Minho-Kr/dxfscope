use dxfscope::diff::{diff, Status};
use dxfscope::dxf::{self, Kind, P};
use dxfscope::geom::{self, Affine, Col};
use dxfscope::takeoff::{takeoff, to_csv, Opts};

fn fixture(name: &str) -> dxf::Drawing {
    let raw = std::fs::read(format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name)).unwrap();
    dxf::parse_bytes(&raw).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6 * b.abs().max(1.0)
}

#[test]
fn parses_r12_with_crlf() {
    let d = fixture("floor_r12.dxf");
    assert_eq!(d.version, "AC1009");
    assert_eq!(d.units_abbr(), "mm");
    assert_eq!(d.entities.len(), 17);
    assert_eq!(d.blocks.len(), 2);
    assert!(d.layer("hidden").unwrap().frozen);
    let poly = d.entities.iter().find(|e| e.layer == "CABLE").unwrap();
    match &poly.kind {
        Kind::Polyline { verts, closed } => {
            assert_eq!(verts.len(), 4);
            assert!(!closed);
            assert_eq!(verts[1].1, 1.0);
        }
        k => panic!("unexpected {:?}", k),
    }
}

#[test]
fn parses_r2000_features() {
    let d = fixture("office_r2000.dxf");
    assert_eq!(d.units_abbr(), "m");
    assert_eq!(d.skipped.get("HATCH"), Some(&1));
    // *Model_Space is not a user block
    assert!(d.block("*Model_Space").is_none());
    let text = d.entities.iter().find_map(|e| match &e.kind {
        Kind::Text { text, .. } => Some(text.clone()),
        _ => None,
    });
    assert_eq!(text.unwrap(), "Office\n2nd floor 회의실");
    let ins = d.entities.iter().find(|e| matches!(&e.kind, Kind::Insert { attribs, .. } if !attribs.is_empty())).unwrap();
    if let Kind::Insert { attribs, .. } = &ins.kind {
        assert!(matches!(&attribs[0].kind, Kind::Text { text, .. } if text == "L-17"));
    }
    let tc = d.entities.iter().find(|e| e.true_color.is_some()).unwrap();
    let col = geom::resolve_color(&d, tc, &tc.layer, None);
    assert_eq!(col, Col::Rgb(255, 128, 0));
}

#[test]
fn ocs_mirrored_arc_lands_in_world_x() {
    let d = fixture("office_r2000.dxf");
    let b = geom::bounds(&geom::flatten(&d));
    assert!(close(b.min.x, 0.0), "min x {}", b.min.x);
    assert!(close(b.max.x, 20.0));
}

#[test]
fn bulge_semicircle_geometry() {
    let (c, r, a0, sweep) = geom::bulge_arc(P::new(0.0, 0.0), P::new(2.0, 0.0), 1.0);
    assert!(close(c.x, 1.0) && close(c.y, 0.0));
    assert!(close(r, 1.0));
    assert!(close(a0.abs(), std::f64::consts::PI));
    assert!(close(sweep, std::f64::consts::PI));
    let len = geom::entity_length(&Kind::Polyline { verts: vec![(P::new(0.0, 0.0), 1.0), (P::new(2.0, 0.0), 0.0)], closed: false }, Affine::IDENTITY);
    assert!(close(len, std::f64::consts::PI));
}

#[test]
fn insert_transform_rotates_scales_and_offsets() {
    let d = fixture("floor_r12.dxf");
    // DIFFUSER at (7500,3000), scale 0.5, rotation 45: local (300,300) -> 0.5*300*sqrt2 straight up
    let m = geom::insert_transform(&d, "DIFFUSER", P::new(7500.0, 3000.0), 0.5, 0.5, 45.0, 0, 0, 0.0, 0.0);
    let p = m.apply(P::new(300.0, 300.0));
    assert!(close(p.x, 7500.0) && close(p.y, 3000.0 + 150.0 * 2f64.sqrt()), "{:?}", p);
    assert_eq!(m.similarity_scale().map(|s| (s * 1000.0).round()), Some(500.0));
}

#[test]
fn byblock_and_layer0_inherit_from_insert() {
    let d = fixture("floor_r12.dxf");
    let shapes = geom::flatten(&d);
    // sensor circle (layer 0, BYBLOCK) inside red insert on CTRL
    assert!(shapes.iter().any(|s| s.layer == "CTRL" && s.color == Col::Rgb(255, 0, 0)));
    // explicit CTRL-layer line inside block takes CTRL's layer colour (green)
    assert!(shapes.iter().any(|s| s.layer == "CTRL" && s.color == Col::Rgb(0, 255, 0)));
    assert!(!shapes.iter().any(|s| s.layer == "0"));
}

#[test]
fn text_cleanup() {
    assert_eq!(dxf::clean_text("D%%c200 %%d %%p1"), "D⌀200 ° ±1");
    assert_eq!(dxf::clean_mtext("{\\H2.5;\\C1;Big}\\Pa\\~b \\S1^2;"), "Big\na b 1/2");
    assert_eq!(dxf::clean_mtext("\\U+AC00"), "가");
}

#[test]
fn aci_palette() {
    assert_eq!(geom::aci(1), Col::Rgb(255, 0, 0));
    assert_eq!(geom::aci(7), Col::Fg);
    assert_eq!(geom::aci(10), Col::Rgb(255, 0, 0));
    assert_eq!(geom::aci(11), Col::Rgb(255, 128, 128));
    assert_eq!(geom::aci(250), Col::Rgb(51, 51, 51));
}

#[test]
fn decodes_cp949_with_codepage() {
    let mut raw = b"  0\nSECTION\n  2\nHEADER\n  9\n$DWGCODEPAGE\n  3\nANSI_949\n  0\nENDSEC\n  0\nSECTION\n  2\nENTITIES\n  0\nTEXT\n  8\n0\n 10\n0\n 20\n0\n 40\n1\n  1\n".to_vec();
    let (enc, _, _) = encoding_rs::EUC_KR.encode("기계실");
    raw.extend_from_slice(&enc);
    raw.extend_from_slice(b"\n  0\nENDSEC\n  0\nEOF\n");
    let d = dxf::parse_bytes(&raw).unwrap();
    assert!(matches!(&d.entities[0].kind, Kind::Text { text, .. } if text == "기계실"));
}

#[test]
fn rejects_binary_and_garbage() {
    assert!(dxf::parse_bytes(b"AutoCAD Binary DXF\r\n\x1a\x00").is_err());
    assert!(dxf::parse_str("hello\nworld\n").is_err());
}

#[test]
fn spline_clamped_cubic_hits_endpoints() {
    let ctrl = vec![P::new(0.0, 0.0), P::new(1.0, 2.0), P::new(3.0, 2.0), P::new(4.0, 0.0)];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let pts = geom::spline_points(3, &knots, &ctrl, &[], &[]);
    assert!(close(pts[0].x, 0.0) && close(pts[0].y, 0.0));
    let last = pts.last().unwrap();
    assert!(close(last.x, 4.0) && close(last.y, 0.0));
    // symmetric curve peaks at x=2, y=1.5
    let mid = pts[pts.len() / 2];
    assert!(close(mid.x, 2.0) && close(mid.y, 1.5));
}

#[test]
fn diff_detects_changes_per_layer() {
    let (a, b) = (fixture("rev_a.dxf"), fixture("rev_b.dxf"));
    let r = diff(&a, &b, 1e-6);
    assert_eq!(r.per_layer["WALL"], [4, 0, 1]);
    assert_eq!(r.per_layer["HVAC"], [1, 1, 2]);
    assert_eq!(r.per_layer["TEXT"], [0, 1, 1]);
    assert!(r.has_changes());
    let same = diff(&a, &a, 1e-6);
    assert!(!same.has_changes());
    assert!(same.items.iter().all(|(s, _)| *s == Status::Unchanged));
    // reversed line endpoints still match
    let ra = dxf::parse_str("0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nW\n10\n0\n20\n0\n11\n5\n21\n5\n0\nENDSEC\n0\nEOF\n").unwrap();
    let rb = dxf::parse_str("0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nW\n10\n5\n20\n5\n11\n0\n21\n0\n0\nENDSEC\n0\nEOF\n").unwrap();
    assert!(!diff(&ra, &rb, 1e-6).has_changes());
}

#[test]
fn takeoff_counts_and_lengths() {
    let d = fixture("floor_r12.dxf");
    let t = takeoff(&d, &Opts { nested: false, layers: None });
    assert_eq!(t.blocks[&("HVAC".to_string(), "DIFFUSER".to_string())], 3);
    assert_eq!(t.blocks[&("CTRL".to_string(), "SENSOR".to_string())], 2);
    let (n, len) = t.lengths[&("CABLE".to_string(), "POLYLINE".to_string())];
    assert_eq!(n, 1);
    assert!(close(len, 6000.0 + 1000.0 * std::f64::consts::PI));
    assert!(close(t.lengths[&("WALL".to_string(), "LINE".to_string())].1, 38000.0));
    assert_eq!(t.circles[&("PIPE".to_string(), 200_000)], 2);
    // nested: diffuser outlines (2 x 2400 + 1200) and sensor circles on CTRL
    let tn = takeoff(&d, &Opts { nested: true, layers: None });
    assert!(close(tn.lengths[&("HVAC".to_string(), "POLYLINE".to_string())].1, 6000.0));
    assert_eq!(tn.circles[&("CTRL".to_string(), 200_000)], 1);
    // MINSERT 3x2 array counts six
    let o = fixture("office_r2000.dxf");
    let to = takeoff(&o, &Opts { nested: false, layers: Some(&["lighting".to_string()]) });
    assert_eq!(to.blocks[&("LIGHTING".to_string(), "LIGHT".to_string())], 7);
    assert!(to.lengths.is_empty());
    let csv = to_csv(&t, 0.001, "m");
    assert!(csv.starts_with("type,layer,item,count,length,unit\n"));
    assert!(csv.contains("LENGTH,WALL,LINE,5,38,m"));
    assert!(csv.contains("CIRCLE,PIPE,D=0.2,2,,m"));
}

#[test]
fn svg_and_html_outputs() {
    let d = fixture("floor_r12.dxf");
    let shapes = geom::flatten(&d);
    let groups = dxfscope::layer_groups(&d, &shapes, true);
    let svg = dxfscope::render::svg_document(&shapes, &groups, false);
    assert!(svg.contains("data-name=\"WALL\""));
    // y is flipped: wall top edge at y=6000 becomes -6000
    assert!(svg.contains("10000,-6000"));
    assert!(svg.contains("⌀200"));
    let html = dxfscope::viewer::html(&shapes, &groups, &dxfscope::viewer::ViewerOpts { title: "t", units: "mm", extra_html: String::new(), panel_title: "Layers" });
    assert!(html.contains("id=\"mbtn\"") && html.contains("data-g=\"L1\""));
    // fully offline: no external scripts, styles or fonts
    assert!(!html.contains("src=") && !html.contains("<link") && !html.contains("@import"));
    let png = dxfscope::render::png(&shapes, 400, 1.0, false).unwrap();
    assert_eq!(&png[1..4], b"PNG");
}
