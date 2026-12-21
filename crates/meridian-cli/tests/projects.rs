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

#[test]
fn report_blocked_fan_probes_even_when_the_area_grid_misses_a_clipped_rim() {
    use meridian_project::Design;
    let dir = Scratch::new("rim");
    let crown = fixture().with_file_name("crown.json");
    let input = dir.0.join("narrow.json");
    let mut p = Design::load(&fs::read_to_string(&crown).unwrap(), 1)
        .unwrap()
        .prescription()
        .clone();
    p.surfaces[2].semi_diameter = 4.925;
    fs::write(&input, Design::compile(p, 2).unwrap().to_json()).unwrap();
    let result = dir.analyze(input, "clipped");
    assert!(result.status.success(), "{result:?}");
    let out = String::from_utf8(result.stdout).unwrap();
    let mut axial = out.lines().skip_while(|s| !s.starts_with("+0.000°"));
    assert_eq!(
        axial.next(),
        Some("+0.000°   20.855576 µm   100.000% sampled transmission")
    );
    let warning = axial.next().unwrap();
    assert!(warning.contains("6 blocked fan probes") && warning.contains("refine"));
    assert_eq!(out.matches("fan probe").count(), 1);
    let rays = fs::read_to_string(dir.0.join("clipped/rays.csv")).unwrap();
    let mut area = [0; 3];
    let mut blocked = [Vec::new(), Vec::new(), Vec::new()];
    for row in rays.lines().filter(|s| s.starts_with("1,")) {
        let columns: Vec<_> = row.split(',').collect();
        let line = columns[1].parse::<usize>().unwrap();
        if columns[2] == "area" {
            assert_eq!(columns[7], "transmitted");
            area[line] += 1;
        } else if columns[7] != "transmitted" {
            assert_eq!(columns[2], "fan");
            assert_eq!(&columns[4..6], ["0", "0"]);
            assert_eq!(&columns[7..], ["clipped", "rear", "", "", ""]);
            blocked[line].push(columns[6]);
        }
    }
    assert_eq!(area, [512; 3]);
    for edges in blocked {
        assert_eq!(edges, ["-0.005", "0.005"]);
    }
    let clear = dir.analyze(crown, "clear");
    assert!(clear.status.success(), "{clear:?}");
    let out = String::from_utf8(clear.stdout).unwrap();
    assert_eq!(out.matches("100.000% sampled transmission").count(), 4);
    assert!(!out.contains("fan probe"));
}
