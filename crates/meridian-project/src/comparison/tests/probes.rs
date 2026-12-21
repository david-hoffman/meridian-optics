use super::*;

fn check_axial_rim(line: &LineReport, radius_m: f64, edge: &str, surface: Option<usize>) {
    assert_eq!(line.chief.status(), "transmitted");
    assert_eq!(line.fan.len(), 21);
    for (i, ray) in line.fan.iter().enumerate() {
        let rim = i == 0 || i == 20;
        let status = if rim { edge } else { "transmitted" };
        near(ray.target_m[1], radius_m * (i as f64 - 10.) / 10.);
        assert_eq!(ray.weight, 0.);
        assert_eq!(ray.status(), status, "fan index {i}");
        assert_eq!(ray.failed_surface(), if rim { surface } else { None });
        assert_eq!(ray.unresolved(), status == "aim_trace_miss");
        assert_eq!(ray.sensor_m.is_some(), status == "transmitted");
    }
}

fn axial_crown(rear_mm: f64, rings: usize) -> FieldReport {
    let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
    p.surfaces[2].semi_diameter = rear_mm;
    p.analysis.rings = rings;
    p.imaging
        .as_mut()
        .unwrap()
        .fields
        .retain(|f| f.angle_deg == 0.);
    Design::compile(p, 2)
        .unwrap()
        .compare(&AtomicBool::new(false))
        .unwrap()
        .fields
        .remove(0)
}

#[test]
fn rim_clipping_precedes_sampled_area_loss() {
    // I25 independent axial cutoffs 4.987096–4.987742 mm. At 32 and 64
    // rings 5√(1 − 0.5/N) is inside every cutoff. At 128 only the
    // last ring lies outside. Both zero-weight rim probes clip throughout.
    for (rings, passed) in [(32, 32), (64, 64), (128, 127)] {
        let field = axial_crown(4.925, rings);
        let flux = passed as f64 / rings as f64;
        assert_eq!(field.valid_flux, flux);
        assert_eq!(field.unresolved_flux, 0.);
        assert_eq!(field.lines.len(), 3);
        assert_eq!(
            probe_warning(&field.lines),
            (rings < 128).then_some(ProbeWarning {
                blocked: 6,
                unresolved: 0
            })
        );
        for line in &field.lines {
            assert_eq!(line.valid_flux, flux);
            assert_eq!(line.status_counts["transmitted"], passed * 16);
            assert_eq!(
                line.status_counts.get("clipped").copied().unwrap_or(0),
                (rings - passed) * 16
            );
            check_axial_rim(line, 0.005, "clipped", Some(2));
        }
    }
}

#[test]
fn clear_and_color_selective_rims_have_identical_sampled_spots() {
    // tools/achromat_reference.py trace at stop y = ±5 mm hits rear
    // radii 4.937123237, 4.937566043, 4.937763838 mm in F,d,C order.
    let clear = axial_crown(8., 32);
    let selective = axial_crown(4.9374, 32);
    assert_eq!(clear.valid_flux, 1.);
    assert_eq!(selective.valid_flux, 1.);
    assert_eq!(probe_warning(&clear.lines), None);
    assert_eq!(probe_warning(&selective.lines[..1]), None);
    assert_eq!(
        probe_warning(&selective.lines),
        Some(ProbeWarning {
            blocked: 4,
            unresolved: 0
        })
    );
    assert_eq!(
        clear.combined.unwrap().spot.current,
        selective.combined.unwrap().spot.current
    );
    for i in 0..3 {
        let a = &clear.lines[i];
        let b = &selective.lines[i];
        check_axial_rim(a, 0.005, "transmitted", None);
        if i == 0 {
            check_axial_rim(b, 0.005, "transmitted", None);
        } else {
            check_axial_rim(b, 0.005, "clipped", Some(2));
        }
        assert_eq!(b.status_counts["transmitted"], 512);
        assert!(b.failures.is_empty());
    }
}

#[test]
fn unresolved_rim_aims_do_not_invalidate_the_area_measurement() {
    // No refraction. 5.01√(63/64) = 4.970705 mm clears the front
    // aperture, but ±5.01 mm misses even its extended R=5 mm sphere.
    let mut p = aperture_test(true).prescription().clone();
    p.surfaces[0].semi_diameter = 4.99;
    p.object.beam_diameter = 10.02;
    p.analysis.rings = 32;
    p.analysis.azimuths = 16;
    let design = Design::compile(p, 3).unwrap();
    let report = design.compare(&AtomicBool::new(false)).unwrap();
    let field = &report.fields[0];
    assert_eq!(field.valid_flux, 1.);
    assert_eq!(field.unresolved_flux, 0.);
    assert!(field.combined.unwrap().spot.current.is_some());
    let warning = probe_warning(&field.lines).unwrap();
    assert_eq!(
        warning,
        ProbeWarning {
            blocked: 0,
            unresolved: 6
        }
    );
    assert_eq!(warning.to_string(), "6 unresolved fan probes");
    for line in &field.lines {
        assert_eq!(line.status_counts["transmitted"], 512);
        assert!(line.failures.is_empty());
        check_axial_rim(line, 0.00501, "aim_trace_miss", Some(0));
    }
}

#[test]
fn absent_departures_do_not_classify_probe_outcomes() {
    let mut field = axial_crown(8., 32);
    let line = &mut field.lines[0];
    let blocked = axial_crown(4.925, 32).lines[0].fan[0];
    // Simulate a blocked chief and central probe, with a separate
    // unresolved aim at one edge. The other 19 raw traces still transmit.
    line.chief = blocked;
    line.fan[10].aimed = blocked.aimed;
    line.fan[10].sensor_m = None;
    line.fan[0].aimed = Err(AimError::Singular);
    line.fan[0].sensor_m = None;
    for sample in &mut line.fan {
        sample.fan_y_m = None;
    }
    let warning = probe_warning(&field.lines).unwrap();
    assert_eq!(
        warning.to_string(),
        "1 blocked fan probe, 1 unresolved fan probe"
    );
}
