use super::super::limit;
use super::{departure, extent};
use meridian_project::{
    Design,
    comparison::FieldReport,
    schema::{FieldSpec, Medium, Shape},
};
use std::sync::atomic::AtomicBool;

const CROWN: &str = include_str!("../../../../../examples/crown.json");
const ACHROMAT: &str = include_str!("../../../../../examples/achromat.json");
const SINGLET: &str = include_str!("../../../../../examples/singlet.json");

fn near(actual_m: Option<f64>, expected_um: f64) {
    let m = actual_m.expect("missing fan value");
    assert!(
        (m - expected_um * 1e-6).abs() < 1e-12,
        "{m} m vs {expected_um} µm"
    );
}

#[test]
fn edited_singlet_preserves_sign_changes_inside_the_illuminated_stop() {
    let cancel = AtomicBool::new(false);
    let mut p = Design::load(SINGLET, 1).unwrap().prescription().clone();
    p.surfaces[0].shape = Shape::Sphere { radius: 51.125 };
    let copy = Design::compile(p, 2)
        .unwrap()
        .verified_study_copy(3, &cancel)
        .unwrap();
    let report = copy.compare(&cancel).unwrap();
    let field = &report.fields[0];
    let line = &field.lines[0];
    assert_eq!(line.fan.len(), 21);
    // Independent meridional Snell trace in mm. At vertex v, radius R:
    // a = u − asin((y cos u + (v + R − z) sin u)/R), y' = −R sin a,
    // z' = v + R(1 − cos a), u' = a + asin(n sin(u − a)/n').
    // Project from the second hit at slope tan u' to z = 54.152542372881356.
    for (j, um) in [
        (0, 21.421747540),
        (5, -18.501839631),
        (10, 0.),
        (15, 18.501839631),
        (20, -21.421747540),
    ] {
        let probe = &line.fan[j];
        near(Some(probe.target_m[1]), (j as f64 - 10.) * 500.);
        near(departure(line, probe), um);
    }
    near(extent(field), 21.421747540);
    near(extent(field).and_then(limit), 25.);
}

#[test]
fn six_degree_pair_uses_each_chief_and_includes_hidden_wavelengths() {
    // tools/achromat_reference.py, saved detector, −5 and +5 mm stop y.
    let mut shared = 0_f64;
    for (source, edges, peak) in [
        (CROWN, [149.459866779, -51.282003627], 205.077743558),
        (ACHROMAT, [66.314385966, -144.150573792], 144.150573792),
    ] {
        let design = Design::load(source, 1).unwrap();
        let report = design.compare(&AtomicBool::new(false)).unwrap();
        let field = &report.fields[3];
        let d = &field.lines[1];
        near(departure(d, &d.fan[0]), edges[0]);
        near(departure(d, &d.fan[20]), edges[1]);
        for line in &field.lines {
            assert_eq!(departure(line, &line.fan[10]), Some(0.));
        }
        near(extent(field), peak);
        shared = shared.max(extent(field).unwrap());
    }
    // The crown F probe sets the limit, even when inspecting d.
    near(limit(shared), 250.);
}

fn aperture(front: Shape, radius_mm: f64, slope: f64) -> FieldReport {
    design(front, radius_mm, slope)
        .compare(&AtomicBool::new(false))
        .unwrap()
        .fields
        .remove(0)
}

fn design(front: Shape, radius_mm: f64, slope: f64) -> Design {
    let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
    p.surfaces.truncate(2);
    p.stop = p.surfaces[1].id.clone();
    for s in &mut p.surfaces {
        s.shape = Shape::Plane {};
        s.medium = Medium::Constant { index: 1. };
        s.gap = 10.;
    }
    p.surfaces[0].shape = front;
    p.surfaces[0].semi_diameter = radius_mm;
    p.surfaces[1].semi_diameter = 9.;
    p.object.beam_diameter = 16.;
    p.imaging.as_mut().unwrap().fields = vec![FieldSpec {
        angle_deg: slope.atan().to_degrees(),
        weight: 1.,
    }];
    Design::compile(p, 2).unwrap()
}

#[test]
fn a_clipped_chief_leaves_no_fan_even_with_transmitted_probes() {
    // Front y = stop y − 5 mm. Only targets from 1.6 through 8 mm pass.
    let field = aperture(Shape::Plane {}, 4.1, 0.5);
    let line = &field.lines[0];
    assert!(field.combined.unwrap().spot.current.is_some());
    assert_eq!(line.chief.status(), "clipped");
    assert_eq!(line.fan.iter().filter(|s| s.sensor_m.is_some()).count(), 9);
    assert!(line.fan.iter().all(|s| departure(line, s).is_none()));
    assert_eq!(extent(&field), None);
}

#[test]
fn unresolved_edges_leave_a_valid_central_fan() {
    // No index change. The 4.8 mm target clips, 5.6 mm misses even
    // the extended 5 mm cap. All surviving detector offsets equal stop y.
    let field = aperture(Shape::Sphere { radius: 5. }, 4.1, 0.);
    let line = &field.lines[0];
    assert!(field.combined.is_none() && field.unresolved_flux > 0.);
    assert_eq!(line.fan[16].status(), "clipped");
    assert_eq!(line.fan[17].status(), "aim_trace_miss");
    for (j, s) in line.fan.iter().enumerate() {
        if (5..=15).contains(&j) {
            near(departure(line, s), (j as f64 - 10.) * 800.);
        } else {
            assert_eq!(departure(line, s), None);
        }
    }
    near(extent(&field), 4000.);
}

#[test]
fn an_isolated_zero_is_data_even_if_every_area_sample_clips() {
    // Innermost area radius is 1 mm and fan spacing is 0.8 mm.
    let field = aperture(Shape::Plane {}, 0.4, 0.);
    assert_eq!(field.valid_flux, 0.);
    assert_eq!(extent(&field), Some(0.));
    near(extent(&field).and_then(limit), 1.);
}

#[test]
fn empty_chief_zero_and_gaps_render_differently() {
    use super::super::tests::{draw_frame, study};
    use eframe::egui::{Shape as Painted, vec2};
    use std::sync::Arc;

    let render = |s: &super::Study| {
        let (out, texts) = draw_frame(vec2(455., 565.), 1.25, |ui| {
            super::show(ui, s, None, 0, Some(0), "")
        });
        let tree = out.platform_output.accesskit_update.unwrap();
        let label = tree
            .nodes
            .iter()
            .filter_map(|(_, n)| n.label())
            .find(|name| name.starts_with("Current ray fan."))
            .unwrap()
            .to_owned();
        let ink = super::Symbol::for_line(s.design(), 0).ink();
        let segments = out
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Painted::LineSegment { points, stroke } if stroke.color == ink => Some(*points),
                _ => None,
            })
            .collect::<Vec<_>>();
        (texts, label, segments)
    };

    let missing = study(design(Shape::Plane {}, 4.1, 0.5));
    let (text, label, curves) = render(&missing);
    assert!(text.iter().any(|t| t == "No chief reference"));
    assert!(label.contains("Δy unavailable. 0 departures. Chiefs blocked 1, unresolved 0"));
    assert!(label.ends_with("Image-space chief angle unavailable."));
    assert!(text.iter().any(|t| t == "Chief angle  unavailable"));
    assert!(curves.is_empty());

    let zero = study(design(Shape::Plane {}, 0.4, 0.));
    let (text, label, curves) = render(&zero);
    assert!(!text.iter().any(|t| t == "No valid probes"));
    assert!(label.contains("Δy ±1 µm. 1 departure."));
    assert!(label.ends_with("Image-space chief angle 0°."));
    assert!(text.iter().any(|t| t == "Chief angle  0°"));
    assert!(curves.is_empty());

    let mut partial = study(design(Shape::Sphere { radius: 5. }, 4.1, 0.));
    let (_, label, curves) = render(&partial);
    assert!(label.contains("11 departures. Probes blocked 2, unresolved 8"));
    assert_eq!(curves.len(), 10);
    // With no index change the screen ordinate increases upward.
    assert!(curves.iter().all(|[a, b]| a.x < b.x && a.y > b.y));
    let spacing = curves[0][1].x - curves[0][0].x;

    // Insert a single unresolved probe between two surviving branches.
    let mut report = partial.design().compare(&AtomicBool::new(false)).unwrap();
    let probes = &mut report.fields[0].lines[0].fan;
    probes[8].aimed = probes[17].aimed;
    probes[8].sensor_m = None;
    probes[8].fan_y_m = None;
    partial.spots.report = Arc::new(report);
    let (_, label, curves) = render(&partial);
    assert!(label.contains("10 departures. Probes blocked 2, unresolved 9"));
    assert_eq!(curves.len(), 8);
    assert!(
        curves
            .iter()
            .all(|[a, b]| (b.x - a.x - spacing).abs() < 0.001)
    );
}

#[test]
fn same_name_fans_identify_the_two_detector_planes() {
    use super::super::tests::{draw_frame, study};
    let original = Design::load(ACHROMAT, 1).unwrap();
    let mut p = original.prescription().clone();
    p.surfaces.last_mut().unwrap().gap = 94.93885960995;
    let a = study(original);
    let b = study(Design::compile(p, 2).unwrap());
    for (width, scale) in [(455., 1.), (455., 1.5), (1230., 1.), (1230., 2.)] {
        let (output, text) = draw_frame(eframe::egui::vec2(width, 720.), scale, |ui| {
            super::show(ui, &b, Some(&a), 3, None, "");
        });
        let tree = output.platform_output.accesskit_update.unwrap();
        for z in ["103.39 mm", "102.93886 mm"] {
            let matches = |label: &str| label.contains("z  ") && label.ends_with(z);
            assert!(text.iter().any(|s| matches(s)), "{width} {text:?}");
            assert!(
                tree.nodes
                    .iter()
                    .any(|(_, n)| n.label().is_some_and(matches) || n.value().is_some_and(matches))
            );
        }
    }
}

#[test]
fn chief_heading_belongs_to_one_color_and_one_lens() {
    use super::super::tests::{draw_frame, study};
    use eframe::egui::{Shape as Painted, vec2};
    let a = study(Design::load(CROWN, 1).unwrap());
    let b = study(Design::load(ACHROMAT, 1).unwrap());
    for (width, zoom) in [(455., 1.), (455., 1.5), (1230., 2.)] {
        for (field, line, expected) in [
            (3, Some(0), vec!["+5.857672°", "+5.949292°"]),
            (3, Some(2), vec!["+5.859434°", "+5.946721°"]),
            (0, Some(1), vec!["-2.929996°", "-2.974007°"]),
            (1, Some(0), vec!["0°", "0°"]),
            (3, None, vec![]),
        ] {
            let (out, _) = draw_frame(vec2(width, 720.), zoom, |ui| {
                super::show(ui, &b, Some(&a), field, line, "");
            });
            let mut angles = Vec::new();
            let mut units = Vec::new();
            for item in &out.shapes {
                if let Painted::Text(t) = &item.shape {
                    let bounds = t.galley.rect.translate(t.pos.to_vec2());
                    if let Some(value) = t.galley.text().strip_prefix("Chief angle  ") {
                        angles.push((value, bounds.left()));
                    } else if t.galley.text() == "Δy (µm)" {
                        units.push(bounds.right());
                    }
                }
            }
            assert_eq!(units.len(), 2);
            assert_eq!(angles.len(), expected.len());
            for (i, value) in expected.into_iter().enumerate() {
                assert_eq!(angles[i].0, value);
                assert!(angles[i].1 > units[i] + 5.);
            }
        }
    }
}

#[test]
fn tiny_signed_chief_is_not_a_measured_zero() {
    let field = aperture(Shape::Plane {}, 4.1, -1e-10);
    assert_eq!(
        super::chief_reading(&field.lines[..1]).as_deref(),
        Some("-5.7296e-9°")
    );
}
