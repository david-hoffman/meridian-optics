mod support;
use serde_json::Value;
use std::{fs, process::Command};
use support::Scratch;

const ACHROMAT: &str = include_str!("../../../examples/achromat.json");

#[test]
fn single_detector_replays_and_bad_trials_never_write() {
    let dir = Scratch::new();
    let input = dir.input("lens.json", ACHROMAT);
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_meridian"))
            .arg("quality")
            .arg(&input)
            .args(args)
            .current_dir(&dir.0)
            .output()
            .unwrap()
    };
    let result = run(&["--lag", "8", "--gap-mm", "94.93885961"]);
    assert!(result.status.success(), "{:?}", result.stderr);
    let q: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(q["format"], "meridian-quality-1");
    assert_eq!(q["revision"], 2);
    assert!((q["gap_m"].as_f64().unwrap() - 0.09493885961).abs() < 1e-15);
    assert_eq!(q["lines"].as_array().unwrap().len(), 3);
    let replay = dir.input("replay.json", &q["prescription"].to_string());
    let fresh = Command::new(env!("CARGO_BIN_EXE_meridian"))
        .arg("quality")
        .arg(replay)
        .args(["--lag", "8"])
        .output()
        .unwrap();
    let again: Value = serde_json::from_slice(&fresh.stdout).unwrap();
    assert_eq!(again["revision"], 1);
    assert_eq!(again["lines"], q["lines"]);
    assert_eq!(again["weighted"], q["weighted"]);
    for args in [
        &["--lag", "8", "--lag", "32"][..],
        &["--gap-mm", "NaN"],
        &["--lag", "0"],
        &["--gap-mm", "-1", "--report", "bad.html"],
        &["--gap-mm"],
        &["--wat"],
        &["--lag", "8", "--report", "lens.json"],
    ] {
        let output = run(args);
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty());
    }
    assert!(!dir.0.join("bad.html").exists());
    assert_eq!(fs::read_to_string(input).unwrap(), ACHROMAT);
}

#[test]
fn report_protects_existing_files_and_escapes_project_text() {
    let dir = Scratch::new();
    let input = dir.input(
        "input.json",
        &ACHROMAT.replace("Cemented", "</script><script>alert(1)</script>"),
    );
    let out = dir.0.join("pair.html");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_meridian"));
    cmd.arg("quality")
        .arg(input)
        .args(["--lag", "8", "--report"])
        .arg(&out);
    let result = cmd.output().unwrap();
    assert!(result.status.success(), "{:?}", result.stderr);
    let html = fs::read_to_string(&out).unwrap();
    assert!(!html.contains("<script>alert(1)"));
    let pair = report_data(&html);
    assert!(
        pair[0]["prescription"]["name"]
            .as_str()
            .unwrap()
            .starts_with("</script>")
    );
    assert_eq!(pair[0]["revision"], 1);
    assert_eq!(pair[1]["revision"], 2);
    assert!(pair[1]["field_rms_m"].as_f64().unwrap() < pair[0]["field_rms_m"].as_f64().unwrap());
    assert!(pair[1]["weighted"]["otf"][8][0].as_f64().unwrap() < 0.);
    assert!(!cmd.output().unwrap().status.success());
    assert_eq!(html, fs::read_to_string(out).unwrap());
}

#[test]
fn a_clear_pupil_does_not_depend_on_weight_rounding() {
    let dir = Scratch::new();
    let mut lens: Value = serde_json::from_str(ACHROMAT).unwrap();
    // The normalized weights add to 0.9999999999999999 on this prescription.
    for (line, weight) in lens["wavelengths"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip([1, 3, 6])
    {
        line["weight"] = weight.into();
    }
    let input = dir.input("custom.json", &lens.to_string());
    let out = dir.0.join("trial.html");
    let result = Command::new(env!("CARGO_BIN_EXE_meridian"))
        .arg("quality")
        .arg(input)
        .args(["--lag", "8", "--gap-mm", "95.125", "--report"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = fs::read_to_string(out).unwrap();
    let pair = report_data(&html);
    assert_eq!(pair[1]["label"], "Trial");
    assert!((pair[1]["gap_m"].as_f64().unwrap() - 0.095125).abs() < 1e-14);
}

fn report_data(html: &str) -> Value {
    let embedded = html
        .split_once(r#"<script id="data" type="application/json">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    serde_json::from_str(embedded).unwrap()
}
