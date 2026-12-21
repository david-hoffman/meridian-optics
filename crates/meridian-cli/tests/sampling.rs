//! U150. The sampled detector remains usable even for one transmitting radius.
mod support;

use meridian_project::Design;
use std::{fs, process::Command};
use support::Scratch;

const SINGLET: &str = include_str!("../../../examples/singlet.json");
const CRITICAL: &str = include_str!("../../../data/validation/critical-angle.json");
const WARNING: &str = "Only one sampled radius contributes";

fn lens(rings: usize, front: f64) -> Design {
    let mut p = Design::load(SINGLET, 1).unwrap().prescription().clone();
    p.analysis.rings = rings;
    p.analysis.azimuths = 16;
    p.surfaces[0].semi_diameter = front;
    Design::compile(p, 1).unwrap()
}

fn run(dir: &Scratch, args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_meridian"))
        .current_dir(&dir.0)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn count_distinct_radii_and_only_warn_on_resolved_single_rings() {
    for (source, count, warning) in [
        (lens(1, 10.), 1, true),
        (lens(4, 2.5), 1, true),
        (lens(16, 10.), 16, false),
        (lens(16, 0.1), 0, false),
        (Design::load(CRITICAL, 1).unwrap(), 1, false),
    ] {
        let dir = Scratch::new();
        let path = dir.input("lens.json", source.to_json());
        let stdout = run(&dir, &["analyze", "lens.json", "--out", "bundle"]);
        assert_eq!(stdout.contains(WARNING), warning, "{stdout}");
        let root = dir.0.join("bundle");
        let summary = fs::read_to_string(root.join("summary.json")).unwrap();
        assert_eq!(summary.contains(WARNING), warning);
        assert!(summary.contains(&format!("\"transmitted_rings\": {count},")));
        assert_eq!(fs::read_to_string(path).unwrap(), source.to_json());
        if warning {
            assert!(stdout.contains("Increase the ring count"));
            assert!(root.join("refocused.json").exists());
        }
    }
}

#[cfg(unix)]
#[test]
fn both_criteria_preserve_the_single_ring_and_warn_before_interpreting_focus() {
    let dir = Scratch::new();
    let source = lens(1, 10.);
    let path = dir.input("lens.json", source.to_json());
    for (criterion, gap) in [
        ("rms", 48.759503063471434),
        ("paraxial", 49.152542372881356),
    ] {
        let name = format!("{criterion}.json");
        let stdout = run(
            &dir,
            &[
                "focus",
                "lens.json",
                "--criterion",
                criterion,
                "--out",
                &name,
            ],
        );
        assert_eq!(stdout.matches(WARNING).count(), 1, "{stdout}");
        let copy = Design::load(&fs::read_to_string(dir.0.join(name)).unwrap(), 1).unwrap();
        let mut expected = source.prescription().clone();
        let actual = copy.prescription().surfaces[1].gap;
        assert!((actual - gap).abs() < 1e-10);
        expected.surfaces[1].gap = actual;
        assert_eq!(copy.prescription(), &expected);
        assert_eq!(fs::read_to_string(&path).unwrap(), source.to_json());
    }
}
