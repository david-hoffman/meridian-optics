//! I24. Place one flat detector for all four fields of each I03 design.
//! Recompile and trace at every reported gap. All source lengths are mm.
use meridian_project::Design;
use std::{error::Error, path::Path, sync::atomic::AtomicBool};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

const CROWN: &str = include_str!("../../../examples/crown.json");
const ACHROMAT: &str = include_str!("../../../examples/achromat.json");

fn compare(
    name: &str,
    json: &str,
    rings: usize,
    clipped: bool,
    export: Option<&Path>,
) -> Result<()> {
    let mut p = Design::load(json, 1)?.prescription().clone();
    p.analysis.rings = rings;
    p.analysis.azimuths = rings / 2;
    if clipped {
        p.surfaces.last_mut().unwrap().semi_diameter = 4.925;
    }
    let d = Design::compile(p.clone(), 2)?;
    let imaging = d.imaging().ok_or("Expected imaging settings")?;
    let axis = imaging
        .fields
        .iter()
        .position(|f| f.angle_deg == 0.)
        .ok_or("Missing on-axis field")?;
    let cancel = AtomicBool::new(false);
    let (initial, gap) = d.compare_with_focus(&cancel)?;
    let paraxial = initial.first_order[imaging.reference_line]
        .focal
        .ok_or("Afocal reference")?
        .bfl_m;
    let axial = initial.fields[axis]
        .combined
        .and_then(|m| m.spot.best)
        .ok_or("Missing axial focus")?
        .gap_m;
    let common = gap.ok_or("Missing common focus")?;
    for (name_of_plane, gap) in [
        ("saved", d.gap_m()),
        ("paraxial_d", paraxial),
        ("on_axis", axial),
        ("weighted", common),
    ] {
        p.surfaces.last_mut().unwrap().gap = gap * 1e3;
        let trial = Design::compile(p.clone(), 3)?;
        // I26 uses the same standard reports as the saved CLI exports.
        // The two original prescriptions are always supplied separately.
        if let Some(root) = export {
            if name_of_plane != "saved" {
                trial.export_comparison(&root.join(format!("{name_of_plane}-{name}")), &cancel)?;
            }
            continue;
        }
        let (report, solved) = trial.compare_with_focus(&cancel)?;
        if solved != Some(common) {
            return Err(format!("{name}: solved gap changed with starting plane").into());
        }
        let rms = report.rms_radius_m.ok_or("Missing field RMS")?;
        let on_axis = report.fields[axis]
            .combined
            .and_then(|m| m.spot.current)
            .ok_or("Missing axial spot")?;
        println!(
            "{name},{rings},{name_of_plane},{:.12},{:.12},{:.12},{:.15}",
            gap * 1e3,
            on_axis.rms_radius_m * 1e6,
            rms * 1e6,
            report.valid_flux
        );
    }
    Ok(())
}

// I25. Separate radial and angular sampling of a vignetted image.
fn refinement() -> Result<()> {
    let mut p = Design::load(CROWN, 1)?.prescription().clone();
    p.surfaces.last_mut().unwrap().semi_diameter = 4.925;
    let cancel = AtomicBool::new(false);
    println!(
        "rings,azimuths,minus3_flux,axis_flux,plus3_flux,plus6_flux,valid_flux,gap_mm,weighted_rms_um,axis_rms_um"
    );
    for (rings, azimuths) in [
        (32, 16),
        (32, 128),
        (64, 16),
        (128, 16),
        (256, 16),
        (64, 32),
        (128, 64),
        (256, 128),
        (512, 128),
    ] {
        p.analysis.rings = rings;
        p.analysis.azimuths = azimuths;
        let d = Design::compile(p.clone(), 2)?;
        let (_, gap) = d.compare_with_focus(&cancel)?;
        let gap = gap.ok_or("Missing common focus")?;
        let mut at_focus = p.clone();
        at_focus.surfaces.last_mut().unwrap().gap = gap * 1000.;
        let report = Design::compile(at_focus, 3)?.compare(&cancel)?;
        let [neg, axis, pos, rim] = report.fields.as_slice() else {
            return Err("Expected the four crown fields".into());
        };
        let rms = report.rms_radius_m.ok_or("Missing weighted RMS")?;
        let center = axis
            .combined
            .and_then(|a| a.spot.current)
            .ok_or("Missing axial image")?;
        println!(
            "{rings},{azimuths},{:.15},{:.15},{:.15},{:.15},{:.15},{:.12},{:.12},{:.12}",
            neg.valid_flux,
            axis.valid_flux,
            pos.valid_flux,
            rim.valid_flux,
            report.valid_flux,
            gap * 1e3,
            rms * 1e6,
            center.rms_radius_m * 1e6
        );
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    if let Some(arg) = args.next() {
        if arg == "--aperture" && args.next().is_none() {
            return refinement();
        }
        if arg == "--export-planes"
            && let Some(dir) = args.next()
            && args.next().is_none()
            && Path::new(&dir).is_dir()
        {
            for (name, lens) in [("crown", CROWN), ("achromat", ACHROMAT)] {
                compare(name, lens, 32, false, Some(Path::new(&dir)))?;
            }
            return Ok(());
        }
        return Err(
            "Expected no arguments, --aperture or --export-planes EXISTING_DIRECTORY".into(),
        );
    }
    println!("design,rings,plane,gap_mm,axis_rms_um,weighted_rms_um,valid_flux");
    for (name, lens) in [("crown", CROWN), ("achromat", ACHROMAT)] {
        for rings in [16, 32, 64] {
            compare(name, lens, rings, false, None)?;
        }
    }
    compare("clipped", CROWN, 32, true, None)
}
