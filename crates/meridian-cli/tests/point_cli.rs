//! I41. Finite points are previews. Only the caller supplies the object.
mod support;
use meridian_project::Design;
use std::{
    fs,
    process::{Command, Output},
};
use support::Scratch;

const SINGLET: &str = include_str!("../../../examples/singlet.json");

impl Scratch {
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_meridian"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn state(&self) -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                (
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    fs::read(path).unwrap(),
                )
            })
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        files
    }
    fn reject_unchanged(&self, args: &[&str]) {
        let before = self.state();
        let out = self.run(args);
        assert!(!out.status.success(), "unexpected success: {args:?}");
        assert!(out.status.code().is_some_and(|code| code != 0));
        assert!(
            out.stdout.is_empty(),
            "rejected command wrote stdout: {args:?}"
        );
        assert!(!out.stderr.is_empty(), "missing diagnostic: {args:?}");
        assert_eq!(
            self.state(),
            before,
            "rejected command wrote files: {args:?}"
        );
    }
}
const CMD: [&str; 8] = [
    "point-source",
    "design.json",
    "--distance-mm",
    "100",
    "--height-mm",
    "5",
    "--radius-mm",
    "5",
];

#[test]
fn reports_from_read_only_design_in_either_flag_order() {
    let dir = Scratch::new();
    dir.input("design.json", SINGLET);
    let before = dir.state();
    let output = dir.run(&CMD);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    // Independent solution on the 128 × 16 grid. Use only the stable
    // digits for displayed quantities. See docs/point-source.md.
    for label in [
        "finite point preview",
        "Isotropic 1 W/sr | 587.5618",
        "128 rings × 16 azimuths",
        "Paraxial gap 100.000000000 mm (real) | magnification -1.000000000",
        "7.771321991e-3 W incident | 7.771321991e-3 W transmitted",
        "Saved detector gap 49.152542373 mm | centroid y -2.532004872 mm | RMS radius 1754.9710",
        "Best RMS gap 97.899686824 mm | centroid y -4.896371031 mm | RMS radius 20.3905",
    ] {
        assert!(text.contains(label), "{label} missing from {text}");
    }
    assert!(text.contains("2048 of 2048 rays"));
    let mut reordered = CMD;
    reordered[2..].rotate_left(2);
    let output = dir.run(&reordered);
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), text);
    assert_eq!(dir.state(), before);

    let mut p = Design::load(SINGLET, 1).unwrap().prescription().clone();
    p.surfaces[1].semi_diameter = 0.001;
    dir.input("design.json", Design::compile(p, 2).unwrap().to_json());
    let before = dir.state();
    let output = dir.run(&CMD);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("0 of 2048 rays") && text.contains("no sampled transmission"),
        "{text}"
    );
    assert!(text.contains("rear · clipped 2048") && !text.contains("Best RMS"));
    assert_eq!(dir.state(), before);
}

#[test]
fn rejects_bad_requests_without_stdout_or_writes() {
    let dir = Scratch::new();
    dir.input("design.json", SINGLET);
    dir.input("v11.json", include_str!("../../../examples/crown.json"));
    dir.input("malformed.json", "{ nope");
    let mut p = Design::load(SINGLET, 1).unwrap().prescription().clone();
    p.wavelengths.push(p.wavelengths[0]);
    dir.input("multiple.json", Design::compile(p, 2).unwrap().to_json());
    let numerical = SINGLET.replace("\"index\": 1.5", "\"index\": 1e-220");
    dir.input("unresolved.json", &numerical);
    for end in [1, 2, 3, 6, 7] {
        dir.reject_unchanged(&CMD[..end]);
    }
    for extra in [
        ["--radius-mm", "6"],
        ["--mystery", "1"],
        ["--out", "result.json"],
    ] {
        let mut args = CMD.to_vec();
        args.extend(extra);
        dir.reject_unchanged(&args);
    }
    for value in ["NaN", "inf", "1e999", "1e-9999", "1e-322"] {
        for index in [3, 5, 7] {
            let mut args = CMD;
            args[index] = value;
            dir.reject_unchanged(&args);
        }
    }
    for (index, value) in [
        (1, "v11.json"),
        (1, "multiple.json"),
        (1, "unresolved.json"),
        (3, "0.2"),
        (1, "malformed.json"),
        (1, "missing.json"),
        (3, "0"),
        (3, "-1"),
        (7, "0"),
        (7, "-1"),
        (7, "10.001"),
    ] {
        let mut args = CMD;
        args[index] = value;
        dir.reject_unchanged(&args);
    }
}

#[test]
fn help_and_virtual_image_are_explicit() {
    let dir = Scratch::new();
    let help = dir.run(&["point-source", "--help"]);
    assert!(help.status.success());
    assert!(
        String::from_utf8(help.stdout)
            .unwrap()
            .contains("--radius-mm")
    );
    dir.input("Après.json", SINGLET);
    let mut args = CMD;
    args[1] = "Après.json";
    args[3] = "25";
    args[5] = "-0e-99";
    let before = dir.state();
    let output = dir.run(&args);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("-57.894736842 mm (virtual) | magnification 2.105263158"));
    assert!(text.contains("Saved detector") && text.contains("No unique forward"));
    assert_eq!(dir.state(), before);
}
