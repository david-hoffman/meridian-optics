use meridian_core::{LAUNCH_Z, Ray, singlet, trace};
use meridian_project::Design;
use serde_json::{Value, json};

const SOURCE: &str = include_str!("../../../examples/singlet.json");

fn example() -> Value {
    serde_json::from_str(SOURCE).unwrap()
}

#[test]
fn compiled_singlet_has_stable_ids_and_matches_the_original_f64_trace() {
    let project = Design::load(SOURCE, 37).unwrap();
    assert_eq!(project.revision(), 37);
    assert_eq!(project.surface_id(1), "rear");
    assert_eq!(project.stop(), 0);
    assert_eq!(project.system().surfaces(), singlet());
    assert_eq!(project.launch_z_m(), LAUNCH_Z);
    assert_eq!(project.beam_diameter_m(), 0.010);
    assert!((project.gap_m() - 2.9 / 59.0).abs() < 1e-16);
    assert!((project.wavelengths()[0].value - 587.5618e-9).abs() < 1e-21);
    let positions = [[0.0, 0.0], [0.0, 0.005], [0.003, -0.004], [0.02, 0.0]];
    let rays = positions.map(|[x, y]| Ray {
        id: 2,
        position: [x, y, project.launch_z_m()],
        direction: [0.0, 0.0, 1.0],
    });
    let results = project.system().trace(&rays);
    for (got, expected) in results.iter().zip(trace(&singlet(), &positions).unwrap()) {
        assert_eq!(got.outcome, expected);
    }
}

#[test]
fn round_trip_preserves_binary_floats_weights_and_source_units() {
    let mut input = example();
    input["units"] = json!({"length":"m","wavelength":"um"});
    input["wavelengths"] = json!([
        {"value":0.4861327, "weight":0.10000000000000003},
        {"value":0.6562725, "weight":0.8999999999999999}
    ]);
    input["object"]["launch_z"] = json!(-0.01);
    input["surfaces"][0]["shape"] = json!({"kind":"plane"});
    input["surfaces"][1]["shape"]["radius"] = json!(-50.010000000000005);
    let project = Design::load(&input.to_string(), 1).unwrap();
    let text = project.to_json();
    let reopened = Design::load(text, 2).unwrap();
    assert_eq!(reopened.to_json(), text);
    assert_eq!(reopened.prescription(), project.prescription());
    assert_eq!(reopened.system().surfaces()[0].radius, None);
    assert_eq!(reopened.system().surfaces()[1].vertex_z, 5.0);
    assert_eq!(reopened.wavelengths()[0].weight, 0.10000000000000003);
    assert_eq!(reopened.wavelengths()[1].value, 0.6562725 * 1e-6);
    assert_eq!(
        reopened.system().surfaces()[1].radius,
        Some(-50.010000000000005)
    );
}

#[test]
fn rejects_invalid_files_with_field_and_one_based_row() {
    for (pointer, value, expected) in [
        ("/schema/major", json!(2), "schema.major"),
        ("/schema/minor", json!(1), "schema.minor"),
        ("/units/length", json!(""), "units.length"),
        ("/coordinates", json!("other"), "coordinates"),
        ("/name", json!(" "), "name"),
        ("/object/kind", json!("finite"), "object.kind"),
        ("/object/beam_diameter", json!(0), "object.beam_diameter"),
        ("/object/launch_z", json!(0), "object.launch_z"),
        ("/stop", json!("missing"), "stop"),
        ("/surfaces", json!([]), "surfaces"),
        ("/sensor/id", json!("rear"), "sensor.id"),
        ("/surfaces/1/id", json!("front"), "row 2, id"),
        ("/surfaces/0/id", json!("=abc"), "row 1, id"),
        ("/surfaces/0/gap", json!(0), "row 1, gap"),
        ("/surfaces/0/gap", json!(1), "row 1, gap"),
        ("/surfaces/0/gap", json!("oops"), "row 1, gap"),
        ("/surfaces/0/medium/index", json!(-1), "row 1, medium.index"),
        ("/surfaces/0/shape/radius", json!(8), "row 1, shape.radius"),
        ("/surfaces/1/shape/radius", json!(0), "row 2, shape.radius"),
        (
            "/surfaces/1/semi_diameter",
            json!(-2),
            "row 2, semi_diameter",
        ),
        (
            "/surfaces/1/shape",
            json!({"kind":"plane","radius":1}),
            "row 2, shape",
        ),
        (
            "/surfaces/1/shape",
            json!({"kind":"asphere"}),
            "row 2, shape",
        ),
        ("/wavelengths", json!([]), "wavelengths"),
        ("/wavelengths/0/value", json!(0), "wavelengths[0].value"),
        ("/wavelengths/0/weight", json!(-2), "wavelengths[0].weight"),
        ("/analysis/rings", json!(0), "analysis.rings"),
        ("/analysis/azimuths", json!(2), "analysis.azimuths"),
        ("/analysis/rings", json!(usize::MAX), "analysis.rings"),
    ] {
        let mut input = example();
        *input.pointer_mut(pointer).unwrap() = value;
        let err = Design::load(&input.to_string(), 1).unwrap_err();
        assert!(
            err.to_string().contains(expected),
            "{pointer}: {err}, expected {expected}"
        );
    }
}

#[test]
fn reject_ambiguous_trailing_malformed_and_extreme_inputs() {
    for bad in [
        format!("{SOURCE} {{}}"),
        SOURCE.replace("49.152542372881356", "NaN"),
        SOURCE.replace("49.152542372881356", "1e999"),
        SOURCE.replace("49.152542372881356", "1e-310"),
        SOURCE.replace("\"gap\": 5,", "\"gap\": 4, \"gap\": 5,"),
        SOURCE.replace("\"gap\": 5,", "\"gap\": 5, \"slip\": 2,"),
        SOURCE.replace("\"stop\"", "\"other\":false,\"stop\""),
    ] {
        assert!(Design::load(&bad, 9).is_err(), "accepted {bad}");
    }
}

#[test]
fn checks_launch_and_sensor_against_sag_not_just_vertices() {
    let mut input = example();
    input["surfaces"][0]["shape"]["radius"] = json!(-50);
    assert!(
        Design::load(&input.to_string(), 0)
            .unwrap_err()
            .to_string()
            .contains("launch_z")
    );
    input["object"]["launch_z"] = json!(-2);
    assert!(Design::load(&input.to_string(), 0).is_ok());
    input["surfaces"][1]["shape"]["radius"] = json!(50);
    input["surfaces"][1]["gap"] = json!(1);
    assert!(
        Design::load(&input.to_string(), 0)
            .unwrap_err()
            .to_string()
            .contains("row 2, gap")
    );
}

#[test]
fn serialized_prescriptions_must_fit_the_reader_limit() {
    use meridian_project::MAX_BYTES;
    let compact = SOURCE.replace(
        "Meridian synthetic constant-index example",
        &"x".repeat(MAX_BYTES - SOURCE.len()),
    );
    assert!(compact.len() < MAX_BYTES);
    assert!(
        Design::load(&compact, 0)
            .unwrap_err()
            .to_string()
            .contains("8 MiB")
    );
}

#[test]
fn real_focus_must_clear_the_entire_rear_cap() {
    use std::sync::atomic::AtomicBool;
    let mut input = example();
    input["object"]["beam_diameter"] = json!(2);
    input["surfaces"][0]["semi_diameter"] = json!(3);
    input["surfaces"][0]["shape"]["radius"] = json!(20);
    input["surfaces"][0]["gap"] = json!(59);
    input["surfaces"][1]["shape"]["radius"] = json!(10);
    input["surfaces"][1]["gap"] = json!(20);
    let design = Design::load(&input.to_string(), 99).unwrap();
    let run = design.analyze(&[0, 2047], &AtomicBool::new(false)).unwrap();
    assert_eq!(run.report.revision, 99);
    assert_eq!(run.report.spot.transmitted, 2048);
    assert_eq!(
        run.results
            .iter()
            .filter(|ray| !ray.path.is_empty())
            .count(),
        2
    );
    // The mathematical minimum for this narrow beam is inside the unsampled rim.
    let unconstrained =
        meridian_core::spot::analyze(&run.results, &run.pupil.weights, 0.059, 0.020).unwrap();
    assert!(unconstrained.best.unwrap().gap_m < 0.010);
    assert!(run.report.spot.best.is_none());
}

#[test]
fn cancelled_job_and_failed_export_do_not_publish_results() {
    use std::sync::atomic::AtomicBool;
    let project = Design::load(SOURCE, 42).unwrap();
    let cancel = AtomicBool::new(true);
    assert!(project.analyze(&[], &cancel).is_err());
    let path = std::env::temp_dir().join(format!("cancel-meridian-{}", std::process::id()));
    assert!(project.export(&path, &cancel).is_err());
    assert!(!path.exists());
}

#[test]
fn keys_and_string_tags_are_mandatory_even_when_serde_accepts_other_forms() {
    let mut input = example();
    input["units"] = json!(["mm", "nm"]);
    assert!(Design::load(&input.to_string(), 1).is_err());
    input["units"] = json!({"length":{"mm":null},"wavelength":"nm"});
    assert!(Design::load(&input.to_string(), 1).is_err());
    let mut input = example();
    input["surfaces"][0] =
        json!(["front", {"kind":"sphere","radius":50},10,5,{"kind":"constant","index":1.5}]);
    assert!(
        Design::load(&input.to_string(), 1)
            .unwrap_err()
            .to_string()
            .contains("row 1")
    );
    let mut input = example();
    input["surfaces"][0]["medium"]["index"] = json!("1.5");
    assert!(
        Design::load(&input.to_string(), 1)
            .unwrap_err()
            .to_string()
            .contains("row 1, medium.index")
    );
}

// Independent axial conjugates in docs/first-order.md. Exercise the actual
// placement action, including conversion from SI back to the source unit.
fn check_paraxial(input: &Value, expected_mm: Option<f64>) {
    let mut editor = meridian_project::editor::Editor::load(&input.to_string(), 1).unwrap();
    if let Some(mm) = expected_mm {
        assert!(editor.set_paraxial_focus().unwrap());
        let gap = editor.design().gap_m();
        assert!(
            (gap - mm * 1e-3).abs() < 1e-14,
            "{gap} m vs {mm} mm, {input}"
        );
    } else {
        assert!(editor.set_paraxial_focus().is_err(), "{input}");
        assert!(!editor.can_undo());
    }
}

#[test]
fn paraxial_placement_uses_the_signed_back_focus_in_the_image_medium() {
    for (spacing, rear_radius, index, expected_mm) in [
        (5, -50, 1.25, Some(7250. / 89.)), // immersed
        (200, -100, 1., None),             // positive EFL, virtual focus
        (450, -100, 1., None),             // afocal
        (500, -100, 1., Some(1400.)),      // negative EFL, forward focus
    ] {
        let mut input = example();
        input["surfaces"][0]["gap"] = json!(spacing);
        input["surfaces"][1]["shape"]["radius"] = json!(rear_radius);
        input["surfaces"][1]["medium"]["index"] = json!(index);
        check_paraxial(&input, expected_mm);
    }
}

#[test]
fn paraxial_placement_must_clear_the_wider_front_rim() {
    // The front rim lies at z = 90 mm. A spacing change d moves the
    // absolute detector position by 5d/6, even though the BFL falls by d/6.
    for (unit, scale) in [("m", 0.001), ("mm", 1.), ("um", 1000.)] {
        let mut input = example();
        input["units"]["length"] = json!(unit);
        input["object"]["launch_z"] = json!(-scale);
        input["object"]["beam_diameter"] = json!(scale);
        let front = &mut input["surfaces"][0];
        front["shape"]["radius"] = json!(225. * scale);
        front["semi_diameter"] = json!(180. * scale);
        front["medium"]["index"] = json!(6);
        let rear = &mut input["surfaces"][1];
        rear["shape"] = json!({"kind":"plane"});
        rear["semi_diameter"] = json!(5. * scale);
        rear["gap"] = json!(100. * scale);
        for d in [-1e-9, 0., 1e-9] {
            input["surfaces"][0]["gap"] = json!((54. + d) * scale);
            check_paraxial(&input, (d > 0.).then_some(36. - d / 6.));
        }
    }
}
