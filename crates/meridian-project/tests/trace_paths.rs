//! I16. Private path observations for tools/trace_paths.py only.
use meridian_core::{Backend, Cpu, Paths};
use meridian_project::{Design, job::JobError};
use std::{
    env, fs,
    io::{BufWriter, Write},
    path::PathBuf,
    sync::atomic::AtomicBool,
};

#[test]
#[ignore = "requires MERIDIAN_PATH_PROBE with all seven I16 prescriptions"]
fn collect_paths() -> Result<(), JobError> {
    let dir = PathBuf::from(env::var_os("MERIDIAN_PATH_PROBE").ok_or("missing probe directory")?);
    if !dir.is_absolute() {
        return Err("probe directory must be absolute".into());
    }
    let mut out = BufWriter::new(fs::File::create_new(dir.join("observed-paths.csv"))?);
    writeln!(
        out,
        "case,field,line,kind,ray_id,node,status,failed_surface,x_m,y_m,z_m,dx,dy,dz"
    )?;
    let cancel = AtomicBool::new(false);
    for case in [
        "crown",
        "achromat",
        "blocked",
        "vignetted",
        "mixed",
        "tir",
        "singular",
    ] {
        let source = fs::read_to_string(dir.join(format!("{case}.json")))?;
        let design = Design::load(&source, 0)?;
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
                    let key = format!("{case},{field},{line},{kind},{}", sample.id);
                    let failed = sample.failed_surface().map_or("", |i| design.surface_id(i));
                    let Ok(aimed) = sample.aimed else {
                        writeln!(out, "{key},aim,{},{failed},,,,,,", sample.status())?;
                        continue;
                    };
                    // Use the solver's actual launch. Rounding a reference point
                    // and retracing it can change a physical rim decision.
                    let ray = aimed.ray;
                    assert_eq!(ray.id, sample.id, "{key}");
                    let result =
                        Cpu.trace_batch(design.system_at(line), &[ray], Paths::All, &cancel)?;
                    assert_eq!(result[0].id, sample.id, "{key}");
                    assert_eq!(result[0].outcome, aimed.outcome, "{key}");
                    let [x, y, z] = ray.position;
                    let [u, v, w] = ray.direction;
                    writeln!(
                        out,
                        "{key},launch,launched,,{x:e},{y:e},{z:e},{u:e},{v:e},{w:e}"
                    )?;
                    for hit in &result[0].path {
                        let node = design.surface_id(hit.surface);
                        let [x, y, z] = hit.position;
                        if let Some([u, v, w]) = hit.direction {
                            writeln!(
                                out,
                                "{key},{node},transmitted,,{x:e},{y:e},{z:e},{u:e},{v:e},{w:e}"
                            )?;
                        } else {
                            writeln!(
                                out,
                                "{key},{node},{},{failed},{x:e},{y:e},{z:e},,,",
                                sample.status()
                            )?;
                        }
                    }
                }
            }
        }
    }
    out.flush()?;
    Ok(())
}
