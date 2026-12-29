//! Keep the input read-only. Finish both scientific jobs before publishing
//! any file. A complete bundle has a parseable results.json, written last.
use super::{load, read};
use meridian_project::{optimize, tolerance};
use serde_json::{Value, json};
use std::{
    fs::{DirBuilder, File},
    io::{self, Write},
    path::Path,
    sync::atomic::AtomicBool,
};

const TEMPLATE: &str = include_str!("design_tools.html");

fn errors(path: &str) -> Result<tolerance::Plan, String> {
    tolerance::Plan::load(&read(path)?).map_err(|e| format!("{path}: {e}"))
}

fn stdout(result: Value) -> Result<(), String> {
    writeln!(io::stdout().lock(), "{result}").map_err(|e| e.to_string())
}

pub fn tolerance(file: &str, plan: &str) -> Result<(), String> {
    let design = load(file)?;
    let plan = errors(plan)?;
    let report =
        tolerance::run(&design, &plan, &AtomicBool::new(false)).map_err(|e| e.to_string())?;
    stdout(
        json!({"format":"meridian-tolerance-1","prescription":design.prescription(),
        "tolerance_plan":plan,"tolerance":report}),
    )
}

pub fn optimize(file: &str, plan: &str, options: &[String]) -> Result<(), String> {
    let mut output = None;
    let mut fabrication = None;
    for pair in options.chunks(2) {
        let [key, value] = pair else {
            return Err(format!("Missing value for {}", pair[0]));
        };
        match key.as_str() {
            "--out" if output.is_none() => output = Some(Path::new(value)),
            "--tolerance" if fabrication.is_none() => fabrication = Some(errors(value)?),
            _ => return Err(format!("Unknown or repeated optimization option {key}")),
        }
    }
    if let Some(dir) = output
        && dir.try_exists().map_err(|e| e.to_string())?
    {
        return Err(format!(
            "{} already exists. Choose a new directory.",
            dir.display()
        ));
    }
    let design = load(file)?;
    let plan = optimize::Plan::load(&read(plan)?).map_err(|e| format!("{plan}: {e}"))?;
    let cancel = AtomicBool::new(false);
    let run = optimize::run(&design, &plan, &cancel).map_err(|e| e.to_string())?;
    let trials = fabrication
        .as_ref()
        .map(|p| tolerance::run(&run.candidate, p, &cancel))
        .transpose()
        .map_err(|e| e.to_string())?;
    let data = json!({
        "format":"meridian-design-1", "original":design.prescription(), "plan":plan,
        "candidate":run.candidate.prescription(), "optimization":run.report,
        "tolerance_plan":fabrication, "tolerance":trials
    });
    let Some(dir) = output else {
        return stdout(data);
    };
    bundle(dir, &data).map_err(|e| format!("Cannot finish {}: {e}", dir.display()))?;
    println!(
        "{} · all-field RMS radius {:.6} → {:.6} µm",
        run.report.status, run.report.original.rms_um, run.report.best.rms_um
    );
    if let (Some(trials), Some(plan)) = (trials, fabrication) {
        println!(
            "Yield at ≤ {} µm · fixed {}/{} · compensated {}/{} · seed {}",
            plan.limit_um,
            trials.fixed.passed,
            plan.trials,
            trials.compensated.passed,
            plan.trials,
            plan.seed
        );
    }
    println!(
        "Open {}. The original file is unchanged.",
        dir.join("report.html").display()
    );
    Ok(())
}

fn bundle(dir: &Path, data: &Value) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)?;
    let write = |name: &str, text: &str| {
        let mut file = File::create_new(dir.join(name))?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    };
    for (name, key) in [
        ("original", "original"),
        ("candidate", "candidate"),
        ("plan", "plan"),
        ("tolerance", "tolerance_plan"),
    ] {
        if !data[key].is_null() {
            write(
                &format!("{name}.json"),
                &serde_json::to_string_pretty(&data[key])?,
            )?;
        }
    }
    let text = data.to_string();
    // Source names, diagnostics and IDs are untrusted, including </script>.
    write(
        "report.html",
        &TEMPLATE.replacen("@@STUDY@@", &text.replace('<', "\\u003c"), 1),
    )?;
    write("results.json", &text)
}
