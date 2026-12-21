use meridian_project::{
    Design,
    schema::{FieldSpec, Medium, Shape},
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::AtomicBool,
};

const CROWN: &str = include_str!("../../../examples/crown.json");
const SINGLET: &str = include_str!("../../../examples/singlet.json");

fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_meridian"))
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("meridian-focus-invalid-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn input(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    fn design(&self, name: &str, design: &Design) -> PathBuf {
        self.input(name, design.to_json())
    }

    fn focus(&self, input: &Path, criterion: &str, output: Option<&Path>) -> Output {
        let mut cmd = command();
        cmd.arg("focus")
            .arg(input)
            .arg("--criterion")
            .arg(criterion);
        if let Some(path) = output {
            cmd.arg("--out").arg(path);
        }
        cmd.output().unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn rejected(run: Output) {
    assert!(!run.status.success(), "unexpected successful focus command");
    assert!(run.status.code().is_some_and(|code| code != 0));
    assert!(run.stdout.is_empty(), "rejected command wrote to stdout");
    assert!(!run.stderr.is_empty(), "no diagnostic for rejected request");
}

fn dark_v10() -> Design {
    let mut p = Design::load(SINGLET, 1).unwrap().prescription().clone();
    p.surfaces.last_mut().unwrap().semi_diameter = 0.001;
    let design = Design::compile(p, 2).unwrap();
    assert_eq!(
        design
            .analyze(&[], &AtomicBool::new(false))
            .unwrap()
            .report
            .spot
            .transmitted,
        0
    );
    design
}

fn dark_v11() -> Design {
    let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
    p.surfaces.last_mut().unwrap().semi_diameter = 0.001;
    let design = Design::compile(p, 2).unwrap();
    let (report, gap) = design.compare_with_focus(&AtomicBool::new(false)).unwrap();
    assert_eq!(report.valid_flux, 0.0);
    assert_eq!(report.unresolved_flux, 0.0);
    for line in report.fields.iter().flat_map(|field| &field.lines) {
        assert_eq!(line.status_counts["clipped"], 512);
    }
    assert_eq!(gap, None);
    design
}

// The 2 mm beam clears the hemisphere. Its unused rim reaches 10 mm
// beyond the vertex and the paraxial focus lies inside it.
fn inaccessible() -> Design {
    let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
    p.object.beam_diameter = 2.;
    p.surfaces[0].semi_diameter = 1.;
    p.surfaces[1].semi_diameter = 3.;
    p.surfaces[1].shape = Shape::Sphere { radius: 20. };
    p.surfaces[1].medium = Medium::Constant { index: 1.5 };
    p.surfaces[1].gap = 59.;
    p.surfaces[2].semi_diameter = 10.;
    p.surfaces[2].shape = Shape::Sphere { radius: 10. };
    p.surfaces[2].gap = 20.;
    p.imaging
        .as_mut()
        .unwrap()
        .fields
        .retain(|f| f.angle_deg == 0.);
    let d = Design::compile(p, 2).unwrap();
    let (report, best) = d.compare_with_focus(&AtomicBool::new(false)).unwrap();
    assert!(report.rms_radius_m.is_some());
    let bfl = report.first_order[1].focal.unwrap().bfl_m;
    assert!(bfl > 0. && !d.clears_optics(bfl));
    assert!(best.is_none());
    d
}

fn afocal_v11() -> Design {
    let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
    p.surfaces[1].shape = Shape::Plane {};
    p.surfaces[2].shape = Shape::Plane {};
    let design = Design::compile(p, 2).unwrap();
    let (report, gap) = design.compare_with_focus(&AtomicBool::new(false)).unwrap();
    assert!(report.first_order.iter().all(|line| line.focal.is_none()));
    assert_eq!(gap, None);
    design
}

fn unresolved_v11() -> Design {
    let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
    p.surfaces.truncate(2);
    p.stop = p.surfaces[1].id.clone();
    for s in &mut p.surfaces {
        s.shape = Shape::Plane {};
        s.medium = Medium::Constant { index: 1.0 };
        s.gap = 10.0;
    }
    p.surfaces[0].semi_diameter = 4.0;
    p.surfaces[1].semi_diameter = 8.0;
    p.surfaces[0].shape = Shape::Sphere { radius: 5.0 };
    p.object.beam_diameter = 16.0;
    p.analysis.rings = 64;
    p.analysis.azimuths = 8;
    p.imaging.as_mut().unwrap().fields = vec![FieldSpec {
        angle_deg: 0.0,
        weight: 1.0,
    }];
    let design = Design::compile(p, 2).unwrap();
    let (report, gap) = design.compare_with_focus(&AtomicBool::new(false)).unwrap();
    assert!(report.unresolved_flux > 0.0);
    assert_eq!(gap, None);
    design
}

#[test]
fn focus_rejects_unsupported_or_unsafe_requests_without_writing() {
    let dir = Scratch::new();
    let valid = dir.design("valid-crown.json", &Design::load(CROWN, 1).unwrap());

    // Grammar failures, including an unknown criterion against a real valid input.
    for args in [
        vec!["focus"],
        vec!["focus", "input.json"],
        vec!["focus", valid.to_str().unwrap(), "--criterion", "guess"],
        vec![
            "focus",
            valid.to_str().unwrap(),
            "--criterion",
            "rms",
            "--out",
        ],
        vec![
            "focus",
            valid.to_str().unwrap(),
            "--criterion",
            "paraxial",
            "--extra",
        ],
    ] {
        rejected(command().args(args).output().unwrap());
    }

    // A failed write must preserve an occupied target and reject input aliasing.
    let target = dir.0.join("occupied.json");
    let sentinel = b"keep this file byte for byte\n";
    fs::write(&target, sentinel).unwrap();
    rejected(dir.focus(&valid, "rms", Some(&target)));
    assert_eq!(fs::read(&target).unwrap(), sentinel);
    let before = fs::read(&valid).unwrap();
    rejected(dir.focus(&valid, "paraxial", Some(&valid)));
    assert_eq!(fs::read(&valid).unwrap(), before);

    let missing_parent = dir.0.join("missing/parent/focus.json");
    rejected(dir.focus(&valid, "rms", Some(&missing_parent)));
    assert!(!dir.0.join("missing").exists());
    let malformed = dir.input("malformed.json", "{not valid JSON");
    let malformed_bytes = fs::read(&malformed).unwrap();
    let malformed_output = dir.0.join("malformed-output.json");
    rejected(dir.focus(&malformed, "rms", Some(&malformed_output)));
    assert_eq!(fs::read(&malformed).unwrap(), malformed_bytes);
    assert!(!malformed_output.exists());

    // Verify each invalid optical case before asking the CLI to reject it.
    for (name, design, criterion) in [
        ("dark-v1.0", dark_v10(), "rms"),
        ("dark-v1.1", dark_v11(), "rms"),
        ("afocal-v1.1", afocal_v11(), "paraxial"),
        ("no-minimum", afocal_v11(), "rms"),
        ("inside-rim-rms", inaccessible(), "rms"),
        ("inside-rim-para", inaccessible(), "paraxial"),
        ("dark-v1.1-para", dark_v11(), "paraxial"),
        ("unresolved-v1.1", unresolved_v11(), "rms"),
        ("unresolved-para", unresolved_v11(), "paraxial"),
    ] {
        let input = dir.design(&format!("{name}.json"), &design);
        let original = fs::read(&input).unwrap();
        let output = dir.0.join(format!("{name}-output.json"));
        rejected(dir.focus(&input, criterion, Some(&output)));
        assert_eq!(
            fs::read(&input).unwrap(),
            original,
            "focus changed {input:?}"
        );
        assert!(!output.exists(), "failed focus created {output:?}");
    }
}

#[test]
fn study_choices_and_file_focus_share_the_same_limits() {
    use meridian_project::{
        focus::FocusCriterion::{Paraxial, Rms},
        worker::ImagingSnapshot,
    };
    for (design, rms, paraxial) in [
        (dark_v11(), "No transmitted", "No transmitted"),
        (unresolved_v11(), "Unresolved", "Unresolved"),
        (afocal_v11(), "No unique", "afocal"),
        (inaccessible(), "No unique", "clear"),
    ] {
        let snapshot = ImagingSnapshot::compute(design.into(), &AtomicBool::new(false)).unwrap();
        for (criterion, message) in [(Rms, rms), (Paraxial, paraxial)] {
            let err = snapshot.focus_gap_m(criterion).unwrap_err();
            assert!(err.to_string().contains(message), "{err}");
        }
    }
}
