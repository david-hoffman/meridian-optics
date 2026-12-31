//! Manufacturing review sheet. Local sag is evaluated on the same surfaces as the rays.
use super::{Document, geometry::Train};
use meridian_core::glass;
use std::fmt::Write;

impl Document {
    pub fn report(&self) -> Result<String, String> {
        let l = &self.lens;
        l.validate()?;
        let nm = l.lines.get(self.line).ok_or("Select a valid wavelength")?[0];
        let model = Train::new(l, nm)?;
        let mut s = format!("MERIDIAN OPTICS   /   MANUFACTURING REVIEW\n{}\n\n", l.name);
        s.push_str("Nominal dimensions only. Verify tolerances, coatings, edge stock and tooling before fabrication.\n");
        writeln!(
            s,
            "Lengths mm · tilt degrees · index at {nm} nm · beam Ø {} mm",
            l.diameter
        )
        .unwrap();
        writeln!(s, "Glass database {} · 293 K", glass::SOURCE_REVISION).unwrap();
        s.push_str("Local X/Y shifts precede intrinsic X/Y tilts. Gaps follow the outgoing axis.\nPositive radius has its center along local +Z. A4, A6, A8 multiply powers of radius in mm.\n\n");
        for (i, row) in l.rows.iter().enumerate() {
            let origin = model.point(i, 0., 0.)?;
            let n = i + 1;
            let radius = if row.radius == 0. {
                "PLANE".to_owned()
            } else {
                format!("{:+}", row.radius)
            };
            let action = if row.mirror {
                "IDEAL MIRROR"
            } else {
                "TRANSMIT"
            };
            writeln!(
                s,
                "S{n:02}   {action}   R {radius}   clear Ø {}   gap {}{}",
                2. * row.semi,
                row.gap,
                if n == l.rows.len() {
                    " to detector"
                } else {
                    ""
                }
            )
            .unwrap();
            writeln!(
                s,
                "      Vertex XYZ [{:.6}, {:.6}, {:.6}]   shift {:?}   tilt {:?}",
                origin[0], origin[1], origin[2], row.shift, row.tilt
            )
            .unwrap();
            writeln!(
                s,
                "      K {}    A4 {}    A6 {}    A8 {}",
                row.conic, row.even[0], row.even[1], row.even[2]
            )
            .unwrap();
            if !row.mirror {
                writeln!(
                    s,
                    "      Medium after {}    n {:.9}",
                    row.material,
                    row.index(nm)?
                )
                .unwrap();
                if let Some(g) = glass::lookup(&row.material) {
                    let nd = g.index(glass::D_M).map_err(|e| e.to_string())?;
                    let spread = g.index(glass::F_M).map_err(|e| e.to_string())?
                        - g.index(glass::C_M).map_err(|e| e.to_string())?;
                    writeln!(
                        s,
                        "      nd {nd:.8}   Vd {:.4}   SHA-256 {}",
                        (nd - 1.) / spread,
                        g.source_sha256
                    )
                    .unwrap();
                }
                if let Some(next) = l.rows.get(n) {
                    if next.shift == [0.; 2] && next.tilt == [0.; 2] {
                        let r = row.semi.min(next.semi);
                        let a = model.point(i, 0., r)?;
                        let b = model.point(n, 0., r)?;
                        let edge = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
                        let label = if row.index(nm)? == 1. {
                            "Air space"
                        } else {
                            "Element"
                        };
                        writeln!(s,"      {label} S{n:02}–S{:02}    center {:.6}    edge {edge:.6} at Ø {:.6}",n+1,row.gap,2.*r).unwrap();
                    } else {
                        s.push_str(
                            "      Coordinate break before next face. Inspect spacing in 3D.\n",
                        );
                    }
                }
            }
            for (j, layer) in row.layers.iter().enumerate() {
                writeln!(
                    s,
                    "      Film {} from incident side    n {}    {} nm",
                    j + 1,
                    layer.index,
                    layer.thickness_nm
                )
                .unwrap();
            }
            s.push('\n');
        }
        Ok(s)
    }
    #[cfg(unix)]
    pub fn export_report(&self, path: &std::path::Path) -> Result<(), String> {
        super::write_new(path, &self.report()?)
    }
}

#[test]
fn spherical_edge_from_same_clear_radius() {
    use super::{Lens, Row};
    let lens = Lens {
        rows: vec![
            Row {
                radius: 50.,
                material: "N-BK7".into(),
                ..Row::default()
            },
            Row {
                radius: -50.,
                gap: 48.,
                ..Row::default()
            },
        ],
        ..Lens::default()
    };
    let sheet = Document::new(lens).report().unwrap();
    let thickness = 5. - 2. * (50. - 2400_f64.sqrt());
    assert!(sheet.contains(&format!(
        "Element S01–S02    center 5.000000    edge {thickness:.6}"
    )));
    assert!(sheet.contains(glass::N_BK7.source_sha256));
}
