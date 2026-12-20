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

#[test]
fn glass_trial_replaces_only_the_named_outgoing_medium() {
    use meridian_project::schema::Medium;
    let mut p = Design::load(EXAMPLE, 0).unwrap().prescription().clone();
    p.name = "N-F2 · N-BK7".into();
    p.surfaces[2].id = "flint-2".into();
    p.imaging.as_mut().unwrap().fields[1].angle_deg = -0.;
    let original = Design::compile(p.clone(), 12).unwrap();
    let before = original.to_json().to_owned();
    // Adjacent identical media are legal. A change at flint-2 must not
    // rewrite the first glass even when the title also names both records.
    let next = &glass::N_BK7;
    let trial = original
        .trial_glass("flint-2", next.name, next.source_sha256, 13)
        .unwrap();
    p.surfaces[2].medium = Medium::Glass {
        name: next.name.into(),
        source_sha256: next.source_sha256.into(),
    };
    assert_eq!(trial.revision(), 13);
    assert_eq!(
        trial.to_json(),
        serde_json::to_string_pretty(&p).unwrap() + "\n"
    );
    let reopened = Design::load(trial.to_json(), 1).unwrap();
    assert_eq!(reopened.to_json(), trial.to_json());
    for (i, line) in original.wavelengths().iter().enumerate() {
        let mut expected = original.system_at(i).surfaces().to_vec();
        assert_eq!(expected[2].n_after, glass::N_F2.index(line.value).unwrap());
        expected[2].n_after = next.index(line.value).unwrap();
        assert_eq!(trial.system_at(i).surfaces(), expected);
        assert_eq!(reopened.system_at(i), trial.system_at(i));
    }
    let back = reopened
        .trial_glass("flint-2", glass::N_F2.name, glass::N_F2.source_sha256, 2)
        .unwrap();
    assert_eq!(back.to_json(), before);
    assert_eq!(original.to_json(), before);
    assert_eq!(original.revision(), 12);
}

#[test]
fn glass_trial_requires_an_existing_glass_and_a_different_pinned_record() {
    let d = Design::load(EXAMPLE, 1).unwrap();
    let bk = &glass::N_BK7;
    let f2 = &glass::N_F2;
    for (id, name, digest, message) in [
        ("", f2.name, f2.source_sha256, "surface.id"),
        ("Front", f2.name, f2.source_sha256, "surface.id"),
        ("detector", f2.name, f2.source_sha256, "surface.id"),
        ("aperture", f2.name, f2.source_sha256, "row 1, medium"),
        ("rear", f2.name, f2.source_sha256, "row 4, medium"),
        ("front", "n-f2", f2.source_sha256, "unknown glass name"),
        ("front", f2.name, bk.source_sha256, "source SHA-256"),
        ("front", bk.name, "", "source SHA-256"),
        ("front", bk.name, bk.source_sha256, "already"),
    ] {
        let error = d.trial_glass(id, name, digest, 2).unwrap_err();
        assert!(error.to_string().contains(message), "{id} {name}: {error}");
    }
    let legacy = Design::load(include_str!("../../../examples/singlet.json"), 1).unwrap();
    let err = legacy
        .trial_glass("front", f2.name, f2.source_sha256, 2)
        .unwrap_err();
    assert!(err.to_string().contains("1.1"), "{err}");
    // A validated Design cannot contain duplicate row identities.
    let mut duplicate = d.prescription().clone();
    duplicate.surfaces[2].id = "front".into();
    assert!(
        Design::compile(duplicate, 1)
            .unwrap_err()
            .to_string()
            .contains("row 3, id")
    );
}

#[test]
fn glass_trial_revalidates_even_a_nonreference_line_in_declared_units() {
    let crown = Design::load(include_str!("../../../examples/crown.json"), 1).unwrap();
    let mut p = crown.prescription().clone();
    p.wavelengths[2].value = 350.; // Within N-BK7, below N-F2.
    let source = Design::compile(p, 2).unwrap();
    let f2 = &glass::N_F2;
    let err = source
        .trial_glass("front", f2.name, f2.source_sha256, 3)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("row 2, medium") && err.contains("N-F2") && err.contains("350"),
        "{err}"
    );
    assert_eq!(
        source.system_at(2).surfaces()[1].n_after,
        glass::N_BK7.index(source.wavelengths()[2].value).unwrap()
    );
}

#[test]
fn glass_trial_checks_the_whole_band_in_each_wavelength_unit() {
    use meridian_project::schema::WavelengthUnit;
    let crown = Design::load(include_str!("../../../examples/crown.json"), 1).unwrap();
    let f2 = &glass::N_F2;
    for (unit, min, max, below) in [
        (WavelengthUnit::M, 365e-9, 2500e-9, 364.99e-9),
        (WavelengthUnit::Um, 0.365, 2.5, 0.36499),
        (WavelengthUnit::Nm, 365., 2500., 364.99),
    ] {
        let mut p = crown.prescription().clone();
        p.units.wavelength = unit;
        for (line, value) in p.wavelengths.iter_mut().zip([max, min, max]) {
            line.value = value;
        }
        let source = Design::compile(p.clone(), 1).unwrap();
        let trial = source
            .trial_glass("front", f2.name, f2.source_sha256, 2)
            .unwrap();
        assert_eq!(trial.wavelengths(), source.wavelengths());
        for i in 0..p.wavelengths.len() {
            let mut invalid = p.clone();
            invalid.wavelengths[i].value = below;
            let design = Design::compile(invalid, 3).unwrap();
            assert!(
                design
                    .trial_glass("front", f2.name, f2.source_sha256, 4)
                    .is_err()
            );
        }
    }
}

#[test]
fn glass_trial_at_the_original_detector_matches_independent_rays() {
    // Independent source-decimal trace. Reproduce to 1 pm using the
    // separate ray construction in tools/test_achromat.py (see docs/glass.md).
    for (input, id, glass, rms_um, color_mm) in [
        (
            include_str!("../../../examples/crown.json"),
            "front",
            &glass::N_F2,
            731.698682762078,
            -2.241087882697115,
        ),
        (
            EXAMPLE,
            "cement",
            &glass::N_BK7,
            801.952480740363,
            -1.243707638919382,
        ),
    ] {
        let original = Design::load(input, 1).unwrap();
        let trial = original
            .trial_glass(id, glass.name, glass.source_sha256, 2)
            .unwrap();
        let run = trial.compare(&AtomicBool::new(false)).unwrap();
        assert_eq!((run.valid_flux, run.unresolved_flux), (1., 0.));
        assert!((run.rms_radius_m.unwrap() - rms_um * 1e-6).abs() < 1e-12);
        assert!((run.axial_color_m.unwrap() - color_mm * 1e-3).abs() < 1e-12);
    }
}
