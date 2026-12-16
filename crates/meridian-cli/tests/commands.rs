use std::process::Command;

#[test]
fn rejects_invalid_gaps_without_printing_results() {
    for gap in ["NaN", "inf", "-1", "101", "glass"] {
        let output = Command::new(env!("CARGO_BIN_EXE_meridian"))
            .args(["--gap-mm", gap])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8(output.stderr).unwrap().contains("mm"));
    }
}

#[test]
fn gap_uses_millimetres() {
    let output = Command::new(env!("CARGO_BIN_EXE_meridian"))
        .args(["--gap-mm", "48.625"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.lines()
            .any(|l| l.starts_with("Geometric RMS radius") && l.contains("13.108"))
    );
}
