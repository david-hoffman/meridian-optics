//! Process-level contract for immutable, replayable design studies.
mod support;
use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use support::Scratch;

const ACHROMAT: &str = include_str!("../../../examples/achromat.json");
const PLAN: &str = include_str!("../../../examples/design/optimize.json");
const ERRORS: &str = include_str!("../../../examples/design/tolerance.json");

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_meridian"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn success(out: Output) -> Vec<u8> {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn input(dir: &Scratch) -> String {
    // Keep the debug suite fast while exercising every field and color.
    let lens = ACHROMAT
        .replace("Cemented", "</script><script>alert(1)</script>")
        .replace("\"rings\": 32", "\"rings\": 4")
        .replace("\"azimuths\": 16", "\"azimuths\": 8");
    dir.input("lens.json", &lens);
    let mut plan: Value = serde_json::from_str(PLAN).unwrap();
    plan["iterations"] = 2.into();
    dir.input("plan.json", &plan.to_string());
    let mut errors: Value = serde_json::from_str(ERRORS).unwrap();
    errors["trials"] = 4.into();
    dir.input("errors.json", &errors.to_string());
    lens
}

#[test]
fn paired_run_replays_both_stages_and_cannot_overwrite() {
    let dir = Scratch::new();
    let lens = input(&dir);
    let command = [
        "optimize",
        "lens.json",
        "plan.json",
        "--tolerance",
        "errors.json",
        "--out",
        "proof",
    ];
    success(run(&dir.0, &command));
    let bundle = dir.0.join("proof");
    let json = |file: &str| -> Value {
        serde_json::from_slice(&fs::read(bundle.join(file)).unwrap()).unwrap()
    };
    let evidence = json("results.json");
    assert_eq!(evidence["format"], "meridian-design-1");
    assert_eq!(evidence["original"], json("original.json"));
    assert_eq!(evidence["candidate"], json("candidate.json"));
    assert_ne!(evidence["candidate"], evidence["original"]);
    let html = fs::read_to_string(bundle.join("report.html")).unwrap();
    assert!(!html.contains("<script>alert(1)"));
    let data = html
        .split_once(r#"<script id="data" type="application/json">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    assert_eq!(serde_json::from_str::<Value>(data).unwrap(), evidence);
    let replay = success(run(
        &bundle,
        &[
            "optimize",
            "original.json",
            "plan.json",
            "--tolerance",
            "tolerance.json",
        ],
    ));
    assert_eq!(serde_json::from_slice::<Value>(&replay).unwrap(), evidence);
    let tolerance = success(run(
        &bundle,
        &["tolerance", "candidate.json", "tolerance.json"],
    ));
    let fresh: Value = serde_json::from_slice(&tolerance).unwrap();
    assert_eq!(fresh["tolerance"], evidence["tolerance"]);
    assert_eq!(fresh["prescription"], evidence["candidate"]);
    for f in ["candidate.json", "original.json"] {
        let result = success(run(&bundle, &["validate", f]));
        assert_eq!(serde_json::from_slice::<Value>(&result).unwrap(), json(f));
    }
    assert!(!run(&dir.0, &command).status.success());
    assert_eq!(fs::read_to_string(dir.0.join("lens.json")).unwrap(), lens);
    assert_eq!(json("results.json"), evidence);
}

#[test]
fn invalid_jobs_do_not_publish_a_candidate() {
    let dir = Scratch::new();
    let lens = input(&dir);
    dir.input("bad.json", r#"{"seed":0,"seed":1}"#);
    for args in [
        &["--tolerance", "bad.json", "--out", "proof"][..],
        &["--tolerance", "missing", "--out", "proof"],
        &["--out", "proof", "--out", "copy"],
        &["--out", "lens.json"],
        &["--tolerance", "errors.json", "--tolerance", "errors.json"],
        &["--invalid", "proof"],
        &["--out"],
    ] {
        let mut cmd = vec!["optimize", "lens.json", "plan.json"];
        cmd.extend_from_slice(args);
        let out = run(&dir.0, &cmd);
        assert!(!out.status.success(), "{args:?}");
        assert!(out.stdout.is_empty());
    }
    assert!(!dir.0.join("proof").exists());
    assert_eq!(fs::read_to_string(dir.0.join("lens.json")).unwrap(), lens);
}

#[test]
fn singlet_can_be_optimized_without_an_error_model() {
    let dir = Scratch::new();
    dir.input("lens.json", include_str!("../../../examples/singlet.json"));
    dir.input(
        "plan.json",
        include_str!("../../../examples/design/focus.json"),
    );
    let result = success(run(&dir.0, &["optimize", "lens.json", "plan.json"]));
    let report: Value = serde_json::from_slice(&result).unwrap();
    assert!(report["tolerance"].is_null());
    let gap = report["optimization"]["best"]["gap_mm"].as_f64().unwrap();
    assert!((gap - 48.625408).abs() < 1e-5, "{gap}");
}
