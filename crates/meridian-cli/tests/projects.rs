use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_meridian"))
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/singlet.json")
}

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("meridian-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn analyze(&self, input: PathBuf, name: &str) -> Output {
        command()
            .arg("analyze")
            .arg(input)
            .arg("--out")
            .arg(self.0.join(name))
            .output()
            .unwrap()
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn one_command_exports_a_reproducible_bundle_without_overwriting() {
    let dir = Scratch::new("bundle");
    let run = dir.analyze(fixture(), "original");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let text = String::from_utf8(run.stdout).unwrap();
    for expected in ["2048/2048", "39.262813", "48.625408", "13.108176"] {
        assert!(text.contains(expected), "{text}");
    }
    let saved = dir.0.join("original/prescription.json");
    assert!(dir.analyze(saved, "reopen").status.success());
    let second = dir.analyze(fixture(), "original");
    assert!(!second.status.success());
    for file in [
        "prescription.json",
        "summary.json",
        "rays.csv",
        "paths.csv",
        "refocused.json",
    ] {
        let read = |name: &str| fs::read(dir.0.join(name).join(file)).unwrap();
        assert_eq!(read("original"), read("reopen"));
    }
    let result = dir.analyze(dir.0.join("original/refocused.json"), "focused");
    assert!(result.status.success());
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .lines()
            .any(|l| l.contains("RMS radius about centroid") && l.contains("13.108176"))
    );
}

#[test]
fn bad_project_leaves_input_untouched_and_no_output() {
    let dir = Scratch::new("invalid");
    let bad = dir.0.join("bad.json");
    let text = fs::read_to_string(fixture())
        .unwrap()
        .replace("\"radius\": 50", "\"radius\": 8");
    fs::write(&bad, &text).unwrap();
    let output = dir.analyze(bad.clone(), "invalid");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("row 1, shape.radius")
    );
    assert!(!dir.0.join("invalid").exists());
    assert_eq!(fs::read_to_string(bad).unwrap(), text);
}

#[cfg(unix)]
#[test]
fn study_copy_writes_only_a_new_verified_file() {
    use meridian_project::storage::ProjectFile;
    use std::os::unix::fs::symlink;
    let dir = Scratch::new("study-copy");
    let src = dir.0.join("original lens.json");
    let out = dir.0.join("étude.json");
    let original = fs::read_to_string(fixture()).unwrap().replace('\n', "\r\n");
    fs::write(&src, &original).unwrap();
    let copy = |from: &std::path::Path, to: &std::path::Path| {
        command()
            .arg("study-copy")
            .arg(from)
            .arg("--out")
            .arg(to)
            .output()
            .unwrap()
    };
    let run = copy(&src, &out);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let (_, study) = ProjectFile::open(&out, 1).unwrap();
    assert_eq!(study.prescription().schema.minor, 1);
    assert_eq!(study.stop(), 0);
    assert!(dir.analyze(out.clone(), "results").status.success());
    let saved = fs::read(&out).unwrap();
    assert_eq!(
        fs::read(dir.0.join("results/prescription.json")).unwrap(),
        saved
    );
    let hard = dir.0.join("alias");
    let link = dir.0.join("link");
    fs::hard_link(&src, &hard).unwrap();
    symlink(&src, &link).unwrap();
    for to in [&out, &src, &hard, &link] {
        let refused = copy(&src, to);
        assert!(!refused.status.success());
        assert!(refused.stdout.is_empty());
    }
    assert!(link.is_symlink());
    assert_eq!(fs::read_to_string(&hard).unwrap(), original);
    let unused = dir.0.join("unused.json");
    assert!(!copy(&out, &unused).status.success());
    assert_eq!(fs::read(&out).unwrap(), saved);
    assert_eq!(fs::read_to_string(&src).unwrap(), original);
    assert!(!unused.exists());
    for bad in [
        original.replace("\"stop\": \"front\"", "\"stop\": \"rear\""),
        "{".into(),
    ] {
        fs::write(&src, &bad).unwrap();
        assert!(!copy(&src, &unused).status.success());
        assert_eq!(fs::read_to_string(&src).unwrap(), bad);
        assert!(!unused.exists());
    }
}
