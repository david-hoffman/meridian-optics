//! Detector placement for collimated input. See docs/first-order.md.
use super::{Design, Diagnostic, Editor, Shape};
use meridian_core::first_order;

impl Design {
    /// Signed back focal length in metres, available for detector placement
    /// only when the physical and file-unit positions both resolve clear of
    /// every optical surface. Prepare this once per design, outside repaint.
    pub fn paraxial_gap_m(&self) -> Result<f64, Diagnostic> {
        if self.imaging().is_some() {
            return Err(Diagnostic::model(
                "paraxial focus requires a version 1.0 design",
            ));
        }
        let bfl_m = first_order::analyze(self.system(), self.beam_diameter_m())
            .map_err(|e| Diagnostic::model(&e.to_string()))?
            .focal
            .ok_or_else(|| Diagnostic::model("afocal system has no finite paraxial focus"))?
            .bfl_m;
        let gap = bfl_m / self.prescription().units.length.metres();
        if !resolved_focus(self, bfl_m, gap) {
            return Err(Diagnostic::model(
                "paraxial focus does not safely clear all optical surfaces",
            ));
        }
        Ok(bfl_m)
    }
}

// A positive rounded BFL can actually be vertex or rim contact. Propagate
// intervals for just the axial transfer column (A,C), independently of the
// detector setting. Outward rounding avoids a fixed distance tolerance.
fn resolved_focus(d: &Design, bfl_m: f64, gap: f64) -> bool {
    // Bound y + k*x. This is affine in each argument, so the extrema
    // occur at endpoints. Each mul_add has only one rounding.
    fn step(y: [f64; 2], k: [f64; 2], x: [f64; 2]) -> [f64; 2] {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for gain in k {
            if !gain.is_finite() {
                return [f64::NEG_INFINITY, f64::INFINITY];
            }
            for v in x {
                lo = lo.min(gain.mul_add(v, y[0]));
                hi = hi.max(gain.mul_add(v, y[1]));
            }
        }
        [lo.next_down(), hi.next_up()]
    }

    let p = d.prescription();
    let scale = p.units.length.metres();
    let stored = gap * scale;
    if !d.clears_optics(bfl_m) || !d.clears_optics(stored) {
        return false;
    }
    // Enclose decimal lengths and unit conversion, rounding the products
    // outwards too.
    let length = |x: f64| {
        [
            (x.next_down() * scale.next_down()).next_down(),
            (x.next_up() * scale.next_up()).next_up(),
        ]
    };
    let (mut a, mut c) = ([1.; 2], [0.; 2]);
    let (mut z, mut edge) = ([0.0_f64; 2], 0.0_f64);
    let surfaces = d.system().surfaces();
    let mut index = 1.0_f64;
    for (i, (row, s)) in p.surfaces.iter().zip(surfaces).enumerate() {
        if i != 0 {
            let [lo, hi] = length(p.surfaces[i - 1].gap);
            z = [(z[0] + lo).next_down(), (z[1] + hi).next_up()];
            // Include loss of precision in subtracting accumulated vertices.
            let dz = s.vertex_z - surfaces[i - 1].vertex_z;
            let g = [
                (lo.min(dz) / index.next_up()).next_down(),
                (hi.max(dz) / index.next_down()).next_up(),
            ];
            a = step(a, g, c);
        }
        if let Shape::Sphere { radius } = row.shape {
            let [r0, r1] = length(radius.abs());
            if r0 <= 0. {
                return false;
            }
            if s.n_after != index {
                let q = (index - s.n_after) * radius.signum();
                // Each decimal index rounds within half a spacing. The first
                // incident air index is exact. Preserve index-matched planes
                // and caps as exactly zero power.
                let spacing = |n: f64| n.next_up() - n;
                let incident = if i == 0 { 0. } else { spacing(index) };
                let error = (0.5 * (incident + spacing(s.n_after)).next_up()).next_up();
                // Rounding preserves index order. A nearly matched surface
                // can have zero power in this bound while the whole train
                // still has a well-resolved focus.
                let lo = ((q.abs().next_down() - error).next_down() / r1)
                    .next_down()
                    .max(0.);
                let hi = ((q.abs().next_up() + error).next_up() / r0).next_up();
                c = step(c, if q > 0. { [lo, hi] } else { [-hi, -lo] }, a);
            }
            if radius > 0. {
                // Bound the positive cap sag using u=h/r. The sag cannot
                // exceed h, even at a hemispherical rim.
                let h = length(row.semi_diameter)[1];
                let u = (h / r0).next_up().min(1.);
                let cos = (-u).mul_add(u, 1.).next_down().max(0.).sqrt().next_down();
                let sag = ((h * u).next_up() / (1. + cos).next_down())
                    .next_up()
                    .min(h);
                edge = edge.max((z[1] + sag).next_up());
            }
        }
        index = s.n_after;
        if !a.into_iter().chain(c).all(f64::is_finite) {
            return false;
        }
    }
    // Require a strictly forward, resolved -n'A/C for either EFL sign.
    let (height, power) = if a[0] > 0. && c[1] < 0. {
        (a[0], -c[0])
    } else if a[1] < 0. && c[0] > 0. {
        (-a[1], c[1])
    } else {
        return false;
    };
    let lower = ((index.next_down() / power).next_down() * height).next_down();
    let detector = (z[0] + lower.min(bfl_m).min(length(gap)[0])).next_down();
    detector > edge.max(z[1])
}

impl Editor {
    /// Set the detector gap to the signed back focal length of the current
    /// collimated prescription. Compute from this snapshot on activation so
    /// an older display (even one with the same revision) cannot supply a gap.
    pub fn set_paraxial_focus(&mut self) -> Result<bool, Diagnostic> {
        self.ready()?;
        let d = self.design();
        let bfl_m = d.paraxial_gap_m()?;
        // Distinct file values can encode the same SI distance. Preserve an
        // exact match. Never round an adjacent physical gap to display precision.
        if d.gap_m() == bfl_m {
            return Ok(false);
        }
        let mut p = d.prescription().clone();
        p.surfaces.last_mut().unwrap().gap = bfl_m / p.units.length.metres();
        self.publish(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        editor::Column,
        schema::{LengthUnit, Medium},
    };
    use std::sync::atomic::AtomicBool;

    fn editor() -> Editor {
        Editor::load(include_str!("../../../../examples/singlet.json"), 40).unwrap()
    }

    #[test]
    fn paraxial_focus_preserves_the_full_computed_gap_and_history() {
        for unit in [LengthUnit::M, LengthUnit::Mm, LengthUnit::Um] {
            // Scale the whole train. The singlet's paraxial BFL in file units
            // is 2900/59, distinct from its 3000/59 EFL and best RMS position.
            let mut p = editor().design().prescription().clone();
            p.units.length = unit;
            p.surfaces[1].gap = 48.625;
            let mut e = Editor::new(Design::compile(p.clone(), 40).unwrap());
            let before = e.design().to_json().to_owned();
            let run = e.design().analyze(&[], &AtomicBool::new(false)).unwrap();
            let bfl_m = run.report.first_order.focal.unwrap().bfl_m;
            assert_eq!(e.design().paraxial_gap_m().unwrap(), bfl_m);
            let target = bfl_m / unit.metres();
            assert!((target - 2900. / 59.).abs() < 1e-12);
            p.surfaces[1].gap = target;
            assert!(e.set_paraxial_focus().unwrap());
            assert_eq!(e.design().prescription(), &p);
            assert!(!e.set_paraxial_focus().unwrap());
            assert_eq!(e.design().revision(), 41);
            let saved = e.design().to_json().to_owned();
            assert_eq!(Design::load(&saved, 1).unwrap().prescription(), &p);
            assert!(e.undo().unwrap() && !e.can_undo());
            assert_eq!(e.design().to_json(), before);
            assert!(e.redo().unwrap());
            assert_eq!(e.design().to_json(), saved);
        }
    }

    #[test]
    fn paraxial_focus_keeps_adjacent_positions_distinct() {
        let mut p = editor().design().prescription().clone();
        p.units.length = LengthUnit::M;
        let mut e = Editor::new(Design::compile(p, 40).unwrap());
        e.set_paraxial_focus().unwrap();
        let target = e.design().gap_m();
        e.stage(1, Column::Gap, &target.next_up().to_string())
            .unwrap();
        assert!(e.commit().unwrap());
        assert!(e.set_paraxial_focus().unwrap());
        assert_eq!(e.design().gap_m(), target);
        assert!(e.undo().unwrap());
        assert_eq!(e.design().gap_m(), target.next_up());
    }

    #[test]
    fn paraxial_focus_rejects_unusable_targets_without_modifying_the_document() {
        let reject = |mut e: Editor| {
            let before = e.design().clone();
            let error = e.design().paraxial_gap_m().unwrap_err();
            assert_eq!(e.set_paraxial_focus().unwrap_err(), error);
            assert_eq!(e.design().to_json(), before.to_json());
            assert_eq!(e.design().revision(), before.revision());
            assert!(!e.can_undo() && !e.has_draft());
        };
        reject(Editor::load(include_str!("../../../../examples/crown.json"), 40).unwrap());
        let mut p = editor().design().prescription().clone();
        p.surfaces[0].shape = Shape::Plane {};
        p.surfaces[1].shape = Shape::Plane {};
        reject(Editor::new(Design::compile(p.clone(), 40).unwrap())); // afocal

        // First surface focuses at 1000 mm. The second is index matched.
        p.surfaces[0].shape = Shape::Sphere { radius: 500. };
        for surface in &mut p.surfaces {
            surface.medium = Medium::Constant { index: 2. };
        }
        // Negative and zero back focus.
        for gap in [1001., 1000.] {
            p.surfaces[0].gap = gap;
            reject(Editor::new(Design::compile(p.clone(), 40).unwrap()));
        }
        p.surfaces[0].gap = 999.5;
        p.surfaces[1].shape = Shape::Sphere { radius: 50. };
        // Positive 0.5 mm BFL intersects the clear rim at ~1.01 mm.
        reject(Editor::new(Design::compile(p, 40).unwrap()));

        // A finite focus in metres can overflow the gap in file units.
        let mut weak = editor().design().prescription().clone();
        weak.surfaces.truncate(1);
        weak.surfaces[0].shape = Shape::Sphere { radius: 1e307 };
        weak.surfaces[0].medium = Medium::Constant { index: 1.01 };
        let d = Design::compile(weak, 40).unwrap();
        let bfl_m = first_order::analyze(d.system(), d.beam_diameter_m())
            .unwrap()
            .focal
            .unwrap()
            .bfl_m;
        assert!(d.clears_optics(bfl_m) && (bfl_m / 1e-3).is_infinite());
        reject(Editor::new(d));

        let mut e = editor();
        e.stage(1, Column::Gap, "-1").unwrap();
        let error = e.commit().unwrap_err();
        assert!(e.set_paraxial_focus().is_err());
        assert_eq!(e.draft().unwrap().text, "-1");
        assert_eq!(e.draft().unwrap().diagnostics, [error]);
    }

    #[test]
    fn paraxial_focus_distinguishes_roundoff_at_contact_from_clearance() {
        for unit in [LengthUnit::M, LengthUnit::Mm, LengthUnit::Um] {
            let mut p = editor().design().prescription().clone();
            p.units.length = unit;
            p.surfaces[1].gap = 50.;
            // R=18 into n=1.5 focuses exactly at the plane at t=3R.
            p.surfaces[0].shape = Shape::Sphere { radius: 18. };
            p.surfaces[0].gap = 54.;
            p.surfaces[1].shape = Shape::Plane {};
            // R1=20, t=25, R2=70 give BFL=28, exactly the sag at h=56.
            let mut rim = p.clone();
            rim.surfaces[0].shape = Shape::Sphere { radius: 20. };
            rim.surfaces[0].gap = 25.;
            rim.surfaces[1].shape = Shape::Sphere { radius: 70. };
            rim.surfaces[1].semi_diameter = 56.;
            // At index 1.001 a unit radius focuses at 1001 units. Decimal
            // rounding of the index can create a small apparent clearance.
            let mut weak = p.clone();
            weak.surfaces[0].shape = Shape::Sphere { radius: 1. };
            weak.surfaces[0].semi_diameter = 0.5;
            weak.surfaces[0].medium = Medium::Constant { index: 1.001 };
            weak.surfaces[0].gap = 1001.;
            for mut case in [p, rim, weak] {
                let mut e = Editor::new(Design::compile(case.clone(), 40).unwrap());
                assert!(e.set_paraxial_focus().is_err());
                assert_eq!(e.design().prescription(), &case);
                assert!(!e.can_undo());
                case.surfaces[0].gap -= 1e-9;
                let mut clear = Editor::new(Design::compile(case, 40).unwrap());
                assert!(clear.set_paraxial_focus().unwrap());
            }
        }
    }

    #[test]
    fn paraxial_focus_allows_one_unresolved_interface_in_a_powered_train() {
        // The front alone focuses at 150 mm. The rear lies 5 mm after it
        // and is within one binary64 step of the glass index.
        for index in [1.5_f64.next_down(), 1.5, 1.5_f64.next_up()] {
            let mut p = editor().design().prescription().clone();
            p.surfaces[1].medium = Medium::Constant { index };
            let mut e = Editor::new(Design::compile(p, 40).unwrap());
            let bfl = e.design().paraxial_gap_m().unwrap();
            assert!((bfl - 0.145).abs() < 1e-15);
            assert!(e.set_paraxial_focus().unwrap());
            assert_eq!(e.design().prescription().surfaces[1].gap, bfl / 1e-3);
        }
    }
}
