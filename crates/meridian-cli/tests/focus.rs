//! I29. Targets from the independent three-plane projections in docs/common-focus.md.
#![cfg(unix)]

use meridian_project::{
    Design,
    schema::{LengthUnit, Prescription, Shape},
};
use std::{fs, process::Command};

const CROWN: &str = include_str!("../../../examples/crown.json");
const ACHROMAT: &str = include_str!("../../../examples/achromat.json");
const SINGLET: &str = include_str!("../../../examples/singlet.json");

fn lens(text: &str) -> Prescription {
    Design::load(text, 1).unwrap().prescription().clone()
}

fn check(p: Prescription, criterion: &str, gap_mm: f64, labels: &[&str]) {
    let parent = std::env::temp_dir().join(format!(
        "meridian-focus-{}-{}",
        std::process::id(),
        std::thread::current().name().unwrap()
    ));
    fs::create_dir(&parent).unwrap();
    let input = parent.join("Source.json");
    let output = parent.join("Après focus.json");
    let original = Design::compile(p.clone(), 1).unwrap();
    fs::write(&input, original.to_json()).unwrap();

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_meridian"));
    cmd.arg("focus")
        .arg(&input)
        .args(["--criterion", criterion]);
    let preview = cmd.output().unwrap();
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let text = String::from_utf8(preview.stdout).unwrap();
    for label in labels {
        assert!(text.contains(label), "{label:?} missing in {text}");
    }
    assert_eq!(fs::read_dir(&parent).unwrap().count(), 1);
    assert_eq!(fs::read_to_string(&input).unwrap(), original.to_json());
    let save = cmd.arg("--out").arg(&output).output().unwrap();
    assert!(
        save.status.success(),
        "{}",
        String::from_utf8_lossy(&save.stderr)
    );
    let saved = String::from_utf8(save.stdout).unwrap();
    // The preview and copy must describe exactly the same old and new radii.
    assert_eq!(
        text.lines().skip(1).collect::<Vec<_>>(),
        saved.lines().skip(1).collect::<Vec<_>>()
    );
    let copy = Design::load(&fs::read_to_string(output).unwrap(), 2).unwrap();
    let mut expected = p;
    expected.surfaces.last_mut().unwrap().gap = copy.prescription().surfaces.last().unwrap().gap;
    assert_eq!(copy.prescription(), &expected);
    assert!(
        (copy.gap_m() * 1e3 - gap_mm).abs() < 1e-9,
        "wrong detector at {} m",
        copy.gap_m()
    );
    assert_eq!(fs::read_to_string(input).unwrap(), original.to_json());
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn saved_examples_and_the_clipped_rear_rim() {
    check(
        lens(CROWN),
        "rms",
        97.844008861947,
        &["35.102553", "29.214236", "25.022263"],
    );
    check(
        lens(CROWN),
        "paraxial",
        98.672624564072,
        &["587.5618 nm", "41.542039"],
    );
    check(
        lens(ACHROMAT),
        "rms",
        94.938859609950,
        &["27.672308", "22.544605", "16.171711"],
    );
    check(
        lens(ACHROMAT),
        "paraxial",
        95.368450026491,
        &["27.234978", "1.375004"],
    );
    let mut clipped = lens(CROWN);
    clipped.surfaces.last_mut().unwrap().semi_diameter = 4.925;
    check(
        clipped,
        "rms",
        97.856504217685,
        &["6 blocked fan probes", "refine pupil sampling", "28.895377"],
    );
}

#[test]
fn no_axis_custom_weights_and_blue_reference() {
    let mut p = lens(ACHROMAT);
    let img = p.imaging.as_mut().unwrap();
    img.fields.retain(|f| matches!(f.angle_deg, -3.0 | 6.0));
    img.fields[1].weight = 3.;
    img.reference_line = 0;
    for (line, w) in p.wavelengths.iter_mut().zip([2., 1., 3.]) {
        line.weight = w;
    }
    check(
        p.clone(),
        "rms",
        94.189363124199,
        &[
            "Field -3° · weight 1 · 100.000% sampled transmission · 14.506914",
            "Field +6° · weight 3 · 100.000% sampled transmission · 57.540355",
            "50.356549",
            "26.144685",
            "30.934853",
            "24.339358",
        ],
    );
    check(
        p,
        "paraxial",
        95.418575539434,
        &[
            "Paraxial focus at 486.1327 nm",
            "51.234743",
            "15.395976",
            "58.489200",
        ],
    );
}

#[test]
fn constant_index_launch_uses_declared_file_units() {
    for target in [LengthUnit::M, LengthUnit::Mm, LengthUnit::Um] {
        let mut p = lens(SINGLET);
        let factor = p.units.length.metres() / target.metres();
        p.units.length = target;
        p.object.launch_z *= factor;
        p.object.beam_diameter *= factor;
        for s in &mut p.surfaces {
            s.gap *= factor;
            s.semi_diameter *= factor;
            if let Shape::Sphere { radius } = &mut s.shape {
                *radius *= factor;
            }
        }
        check(
            p.clone(),
            "rms",
            48.625407767102,
            &["39.262813", "13.108175"],
        );
        check(p, "paraxial", 2900. / 59., &["49.152542", "0°"]);
    }
}

#[test]
fn a_dark_field_does_not_shift_the_lit_fields_minimum() {
    let mut p = lens(CROWN);
    p.object.beam_diameter = 1.;
    p.surfaces[1].semi_diameter = 0.6;
    p.imaging
        .as_mut()
        .unwrap()
        .fields
        .retain(|f| f.angle_deg == 0.);
    let axial = Design::compile(p.clone(), 1)
        .unwrap()
        .compare_with_focus(&std::sync::atomic::AtomicBool::new(false))
        .unwrap()
        .1
        .unwrap();
    // At z = 1 mm the lowest 60° ray is above √3 − 0.5 mm.
    p.imaging
        .as_mut()
        .unwrap()
        .fields
        .push(meridian_project::schema::FieldSpec {
            angle_deg: 60.,
            weight: 4.,
        });
    check(
        p,
        "rms",
        axial * 1e3,
        &["Field +60° · weight 4 · 0.000% sampled transmission · dark → dark"],
    );
}
