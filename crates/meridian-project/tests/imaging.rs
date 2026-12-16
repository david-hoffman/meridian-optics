use meridian_core::glass;
use meridian_project::Design;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;

const EXAMPLE: &str = include_str!("../../../examples/achromat.json");

#[test]
fn line_identity_is_pinned_and_preserved() {
    let d = Design::load(EXAMPLE, 8).unwrap();
    assert_eq!(d.imaging().unwrap().reference_line, 1);
    assert_eq!(d.system(), d.system_at(1));
    for (i, w) in d.wavelengths().iter().enumerate() {
        assert_eq!(
            d.system_at(i).surfaces()[2].n_after,
            glass::N_F2.index(w.value).unwrap()
        );
        assert_eq!(
            d.system_at(i).surfaces()[1].n_after,
            glass::N_BK7.index(w.value).unwrap()
        );
    }
    let copy = Design::load(d.to_json(), 9).unwrap();
    assert_eq!(copy.to_json(), d.to_json());
    assert_eq!(copy.system_at(2), d.system_at(2));
    assert!(d.analyze(&[], &AtomicBool::new(false)).is_err());
}

#[test]
fn reject_unsafe_spectral_requests_before_tracing() {
    for (pointer, value, field) in [
        ("/imaging/reference_line", json!(3), "reference_line"),
        ("/imaging/fields", json!([]), "imaging.fields"),
        ("/imaging/fields/0/weight", json!(0), "weight"),
        ("/imaging/fields/0/angle_deg", json!(90), "angle_deg"),
        ("/object/kind", json!("collimated_on_axis"), "object.kind"),
        ("/object/beam_diameter", json!(11), "beam_diameter"),
        ("/wavelengths/1/value", json!(350), "row 3, medium"),
        (
            "/surfaces/1/medium/source_sha256",
            json!("not-the-record"),
            "row 2, medium",
        ),
        ("/surfaces/2/medium/name", json!("unknown"), "row 3, medium"),
        ("/analysis/rings", json!(32768), "analysis"),
        ("/schema/minor", json!(0), "schema.minor"),
        ("/schema/minor", json!(2), "schema.minor"),
    ] {
        let mut input: Value = serde_json::from_str(EXAMPLE).unwrap();
        *input.pointer_mut(pointer).unwrap() = value;
        let err = Design::load(&input.to_string(), 1).unwrap_err();
        assert!(err.to_string().contains(field), "{pointer} -> {err}");
    }
}
