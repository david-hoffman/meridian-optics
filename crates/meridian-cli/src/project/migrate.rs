//! R02. Publish a matched backup and study from one validated snapshot.
#[cfg(unix)]
pub fn migrate(file: &str, dir: &str) -> Result<(), String> {
    use meridian_project::storage::ProjectFile;
    use std::{
        fs::{DirBuilder, File},
        os::unix::fs::DirBuilderExt,
        sync::atomic::AtomicBool,
    };

    let (source, design) =
        ProjectFile::open(file, 1).map_err(|e| format!("Cannot open {file}: {e}"))?;
    let study = design
        .verified_study_copy(2, &AtomicBool::new(false))
        .map_err(|e| format!("Cannot migrate {file}: {e}"))?;

    // Reserve a new directory only after both optical checks pass. A failed
    // write can leave a partial directory, never a replacement of the source.
    let out = std::path::absolute(dir).map_err(|e| format!("Invalid destination {dir}: {e}"))?;
    DirBuilder::new()
        .mode(0o700)
        .create(&out)
        .map_err(|e| format!("Cannot create new directory {dir}: {e}"))?;
    File::open(out.parent().unwrap())
        .and_then(|parent| parent.sync_all())
        .map_err(|e| format!("Cannot sync parent of {dir}: {e}"))?;
    source
        .backup_as(out.join("backup.json"))
        .map_err(|e| format!("Cannot back up {file} in {dir}: {e}"))?;
    ProjectFile::create(out.join("project.json"), &study)
        .map_err(|e| format!("Cannot finish migration in {dir}: {e}"))?;
    println!("Created {dir}/backup.json (original 1.0) and {dir}/project.json (verified 1.1).");
    Ok(())
}

#[cfg(not(unix))]
pub fn migrate(_: &str, _: &str) -> Result<(), String> {
    Err("Migration requires Unix project storage.".into())
}
