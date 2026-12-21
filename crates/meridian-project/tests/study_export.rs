use meridian_core::Cancelled;
use meridian_project::{Design, comparison::SamplingMismatch, worker::ImagingSnapshot};
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

const CROWN: &str = include_str!("../../../examples/crown.json");
const ACHROMAT: &str = include_str!("../../../examples/achromat.json");
static RUN: AtomicBool = AtomicBool::new(false);

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static SERIAL: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "meridian-study-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn snapshot(text: &str) -> ImagingSnapshot {
    ImagingSnapshot::compute(Arc::new(Design::load(text, 7).unwrap()), &RUN).unwrap()
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

// The desktop mutation tests need an authentic export, including the
// combined metrics table. The Python caller owns the fresh destination.
#[test]
#[ignore = "run by tools/test_desktop_pair.py in a temporary directory"]
fn export_desktop_pair() {
    let destination = PathBuf::from(std::env::var_os("MERIDIAN_DESKTOP_PAIR").unwrap());
    snapshot(ACHROMAT)
        .export_study(&destination, Some(&snapshot(CROWN)), 3, Some(0), &RUN)
        .unwrap();
}

// I38. Match the I36 study with the saved detector pinned and +6° C selected.
#[test]
#[ignore = "requires MERIDIAN_FOCUSED_PAIR in a fresh temporary directory"]
fn export_focused_pair() {
    use meridian_project::{focus::FocusCriterion, schema::FieldSpec};

    let destination = PathBuf::from(std::env::var_os("MERIDIAN_FOCUSED_PAIR").unwrap());
    let mut input = Design::load(ACHROMAT, 7).unwrap().prescription().clone();
    let imaging = input.imaging.as_mut().unwrap();
    imaging.fields = vec![
        FieldSpec {
            angle_deg: -3.,
            weight: 1.,
        },
        FieldSpec {
            angle_deg: 6.,
            weight: 3.,
        },
    ];
    imaging.reference_line = 0; // F supplies the ideal image height.
    for (line, weight) in input.wavelengths.iter_mut().zip([2., 1., 3.]) {
        line.weight = weight;
    }

    let original = Arc::new(Design::compile(input, 8).unwrap());
    let reference = ImagingSnapshot::compute(original, &RUN).unwrap();
    let gap_m = reference.focus_gap_m(FocusCriterion::Rms).unwrap();
    let trial = reference.design().trial_detector(gap_m, 9).unwrap();
    let current = ImagingSnapshot::compute(Arc::new(trial), &RUN).unwrap();
    current
        .export_study(&destination, Some(&reference), 1, Some(2), &RUN)
        .unwrap();
}

#[test]
fn exported_roles_reproduce_the_cli_without_changing_the_detector_or_sample_set() {
    let scratch = Scratch::new();
    let pair = scratch.0.join("Two lenses · 同");
    let a = snapshot(CROWN);
    let b = snapshot(ACHROMAT);
    b.export_study(&pair, Some(&a), 3, Some(0), &RUN).unwrap();
    let manifest = read(&pair.join("study.json"));
    assert_eq!(manifest["format"], "meridian-study-1");
    assert_eq!(manifest["index_base"], 0);
    assert_eq!(manifest["field"], 3);
    assert_eq!(manifest["line"], 0);
    for (role, input) in [("reference", CROWN), ("current", ACHROMAT)] {
        let path = pair.join(manifest[role].as_str().unwrap());
        let expected = Design::load(input, 7).unwrap();
        let cli = scratch.0.join(role);
        expected.export_comparison(&cli, &RUN).unwrap();
        assert_eq!(path, pair.join(role).join("summary.json"));
        assert_eq!(read(&path)["revision"], 7);
        let embedded = Design::load(&manifest["inputs"][role].to_string(), 1).unwrap();
        assert_eq!(embedded.to_json(), expected.to_json());
        for name in ["prescription.json", "summary.json", "rays.csv"] {
            let from = fs::read(cli.join(name)).unwrap();
            let to = fs::read(pair.join(role).join(name)).unwrap();
            assert!(from == to, "Mismatch in {role} {name}");
        }
        let rays = fs::read_to_string(pair.join(role).join("rays.csv")).unwrap();
        assert_eq!(rays.lines().count(), 1 + 4 * 3 * (512 + 1 + 21));
    }
    let csv = fs::read_to_string(pair.join(manifest["metrics"].as_str().unwrap())).unwrap();
    assert_eq!(csv.lines().count(), 33);
    assert!(csv.lines().nth(1).unwrap().starts_with("reference,0,"));
    assert!(csv.lines().nth(17).unwrap().starts_with("current,0,"));

    let single = scratch.0.join("single");
    b.export_study(&single, None, 0, None, &RUN).unwrap();
    assert!(!single.join("reference").exists());
    let manifest = read(&single.join("study.json"));
    assert!(manifest["reference"].is_null() && manifest["line"].is_null());
    assert_eq!(
        manifest["inputs"]["current"],
        read(&single.join("current/prescription.json"))
    );
    assert_eq!(manifest["inputs"].get("reference"), Some(&Value::Null));
    let one = fs::read_to_string(single.join("metrics.csv")).unwrap();
    assert!(one.lines().skip(1).eq(csv.lines().skip(17)));
}

#[test]
fn invalid_selection_cancel_and_collisions_cannot_publish_a_study() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("study");
    let project = snapshot(ACHROMAT);
    let cancel = AtomicBool::new(true);
    let error = project
        .export_study(&dir, None, 2, None, &cancel)
        .unwrap_err();
    assert!(error.is::<Cancelled>());
    assert!(!dir.exists());
    for (field, line) in [(4, None), (0, Some(3)), (usize::MAX, Some(usize::MAX))] {
        assert!(project.export_study(&dir, None, field, line, &RUN).is_err());
        assert!(!dir.exists());
    }
    let mut changed = project.design().prescription().clone();
    changed.wavelengths[0].weight = 1f64.next_up();
    let reference =
        ImagingSnapshot::compute(Arc::new(Design::compile(changed, 7).unwrap()), &RUN).unwrap();
    let error = project
        .export_study(&dir, Some(&reference), 0, None, &RUN)
        .unwrap_err();
    assert_eq!(
        error.downcast_ref::<SamplingMismatch>(),
        Some(&SamplingMismatch::LineWeights)
    );
    assert!(!dir.exists());

    fs::create_dir(&dir).unwrap();
    let error = project.export_study(&dir, None, 0, None, &RUN).unwrap_err();
    assert_eq!(
        error.downcast_ref::<io::Error>().unwrap().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(dir.read_dir().unwrap().count(), 0);
    let file = dir.join("study.json");
    fs::write(&file, "untouched").unwrap();
    for existing in [&dir, &file] {
        assert!(project.export_study(existing, None, 0, None, &RUN).is_err());
    }
    #[cfg(unix)]
    {
        let alias = scratch.0.join("alias");
        std::os::unix::fs::symlink(&dir, &alias).unwrap();
        assert!(project.export_study(&alias, None, 0, None, &RUN).is_err());
    }
    assert_eq!(fs::read_to_string(file).unwrap(), "untouched");
    assert_eq!(dir.read_dir().unwrap().count(), 1);
}

#[test]
fn glass_trial_exports_and_reopens_as_a_reproducible_pair() {
    use meridian_core::glass::N_F2;
    use meridian_project::saved_study::SavedStudy;

    let scratch = Scratch::new();
    let folder = scratch.0.join("trial");
    let reference = snapshot(CROWN);
    let trial = reference
        .design()
        .trial_glass("front", N_F2.name, N_F2.source_sha256, 8)
        .unwrap();
    let current = ImagingSnapshot::compute(Arc::new(trial), &RUN).unwrap();
    assert_ne!(
        current.report().rms_radius_m.unwrap(),
        reference.report().rms_radius_m.unwrap()
    );
    current
        .export_study(&folder, Some(&reference), 3, Some(0), &RUN)
        .unwrap();
    let record =
        SavedStudy::parse(&fs::read_to_string(folder.join("study.json")).unwrap()).unwrap();
    assert_eq!((record.field, record.line), (3, Some(0)));
    for (role, design, expected) in [
        ("current", record.current, &current),
        ("reference", record.reference.unwrap(), &reference),
    ] {
        assert_eq!(design.to_json(), expected.design().to_json());
        assert_eq!(
            fs::read_to_string(folder.join(role).join("prescription.json")).unwrap(),
            design.to_json()
        );
        let report = design.compare(&RUN).unwrap();
        assert_eq!(report.rms_radius_m, expected.report().rms_radius_m);
        assert_eq!(report.axial_color_m, expected.report().axial_color_m);
    }
}
