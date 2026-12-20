//! W17 optical-path observations for tools/test_optical_path.py only.
use meridian_core::{Outcome, optical_path};
use meridian_project::{Design, job::JobError};
use std::{
    env, fs,
    io::{BufWriter, Write},
    path::PathBuf,
    sync::atomic::AtomicBool,
};

#[test]
#[ignore = "run by tools/test_optical_path.py"]
fn collect_optical_paths() -> Result<(), JobError> {
    let output = PathBuf::from(
        env::var_os("MERIDIAN_OPTICAL_PATHS").ok_or("missing MERIDIAN_OPTICAL_PATHS")?,
    );
    if !output.is_absolute() {
        return Err("MERIDIAN_OPTICAL_PATHS must be absolute".into());
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../");
    let mut out = BufWriter::new(fs::File::create_new(output)?);
    writeln!(
        out,
        "case,field,line,kind,ray_id,status,failed_surface,x_m,y_m,z_m,opl_m"
    )?;
    let cancel = AtomicBool::new(false);
    let mut count = 0;

    for case in [
        "crown",
        "achromat",
        "blocked",
        "vignetted",
        "mixed",
        "tir",
        "singular",
    ] {
        let path = if matches!(case, "crown" | "achromat") {
            root.join("examples").join(format!("{case}.json"))
        } else {
            root.join("data/validation/v1").join(format!("{case}.json"))
        };
        let design = Design::load(&fs::read_to_string(path)?, 0)?;
        let comparison = design.compare(&cancel)?;
        for (field, f) in comparison.fields.iter().enumerate() {
            for (line, l) in f.lines.iter().enumerate() {
                let samples = l
                    .samples
                    .iter()
                    .map(|s| ("area", s))
                    .chain([("chief", &l.chief)])
                    .chain(l.fan.iter().map(|s| ("fan", s)));
                for (kind, sample) in samples {
                    count += 1;
                    let key = format!("{case},{field},{line},{kind},{}", sample.id);
                    let failed = sample.failed_surface().map_or("", |i| design.surface_id(i));
                    let Ok(aimed) = sample.aimed else {
                        writeln!(out, "{key},{},{failed},,,,", sample.status())?;
                        continue;
                    };

                    assert_eq!(aimed.ray.id, sample.id, "{key}");
                    let traced =
                        optical_path::trace(design.system_at(line), aimed.ray, design.gap_m())?;
                    assert_eq!(traced.ray.id, sample.id, "{key}");
                    assert_eq!(traced.ray.outcome, aimed.outcome, "{key}");
                    match aimed.outcome {
                        Outcome::Transmitted { .. } => {
                            let arrival = traced.detector.expect("transmitted ray has arrival");
                            let [x, y, z] = arrival.position_m;
                            writeln!(
                                out,
                                "{key},{},{failed},{x:e},{y:e},{z:e},{:e}",
                                sample.status(),
                                arrival.optical_path_m
                            )?;
                        }
                        Outcome::Failed { .. } => {
                            assert!(traced.detector.is_none(), "failed ray has arrival: {key}");
                            writeln!(out, "{key},{},{failed},,,,", sample.status())?;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(count, 13_006, "I16 sample count changed");
    out.flush()?;
    Ok(())
}
