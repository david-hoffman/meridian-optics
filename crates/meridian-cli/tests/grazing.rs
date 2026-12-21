//! I43 and I44. Diagnostic exports remain available when the focus is uncertain.
mod support;
use std::{
    fs,
    process::{Command, Output},
};
use support::Scratch;

const LENS: &str = include_str!("../../../data/validation/grazing-lens.json");
const CRITICAL: &str = include_str!("../../../data/validation/critical-angle.json");
const CRITICAL_STUDY: &str = include_str!("../../../data/validation/critical-study.json");
const STUDY: &str = include_str!("../../../data/validation/grazing-study.json");

fn run(dir: &Scratch, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_meridian"))
        .current_dir(&dir.0)
        .args(args)
        .output()
        .unwrap()
}

fn assert_analyze_grazing(dir: &Scratch, input: &str, bundle: &str) {
    let output = run(dir, &["analyze", input, "--out", bundle]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("unresolved"), "{stdout}");
    let root = dir.0.join(bundle);
    let rays = fs::read_to_string(root.join("rays.csv")).unwrap();
    assert!(
        rays.lines().any(|line| line.contains(",grazing,")),
        "no grazing diagnostic in rays.csv"
    );
    assert!(!root.join("refocused.json").exists());
    assert!(!stdout.contains("Minimum RMS") && !stdout.contains("Field-weighted RMS"));
    if input == "v10.json" {
        assert!(stdout.contains("rear · grazing 4"), "{stdout}");
        assert!(!stdout.contains("No rays reached") && !stdout.contains("RMS radius about"));
    } else {
        assert!(stdout.contains("+30.000°   unresolved") && stdout.contains("4.167% unresolved"));
    }
}

#[cfg(unix)]
fn assert_refused(dir: &Scratch, args: &[&str], out_path: &std::path::Path) {
    let output = run(dir, args);
    assert!(!output.status.success(), "unexpected success: {args:?}");
    assert!(output.stdout.is_empty(), "refusal wrote stdout: {args:?}");
    let error = String::from_utf8_lossy(&output.stderr).to_lowercase();
    assert!(
        error.contains("graz") || error.contains("unresolved"),
        "unexpected diagnostic: {error}"
    );
    assert!(!out_path.exists(), "refusal created {}", out_path.display());
}

#[test]
fn analyze_retains_grazing_diagnostics_but_withholds_affected_metrics() {
    let dir = Scratch::new();
    dir.input("v10.json", LENS);
    dir.input("v11.json", STUDY);
    assert_analyze_grazing(&dir, "v10.json", "out10");
    assert_analyze_grazing(&dir, "v11.json", "out11");
}

#[test]
fn critical_ring_has_no_exit_or_focus_in_either_export() {
    let dir = Scratch::new();
    for (input, source, out) in [
        ("lens.json", CRITICAL, "lens"),
        ("study.json", CRITICAL_STUDY, "study"),
    ] {
        dir.input(input, source);
        let result = run(&dir, &["analyze", input, "--out", out]);
        assert!(result.status.success(), "{result:?}");
        let stdout = String::from_utf8(result.stdout).unwrap();
        assert!(stdout.contains("unresolved") && !stdout.contains("Minimum RMS"));
        let root = dir.0.join(out);
        let summary = fs::read_to_string(root.join("summary.json")).unwrap();
        assert!(summary.contains("\"critical_angle\": 16"));
        let rays = fs::read_to_string(root.join("rays.csv")).unwrap();
        let (area, probes): (Vec<_>, Vec<_>) = rays
            .lines()
            .filter(|s| s.contains(",critical_angle,rear,"))
            .partition(|s| !s.contains(",fan,"));
        assert_eq!(area.len(), 16);
        assert!(area.iter().all(|s| s.ends_with(",,,")));
        if out == "lens" {
            assert!(stdout.contains("rear · critical_angle 16"));
            let paths = fs::read_to_string(root.join("paths.csv")).unwrap();
            let hit = paths.lines().find(|s| s.starts_with("16,rear,")).unwrap();
            assert!(hit.ends_with(",,,"));
            assert!(summary.contains("\"current\": null") && summary.contains("\"best\": null"));
        } else {
            assert!(
                summary.contains("\"combined\": null") && summary.contains("\"metrics\": null")
            );
            // Both fan probes at ±4 mm are unresolved but carry zero weight.
            assert_eq!(probes.len(), 2);
            assert!(stdout.contains("16.667% unresolved"));
        }
        assert!(!root.join("refocused.json").exists());
    }
}

#[test]
#[cfg(unix)]
fn focus_and_study_copy_refuse_unresolved_rays_without_creating_outputs() {
    let dir = Scratch::new();
    dir.input("v10.json", LENS);
    dir.input("v11.json", STUDY);
    dir.input("critical.json", CRITICAL);
    dir.input("critical-study.json", CRITICAL_STUDY);
    for input in [
        "v10.json",
        "v11.json",
        "critical.json",
        "critical-study.json",
    ] {
        for criterion in ["rms", "paraxial"] {
            let name = format!("{input}-{criterion}.json");
            let out = dir.0.join(&name);
            assert_refused(
                &dir,
                &["focus", input, "--criterion", criterion, "--out", &name],
                &out,
            );
        }
    }
    let study = dir.0.join("study.json");
    assert_refused(
        &dir,
        &["study-copy", "v10.json", "--out", "study.json"],
        &study,
    );
}

#[test]
fn an_unresolved_rim_probe_warns_without_consuming_any_power() {
    // Move the grazing target out to +5 mm. Only the zero-weight fan
    // reaches it. Every midpoint ray falls inside the tangent.
    let mut p = meridian_project::Design::load(STUDY, 1)
        .unwrap()
        .prescription()
        .clone();
    p.surfaces[0].gap = 10. - 5. * 3_f64.sqrt();
    let dir = Scratch::new();
    dir.input(
        "rim.json",
        meridian_project::Design::compile(p, 2).unwrap().to_json(),
    );
    for args in [
        ["analyze", "rim.json", "--out", "bundle"],
        ["focus", "rim.json", "--criterion", "rms"],
    ] {
        let output = run(&dir, &args);
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.contains("1 unresolved fan probe"), "{text}");
        assert_eq!(text.matches("100.000% sampled transmission").count(), 2);
    }
    let rays = fs::read_to_string(dir.0.join("bundle/rays.csv")).unwrap();
    let mut grazing = rays.lines().filter(|row| row.contains(",grazing,"));
    assert!(grazing.next().unwrap().starts_with("1,0,fan,45,0,"));
    assert!(grazing.next().is_none());
}
