//! R01. The CLI accepts incident launches in SI, including failed ray slots.
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn run(input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_meridian"))
        .args(["trace-batch", "../../examples/singlet.json"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn ordered_incident_rays_keep_failures_and_signed_detector_hits() {
    let request = json!({
        "line": 0,
        "ids": [7, u64::MAX, 4, 7, 0],
        "positions_m": [[0.,0.005,-0.001], [0.,0.012,-0.001], [0.,0.,-0.001], [0.,0.,-0.001], [0.06,0.,-0.001]],
        "directions": [[0,0,2], [0,0,1], [0,0,0], [0,0,1], [0,0,1]]
    });
    let out = run(&request.to_string());
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["format"], "meridian-batch-1");
    assert_eq!(report["ids"], request["ids"]);
    assert_eq!(
        report["status"],
        json!([
            "transmitted",
            "clipped",
            "invalid_input",
            "transmitted",
            "miss"
        ])
    );
    assert_eq!(
        report["failed_surface"],
        json!([null, "front", "front", null, "front"])
    );
    for i in [1, 2, 4] {
        for key in ["sensor_m", "exit_m", "exit_direction"] {
            assert_eq!(report[key].as_array().unwrap().len(), 5);
            assert!(report[key][i].is_null());
        }
    }
    // Signed marginal ray at the singlet's paraxial detector (docs/optics.md).
    assert!((report["sensor_m"][0][1].as_f64().unwrap() + 78.97467778146e-6).abs() < 1e-12);
    assert_eq!(report["sensor_m"][3], json!([0.0, 0.0]));
    assert_eq!(report["exit_direction"][3], json!([0.0, 0.0, 1.0]));
}

#[test]
fn malformed_batches_publish_no_results() {
    let request = r#"{"line":0,"ids":[7],"positions_m":[[0,0,-0.001]],"directions":[[0,0,1]]}"#;
    for input in [
        request.replacen("0,", "3,", 1),
        request.replace("[7]", "[7,8]"),
        request.replace("[7]", "[-1]"),
        request.replace("[7]", "[7],\"ids\":[7]"),
        request.replace("positions_m", "positions_mm"),
        request.replace("[0,0,1]", "[0,1]"),
        request.replace("-0.001", "1e999"),
        r#"[0,[1],[[0,0,0]],[[0,0,1]]]"#.to_string(),
    ] {
        let out = run(&input);
        assert!(!out.status.success(), "{input}");
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}
