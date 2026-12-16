//! One record per field and spectrum. Only fixed words and finite numbers
//! enter CSV. Project names, paths and other free text stay in the bundle.
use crate::{
    Design,
    comparison::{Comparison, LineReport},
    job::JobError,
};
use meridian_core::Cancelled;
use std::{
    io::Write,
    sync::atomic::{AtomicBool, Ordering},
};

const HEADER: &str = concat!(
    "role,field,angle_deg,field_weight,spectrum,line,wavelength_m,line_weight,",
    "detector_z_m,status,area_count,transmitted_count,unresolved_count,valid_flux,",
    "unresolved_flux,centroid_x_m,centroid_y_m,delta_y_m,rms_radius_m,ee50_m,ee80_m,",
    "distortion_percent,tangential_gap_m,sagittal_gap_m"
);

#[derive(Default, Clone, Copy)]
struct Counts {
    area: usize,
    transmitted: usize,
    unresolved: usize,
}

// LineReport counts area samples only. Check the status classification
// against the line fractions before summing the unweighted counts.
fn counts(line: &LineReport) -> Result<Counts, JobError> {
    let area = line.samples.len();
    let transmitted = line.status_counts.get("transmitted").copied().unwrap_or(0);
    let unresolved = line
        .status_counts
        .iter()
        .filter(|&(&s, _)| s.starts_with("aim_") || matches!(s, "invalid_input" | "numerical"))
        .map(|(_, n)| *n)
        .sum::<usize>();
    if line.status_counts.values().sum::<usize>() != area
        || transmitted as f64 / area as f64 != line.valid_flux
        || unresolved as f64 / area as f64 != line.unresolved_flux
    {
        return Err("Area counts disagree with the line fractions".into());
    }
    Ok(Counts {
        area,
        transmitted,
        unresolved,
    })
}

pub(super) fn write(
    out: &mut impl Write,
    reference: Option<(&Design, &Comparison)>,
    current: (&Design, &Comparison),
    cancel: &AtomicBool,
) -> Result<(), JobError> {
    let check = || -> Result<(), JobError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        Ok(())
    };
    check()?;
    writeln!(out, "{HEADER}")?;
    for (role, pair) in [("reference", reference), ("current", Some(current))] {
        let Some((design, report)) = pair else {
            continue;
        };
        let settings = design.imaging().ok_or("Expected an imaging project")?;
        let detector = design.rear_z_m() + design.gap_m();
        for (i, field) in report.fields.iter().enumerate() {
            let spec = settings.fields[i];
            let origin = field.combined.and_then(|m| m.spot.current);
            let mut total = Counts::default();
            let mut lines = Vec::with_capacity(field.lines.len());
            for line in &field.lines {
                check()?;
                let n = counts(line)?;
                total.area += n.area;
                total.transmitted += n.transmitted;
                total.unresolved += n.unresolved;
                lines.push(n);
            }
            for line in std::iter::once(None).chain((0..lines.len()).map(Some)) {
                check()?;
                let (n, valid, unresolved, metrics) = if let Some(j) = line {
                    let l = &field.lines[j];
                    (lines[j], l.valid_flux, l.unresolved_flux, l.metrics)
                } else {
                    (
                        total,
                        field.valid_flux,
                        field.unresolved_flux,
                        field.combined,
                    )
                };
                let status = if n.unresolved > 0 {
                    "unresolved"
                } else if n.transmitted == 0 {
                    "blocked"
                } else {
                    "resolved"
                };
                // Finite f64 Debug output preserves signed zero and round trips
                // even for subnormals, without hundreds of leading zeroes.
                write!(out, "{role},{i},{:?},{:?},", spec.angle_deg, spec.weight)?;
                if let Some(j) = line {
                    let w = design.wavelengths()[j];
                    write!(out, "line,{j},{:?},{:?},", w.value, w.weight)?;
                } else {
                    write!(out, "all,,,,")?;
                }
                write!(
                    out,
                    "{detector:?},{status},{},{},{}",
                    n.area, n.transmitted, n.unresolved
                )?;
                let spot = metrics.and_then(|m| m.spot.current);
                // Only individual lines have a color offset. Its origin is
                // this design’s own all-line centroid at the same field.
                let delta = line
                    .and(spot)
                    .zip(origin)
                    .map(|(s, o)| s.centroid_m[1] - o.centroid_m[1]);
                for value in [
                    Some(valid),
                    Some(unresolved),
                    spot.map(|s| s.centroid_m[0]),
                    spot.map(|s| s.centroid_m[1]),
                    delta,
                    spot.map(|s| s.rms_radius_m),
                    metrics.and_then(|m| m.ee50_m),
                    metrics.and_then(|m| m.ee80_m),
                    metrics.and_then(|m| m.distortion_percent),
                    metrics.and_then(|m| m.tangential_gap_m),
                    metrics.and_then(|m| m.sagittal_gap_m),
                ] {
                    write!(out, ",")?;
                    if let Some(x) = value {
                        if !x.is_finite() {
                            return Err("Imaging table value outside numerical range".into());
                        }
                        write!(out, "{x:?}")?;
                    }
                }
                writeln!(out)?;
            }
        }
    }
    check()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Shape;

    const CROWN: &str = include_str!("../../../../examples/crown.json");
    const ACHROMAT: &str = include_str!("../../../../examples/achromat.json");

    fn study(text: &str) -> (Design, Comparison) {
        let d = Design::load(text, 1).unwrap();
        let result = d.compare(&AtomicBool::new(false)).unwrap();
        (d, result)
    }

    fn table(reference: Option<(&Design, &Comparison)>, current: (&Design, &Comparison)) -> String {
        let mut csv = vec![];
        write(&mut csv, reference, current, &AtomicBool::new(false)).unwrap();
        String::from_utf8(csv).unwrap()
    }

    #[test]
    fn paired_rows_use_their_own_field_origins_and_physical_detectors() {
        let (a, x) = study(CROWN);
        let (b, y) = study(ACHROMAT);
        let csv = table(Some((&a, &x)), (&b, &y));
        assert_eq!(csv.lines().count(), 33);
        assert_eq!(csv.lines().next().unwrap(), HEADER);
        assert!(csv.ends_with(&table(None, (&b, &y))[HEADER.len() + 1..]));
        for (i, row) in csv.lines().skip(1).enumerate() {
            let cells = row.split(',').collect::<Vec<_>>();
            let (role, d, run) = if i < 16 {
                ("reference", &a, &x)
            } else {
                ("current", &b, &y)
            };
            let f = (i % 16) / 4;
            let line = (i % 4).checked_sub(1);
            let field = &run.fields[f];
            let metrics = line
                .map_or(field.combined, |j| field.lines[j].metrics)
                .unwrap();
            let spot = metrics.spot.current.unwrap();
            assert_eq!(cells.len(), 24);
            assert_eq!(cells[0], role);
            assert_eq!(cells[1], f.to_string());
            assert_eq!(cells[8].parse::<f64>().unwrap(), d.rear_z_m() + d.gap_m());
            assert_eq!(cells[9], "resolved");
            assert_eq!(cells[10], if line.is_none() { "1536" } else { "512" });
            assert_eq!(cells[10], cells[11]);
            assert_eq!(cells[12], "0");
            assert_eq!(cells[16].parse::<f64>().unwrap(), spot.centroid_m[1]);
            assert_eq!(cells[18].parse::<f64>().unwrap(), spot.rms_radius_m);
            assert_eq!(cells[21].is_empty(), f == 1);
            if let Some(j) = line {
                assert_eq!(cells[4], "line");
                assert_eq!(cells[5], j.to_string());
                let origin = field.combined.unwrap().spot.current.unwrap();
                assert_eq!(
                    cells[17].parse::<f64>().unwrap(),
                    spot.centroid_m[1] - origin.centroid_m[1]
                );
            } else {
                assert_eq!(&cells[4..8], &["all", "", "", ""]);
                assert!(cells[17].is_empty());
            }
        }
    }

    #[test]
    fn mixed_outcomes_count_only_area_samples_and_withhold_missing_metrics() {
        let d = Design::load(CROWN, 1).unwrap();
        let n = d.system_at(0).surfaces()[1].n_after;
        let mut p = d.prescription().clone();
        p.imaging
            .as_mut()
            .unwrap()
            .fields
            .retain(|f| f.angle_deg == 0.);
        p.name = "=1+2,\n@formula".into();
        p.surfaces[1].semi_diameter = 0.5;
        let blocked = Design::compile(p.clone(), 2).unwrap();
        let f = blocked.compare(&AtomicBool::new(false)).unwrap();
        assert!(f.fields[0].lines[0].chief.sensor_m.is_some());
        let csv = table(None, (&blocked, &f));
        for row in csv.lines().skip(1) {
            let fields = row.split(',').collect::<Vec<_>>();
            assert_eq!(fields[9], "blocked");
            assert_eq!(fields[11], "0");
            assert!(fields[15..].iter().all(|s| s.is_empty()));
        }

        // A stop exactly at the front surface's F-line focus has no
        // unique entrance pupil for F. The two faint lines still resolve.
        p.surfaces.remove(0);
        p.surfaces[0].shape = Shape::Sphere { radius: 50. };
        p.surfaces[0].gap = 50. * n / (n - 1.);
        p.surfaces[1].shape = Shape::Plane {};
        p.stop = "rear".into();
        p.object.beam_diameter = 0.001;
        p.wavelengths[1].weight = 2f64.powi(-60);
        p.wavelengths[2].weight = 2f64.powi(-60);
        let d = Design::compile(p, 3).unwrap();
        let report = d.compare(&AtomicBool::new(false)).unwrap();
        let csv = table(None, (&d, &report));
        assert!(!csv.contains(['=', '@']));
        let rows = csv
            .lines()
            .skip(1)
            .map(|r| r.split(',').collect::<Vec<_>>())
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 4);
        assert_eq!(&rows[0][9..13], &["unresolved", "1536", "1024", "512"]);
        assert_eq!(&rows[1][9..13], &["unresolved", "512", "0", "512"]);
        assert!(
            rows[..2]
                .iter()
                .all(|r| r[15..].iter().all(|s| s.is_empty()))
        );
        for r in &rows[2..] {
            assert_eq!(&r[9..13], &["resolved", "512", "512", "0"]);
            assert!(!r[16].is_empty() && r[17].is_empty());
            assert_eq!(r[7].parse::<f64>().unwrap(), 2f64.powi(-60));
        }
    }

    #[test]
    fn errors_and_cancelled_writes_must_not_report_success() {
        let (d, mut report) = study(CROWN);
        let cancelled = AtomicBool::new(true);
        let mut bytes = vec![];
        let e = write(&mut bytes, None, (&d, &report), &cancelled).unwrap_err();
        assert!(e.is::<Cancelled>() && bytes.is_empty());
        cancelled.store(false, Ordering::Relaxed);
        let e = write(&mut &mut [0u8; 64][..], None, (&d, &report), &cancelled).unwrap_err();
        assert!(e.is::<std::io::Error>());
        let f = &mut report.fields[0];
        let all = f.combined.as_mut().unwrap();
        let first = f.lines[0].metrics.as_mut().unwrap();
        all.spot.current.as_mut().unwrap().centroid_m[1] = f64::MAX;
        first.spot.current.as_mut().unwrap().centroid_m[1] = -f64::MAX;
        assert!(write(&mut bytes, None, (&d, &report), &cancelled).is_err());
    }
}
