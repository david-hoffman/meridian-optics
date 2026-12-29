//! R02. Check published files through the same validated readers used by the workbench.
#![cfg(unix)]

mod support;
use meridian_project::{MAX_BYTES, storage::ProjectFile};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::{MetadataExt, symlink},
    process::{Command, Output},
    sync::atomic::AtomicBool,
};
use support::Scratch;

const SINGLET: &str = include_str!("../../../examples/singlet.json");
const BLANK: &str = include_str!("../../../examples/blank.json");

fn migrate(dir: &Scratch, from: &str, to: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_meridian"))
        .args(["migrate", from, "--out", to])
        .current_dir(&dir.0)
        .output()
        .unwrap()
}

#[test]
fn both_legacy_examples_reopen_with_exact_backups_and_matching_spots() {
    let dir = Scratch::new();
    for (name, fixture) in [("singlet", SINGLET), ("blank", BLANK)] {
        let raw = fixture.replace('\n', "\r\n");
        let source = dir.input("old lens.json", &raw);
        let identity = source.metadata().unwrap().ino();
        let result = migrate(&dir, "old lens.json", name);
        assert!(result.status.success(), "{result:?}");
        let dest = dir.0.join(name);
        let backup = dest.join("backup.json");
        let project = dest.join("project.json");
        assert_eq!(dest.metadata().unwrap().mode() & 0o777, 0o700);
        for path in [&backup, &project] {
            let meta = path.metadata().unwrap();
            assert_eq!(meta.mode() & 0o777, 0o600);
            assert_ne!(meta.ino(), identity);
        }
        assert_eq!(source.metadata().unwrap().ino(), identity);
        assert_eq!(fs::read_to_string(&source).unwrap(), raw);
        assert_eq!(fs::read_to_string(&backup).unwrap(), raw);

        let (_, before) = ProjectFile::open(&backup, 1).unwrap();
        let (_, after) = ProjectFile::open(&project, 2).unwrap();
        let mut expected: Value = serde_json::from_str(before.to_json()).unwrap();
        expected["schema"]["minor"] = json!(1);
        expected["object"]["kind"] = json!("infinite_fields");
        expected["imaging"] =
            json!({"fields": [{"angle_deg": 0.0, "weight": 1.0}], "reference_line": 0});
        assert_eq!(
            serde_json::from_str::<Value>(after.to_json()).unwrap(),
            expected
        );
        let cancel = AtomicBool::new(false);
        let saved = before.analyze(&[], &cancel).unwrap().report.spot;
        let copy = after.compare(&cancel).unwrap();
        assert_eq!(saved.transmitted, 2048);
        assert_eq!(copy.fields[0].lines[0].metrics.unwrap().spot, saved);

        let retry = migrate(&dir, "old lens.json", name);
        assert!(!retry.status.success());
        assert_eq!(fs::read_to_string(backup).unwrap(), raw);
        assert_eq!(fs::read_to_string(project).unwrap(), after.to_json());
    }
}

#[test]
fn corrupt_incompatible_and_unsafe_inputs_never_publish_a_destination() {
    let dir = Scratch::new();
    for bad in [
        "{".to_owned(),
        SINGLET.replace("\"major\": 1", "\"major\": 1, \"major\": 1"),
        SINGLET.replace("\"minor\": 0", "\"minor\": 2"),
        SINGLET.replace("\"radius\": 50", "\"radius\": 8"),
        SINGLET.replace("\"stop\": \"front\"", "\"stop\": \"rear\""),
        SINGLET.replace("\"beam_diameter\": 10", "\"beam_diameter\": 21"),
        include_str!("../../../examples/achromat.json").to_owned(),
        " ".repeat(MAX_BYTES + 1),
    ] {
        let path = dir.input("lens.json", &bad);
        let result = migrate(&dir, "lens.json", "destination");
        assert!(!result.status.success());
        assert!(result.stdout.is_empty() && !result.stderr.is_empty());
        assert_eq!(fs::read_to_string(path).unwrap(), bad);
        assert!(!dir.0.join("destination").exists());
    }
}

#[test]
fn existing_and_linked_paths_are_refused() {
    let dir = Scratch::new();
    let path = dir.input("lens.json", SINGLET);
    let empty = dir.0.join("existing");
    fs::create_dir(&empty).unwrap();
    symlink(&empty, dir.0.join("alias")).unwrap();
    symlink(&path, dir.0.join("link")).unwrap();
    for to in ["lens.json", "existing", "alias"] {
        assert!(!migrate(&dir, "lens.json", to).status.success());
    }
    assert!(!migrate(&dir, "link", "new").status.success());
    assert!(!dir.0.join("new").exists());
    assert_eq!(fs::read_dir(empty).unwrap().count(), 0);
    assert_eq!(fs::read_to_string(path).unwrap(), SINGLET);
}
