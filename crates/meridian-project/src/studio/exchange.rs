//! P05. Conservative sequential ZMX interchange. See docs/zmx.md.
//! Optical records outside the supported subset are errors, not comments.
use super::{Document, Lens, Row};
use meridian_core::glass;
use std::{collections::BTreeSet, fmt::Write};

fn number(word: &str) -> Result<f64, String> {
    word.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| "Expected a finite number".into())
}

fn int(word: &str) -> Result<usize, String> {
    word.parse()
        .map_err(|_| "Expected a nonnegative integer".into())
}

fn zeros(args: &[&str]) -> Result<(), String> {
    for &x in args {
        if x != "\"\"" && number(x)? != 0. {
            return Err("Unsupported solve or nonzero parameter".into());
        }
    }
    Ok(())
}

fn list(args: &[&str]) -> Result<Vec<f64>, String> {
    if args.is_empty() || args.len() > 64 {
        return Err("Expected 1–64 slots".into());
    }
    args.iter().map(|x| number(x)).collect()
}

#[derive(Default)]
struct Header {
    sequential: bool,
    mm: bool,
    name: String,
    diameter: f64,
    schott: bool,
    field_count: usize,
    line_count: usize,
    x_count: Option<usize>,
    y: Vec<f64>,
    weights: Vec<f64>,
    field: Option<usize>,
    primary: usize,
    wavelengths: Vec<(usize, [f64; 2])>,
}

impl Header {
    fn record(&mut self, code: &str, args: &[&str], text: &str) -> Result<(), String> {
        match (code, args) {
            ("MODE", ["SEQ"]) => self.sequential = true,
            ("UNIT", ["MM", ..]) => self.mm = true,
            ("NAME", _) => self.name = text.to_owned(),
            ("NOTE", ["0", "Meridian", "Studio", "field", i]) => {
                if self.field.replace(int(i)?).is_some() {
                    return Err("Duplicate selected field".into());
                }
            }
            ("GCAT", [catalog]) if catalog.eq_ignore_ascii_case("schott") => self.schott = true,
            ("ENPD", [diam]) => self.diameter = number(diam)?,
            ("FTYP", ["0", "0", nf, nw, rest @ ..]) => {
                self.field_count = int(nf)?;
                self.line_count = int(nw)?;
                zeros(rest)?;
            }
            ("XFLN", _) => {
                zeros(args)?;
                self.x_count = Some(args.len());
            }
            (
                "VDXN" | "VDYN" | "VCXN" | "VCYN" | "VANN" | "ZVCX" | "ZVCY" | "ZVDX" | "ZVDY"
                | "PFIL" | "GFAC" | "PUSH",
                _,
            ) => zeros(args)?,
            ("YFLN", _) => self.y = list(args)?,
            ("FWGN", _) => self.weights = list(args)?,
            ("WAVM", [slot, wave, weight]) => {
                let i = int(slot)?;
                if !(1..=64).contains(&i) || self.wavelengths.iter().any(|(n, _)| *n == i) {
                    return Err("Invalid or duplicate WAVM slot".into());
                }
                self.wavelengths
                    .push((i, [number(wave)? * 1000., number(weight)?]));
            }
            ("PWAV", [slot]) => self.primary = int(slot)?,
            ("RAIM", ["0", "0", ..]) | ("RAIM", ["0"]) => (),
            ("ENVD", [t, p, a]) if number(t)? == 20. && number(p)? == 1. && number(a)? == 0. => (),
            ("POLS", ["1", "0", "1", "0", "0", "1", "0"]) => (),
            // Documentation, drawing, reporting, choice of external files and
            // dormant non-sequential settings. No linked files are accessed.
            (
                "VERS" | "LANG" | "NOTE" | "AUTH" | "ROPD" | "PICB" | "GLRS" | "GSTD" | "NSCD"
                | "COFN" | "SDMA" | "OMMA",
                _,
            ) => (),
            _ => return Err(format!("Unsupported header or settings for {code}")),
        }
        Ok(())
    }

    fn document(mut self, rows: Vec<Row>) -> Result<Document, String> {
        if !self.mm || !self.sequential || self.diameter <= 0. {
            return Err("Require MODE SEQ, UNIT MM and positive ENPD".into());
        }
        if !(1..=16).contains(&self.field_count)
            || !(1..=16).contains(&self.line_count)
            || !(1..=self.line_count).contains(&self.primary)
        {
            return Err("Check FTYP counts (1–16), field type (angle) and PWAV".into());
        }
        if self.weights.is_empty() {
            self.weights = vec![1.; self.field_count];
        }
        if self.x_count.is_some_and(|n| n < self.field_count)
            || self.y.len() < self.field_count
            || self.weights.len() < self.field_count
        {
            return Err("Too few XFLN, YFLN or FWGN entries".into());
        }
        let fields = self
            .y
            .iter()
            .zip(&self.weights)
            .take(self.field_count)
            .map(|(&a, &w)| [a, w])
            .collect();
        let lines = (1..=self.line_count)
            .map(|slot| {
                self.wavelengths
                    .iter()
                    .find(|(i, _)| *i == slot)
                    .map(|(_, line)| *line)
                    .ok_or_else(|| format!("Missing WAVM {slot}"))
            })
            .collect::<Result<_, _>>()?;
        let lens = Lens {
            name: if self.name.is_empty() {
                "Imported ZMX".into()
            } else {
                self.name
            },
            diameter: self.diameter,
            fields,
            lines,
            rows,
        };
        let mut doc = Document::new(lens);
        doc.line = self.primary - 1;
        if let Some(f) = self.field {
            doc.field = f.checked_sub(1).ok_or("Bad selected field")?;
        }
        supported(&doc)?;
        Ok(doc)
    }
}

#[derive(Default)]
struct Face {
    row: Row,
    stop: bool,
    infinite: bool,
    gap: bool,
    curvature: bool,
    asphere: Option<bool>,
    fixed: Option<f64>,
    clear: Option<f64>,
    params: BTreeSet<usize>,
}

impl Face {
    fn record(&mut self, code: &str, args: &[&str], schott: bool) -> Result<(), String> {
        let row = &mut self.row;
        match (code, args) {
            ("TYPE", ["STANDARD"]) => self.asphere = Some(false),
            ("TYPE", ["EVENASPH"]) => self.asphere = Some(true),
            ("STOP", []) => self.stop = true,
            ("CURV", [c, rest @ ..]) => {
                zeros(rest)?;
                let c = number(c)?;
                row.radius = if c == 0. { 0. } else { 1. / c };
                self.curvature = true;
            }
            ("CONI", [k, rest @ ..]) => {
                zeros(rest)?;
                row.conic = number(k)?;
            }
            ("DISZ", ["INFINITY"]) => self.infinite = true,
            ("DISZ", [d, rest @ ..]) => {
                zeros(rest)?;
                row.gap = number(d)?;
                self.gap = true;
            }
            ("DIAM", [v, rest @ ..]) => {
                // Semi-diameter flag 0 = automatic, 1 = fixed. Reject pickups.
                if !matches!(
                    rest,
                    [] | ["0" | "1"]
                        | ["0" | "1", "0", "0", "0" | "1"]
                        | ["0" | "1", "0", "0", "0" | "1", "\"\""]
                ) {
                    return Err("Unsupported semi-diameter solve".into());
                }
                let value = number(v)?;
                if rest.first() == Some(&"1") {
                    self.fixed = Some(value);
                }
            }
            ("CLAP" | "FLAP", [inner, outer, rest @ ..])
                if number(inner)? == 0. && self.clear.is_none() =>
            {
                zeros(rest)?;
                self.clear = Some(number(outer)?);
            }
            ("GLAS", [name, rest @ ..]) => {
                let glass = glass::CATALOG
                    .iter()
                    .find(|g| schott && g.name.eq_ignore_ascii_case(name))
                    .ok_or_else(|| format!("Need a named SCHOTT catalog glass, found {name}"))?;
                // Ignore ancillary nd/vd estimates. The exact catalog name
                // determines the coefficients. Never approximate a missing one.
                match rest {
                    [] => (),
                    ["0", "0", nd, vd, tail @ ..] => {
                        number(nd)?;
                        number(vd)?;
                        zeros(tail)?;
                    }
                    _ => return Err("Unsupported glass model or solve".into()),
                }
                row.material = glass.name.to_owned();
            }
            ("PARM", [index, value, rest @ ..]) => {
                zeros(rest)?;
                let j = int(index)?;
                if !(1..=8).contains(&j) || !self.params.insert(j) {
                    return Err("Invalid or duplicate parameter index".into());
                }
                let a = number(value)?;
                if (2..=4).contains(&j) {
                    row.even[j - 2] = a;
                } else if a != 0. {
                    return Err("Only r⁴, r⁶ and r⁸ terms are supported".into());
                }
            }
            ("OBDC", _) => zeros(args)?,
            // The sixth HIDE flag is optical: it suppresses the entire encounter.
            ("HIDE", flags) if flags.get(5).is_none_or(|&f| f == "0") => (),
            ("SLAB" | "COMM" | "MEMA", _) => (),
            ("MIRR", ["2", "0" | "1"])
            | (
                "POPS",
                [
                    "0",
                    "0",
                    "0",
                    "0",
                    "0",
                    "0",
                    "0",
                    "0",
                    "1",
                    "1",
                    "1",
                    "1",
                    "0",
                    "0",
                    "0",
                    "0",
                ],
            ) => (),
            ("BLNK", []) | ("MNUM", ["1", "1"]) => (),
            ("MOFF", ["0", "1", rest @ ..]) => zeros(rest)?,
            ("TOL", ["TOFF", rest @ ..]) => zeros(rest)?,
            _ => {
                return Err(format!(
                    "Unsupported surface command or settings for {code}"
                ));
            }
        }
        Ok(())
    }

    fn finish(mut self, i: usize, image: bool, before: &str) -> Result<Option<Row>, String> {
        let r = &mut self.row;
        if self.asphere.is_none() || (!self.params.is_empty() && self.asphere != Some(true)) {
            return Err("Specify TYPE STANDARD or TYPE EVENASPH for aspheric parameters".into());
        }
        if self.stop != (i == 1) {
            return Err("Place STOP at the first physical surface".into());
        }
        if self.infinite != (i == 0) {
            return Err("Only SURF 0 must have DISZ INFINITY".into());
        }
        if image || i == 0 {
            if r.radius != 0.
                || r.conic != 0.
                || r.even != [0.; 3]
                || r.material != "AIR"
                || self.clear.is_some()
                || (image && before != "AIR" && self.fixed.is_some_and(|d| d != 0.))
                || (self.gap && r.gap != 0.)
            {
                return Err("Require flat, unobscured object and image planes".into());
            }
            return Ok(None);
        }
        if !self.gap || !self.curvature {
            return Err("Missing CURV or DISZ".into());
        }
        // A fixed semi-diameter clips only at a solid. Never turn an
        // automatic drawing radius into an unintended hard aperture.
        r.semi = self
            .clear
            .or(self
                .fixed
                .filter(|_| before != "AIR" || r.material != "AIR"))
            .ok_or("Use CLAP 0 radius or a fixed DIAM at a glass boundary")?;
        Ok(Some(self.row))
    }
}

fn supported(doc: &Document) -> Result<(), String> {
    doc.json()?;
    let l = &doc.lens;
    if (l.rows[0].radius != 0. || l.rows[0].even != [0.; 3]) && l.fields.iter().any(|f| f[0] != 0.)
    {
        return Err("Use a planar first stop for off-axis ZMX exchange".into());
    }
    for (i, r) in l.rows.iter().enumerate() {
        if r.shift != [0.; 2]
            || r.tilt != [0.; 2]
            || r.mirror
            || !r.layers.is_empty()
            || (r.material != "AIR" && glass::lookup(&r.material).is_none())
        {
            return Err(format!(
                "Surface {}: use a centered uncoated refractor with AIR or a catalog glass",
                i + 1
            ));
        }
    }
    if l.name.trim() != l.name {
        return Err("Remove leading or trailing spaces from the lens name".into());
    }
    Ok(())
}

impl Document {
    /// Parse a decoded Unicode sequential lens. Reject optical data we cannot
    /// represent and keep object and image surfaces outside the editable rows.
    pub fn from_zmx(text: &str) -> Result<Self, String> {
        if text.len() > crate::MAX_BYTES {
            return Err("ZMX exceeds 8 MiB".into());
        }
        let mut header = Header::default();
        let mut seen = BTreeSet::new();
        let mut surfaces = Vec::new();
        for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let problem = |reason: &str| format!("ZMX line {} · {reason}", i + 1);
            if line.len() > 8192 || line.contains('\0') {
                return Err(problem("Invalid or overlong record"));
            }
            let mut words = line.split_whitespace();
            let code = words.next().unwrap();
            let args = words.collect::<Vec<_>>();
            if code == "SURF" {
                if args.len() != 1
                    || int(args[0]).ok() != Some(surfaces.len())
                    || surfaces.len() >= 66
                {
                    return Err(problem(
                        "Number surfaces consecutively from 0, up to 64 physical surfaces",
                    ));
                }
                surfaces.push(Face::default());
                seen.clear();
                continue;
            }
            if !matches!(code, "PARM" | "WAVM" | "NOTE" | "COFN" | "COMM") && !seen.insert(code) {
                return Err(problem(&format!("Duplicate {code}")));
            }
            if let Some(face) = surfaces.last_mut() {
                face.record(code, &args, header.schott)
            } else {
                header.record(code, &args, line[code.len()..].trim())
            }
            .map_err(|e| problem(&e))?;
        }
        if surfaces.len() < 3 {
            return Err("Need object, lens and image surfaces".into());
        }
        let image = surfaces.len() - 1;
        let mut rows: Vec<Row> = Vec::new();
        for (i, s) in surfaces.into_iter().enumerate() {
            if let Some(r) = s
                .finish(i, i == image, rows.last().map_or("AIR", |r| &r.material))
                .map_err(|e| format!("SURF {i} · {e}"))?
            {
                rows.push(r);
            }
        }
        header.document(rows)
    }

    /// UTF-8 sequential format. See docs/zmx.md for scope and unit conversions.
    pub fn zmx(&self) -> Result<String, String> {
        supported(self)?;
        let l = &self.lens;
        let mut text = format!(
            "VERS 240000 3 0\nMODE SEQ\nNAME {}\nNOTE 0 Meridian Studio field {}\nUNIT MM X W X CM MR CPMM\nENPD {}\nGCAT SCHOTT\nFTYP 0 0 {} {} 0 0 0\n",
            l.name,
            self.field + 1,
            l.diameter,
            l.fields.len(),
            l.lines.len()
        );
        for (key, j) in [("XFLN", None), ("YFLN", Some(0)), ("FWGN", Some(1))] {
            text.push_str(key);
            for f in &l.fields {
                write!(text, " {}", j.map_or(0., |j| f[j])).unwrap();
            }
            text.push('\n');
        }
        for (i, [nm, w]) in l.lines.iter().enumerate() {
            writeln!(text, "WAVM {} {} {}", i + 1, nm / 1000., w).unwrap();
        }
        writeln!(text, "PWAV {}", self.line + 1).unwrap();
        text.push_str("SURF 0\n  TYPE STANDARD\n  CURV 0\n  DISZ INFINITY\n");
        for (i, r) in l.rows.iter().enumerate() {
            let asp = r.even != [0.; 3];
            let kind = if asp { "EVENASPH" } else { "STANDARD" };
            let c = if r.radius == 0. { 0. } else { 1. / r.radius };
            writeln!(text, "SURF {}\n  TYPE {kind}", i + 1).unwrap();
            if i == 0 {
                text.push_str("  STOP\n");
            }
            writeln!(text, "  CURV {c}\n  DISZ {}", r.gap).unwrap();
            if r.material != "AIR" {
                writeln!(text, "  GLAS {} 0 0 0 0 0 0 0 0 0 0", r.material).unwrap();
            }
            writeln!(text, "  DIAM {} 1\n  CLAP 0 {}", r.semi, r.semi).unwrap();
            if r.conic != 0. {
                writeln!(text, "  CONI {}", r.conic).unwrap();
            }
            if asp {
                text.push_str("  PARM 1 0\n");
                for (k, v) in r.even.iter().enumerate() {
                    writeln!(text, "  PARM {} {v}", k + 2).unwrap();
                }
            }
        }
        writeln!(
            text,
            "SURF {}\n  TYPE STANDARD\n  CURV 0\n  DISZ 0",
            l.rows.len() + 1
        )
        .unwrap();
        Ok(text)
    }

    #[cfg(unix)]
    pub fn export_zmx(&self, path: &std::path::Path) -> Result<(), String> {
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zmx"))
        {
            return Err("Choose a .zmx file name to reopen the exchange file".into());
        }
        let text = self.zmx()?;
        Self::from_zmx(&text)?;
        super::write_new(path, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{film::Layer, geometry::Train};

    // Original example written in ZMX terms, deliberately independent of
    // zmx(). Include inactive slots and solve flags from the long grammar.
    const SINGLET: &str = r#"VERS 240000 3 0
MODE SEQ
NAME Plano asphere
NOTE 0
UNIT MM X W X CM MR CPMM
ENPD 8
RAIM 0 0 1 1 0 1 0 0 0
GCAT SCHOTT
ENVD 20 1 0
FTYP 0 0 2 2 0 0 0
XFLN 0 0 0
YFLN 0 -4 12
FWGN 1 0.5 0
WAVM 1 0.550 1.5
WAVM 2 1.040 2
WAVM 3 0.606 0
PWAV 2
SURF 0
  TYPE STANDARD
  CURV 0 0 0 0 0 ""
  DISZ INFINITY
SURF 1
  STOP
  TYPE STANDARD
  MIRR 2 1
  CURV 0
  DISZ 4
  GLAS N-BK7 0 0 1.5168 64.17 0 0 0 0 0 0
  DIAM 5 1 0 0 1 ""
SURF 2
  TYPE EVENASPH
  CURV -0.02 0 0 0 0 ""
  CONI -1
  PARM 1 0
  PARM 2 1.3E-06 0 0 0 0
  PARM 3 -2e-8
  PARM 4 3e-10
  PARM 8 0
  DISZ 92
  DIAM 8 0
  CLAP 0 6
SURF 3
  TYPE STANDARD
  CURV 0
  DISZ 0
"#;

    #[test]
    fn import_physical_units_signed_geometry_and_active_slots() {
        let doc =
            Document::from_zmx(&format!("\u{feff}{}", SINGLET.replace('\n', "\r\n"))).unwrap();
        let l = &doc.lens;
        assert_eq!(l.diameter, 8.);
        assert_eq!(l.rows.len(), 2);
        assert_eq!(l.rows[0].material, "N-BK7");
        assert_eq!(
            l.rows[0].index(550.).unwrap(),
            glass::N_BK7.index(550e-9).unwrap()
        );
        assert_eq!(l.rows[0].semi, 5.);
        assert_eq!(
            l.rows[1],
            Row {
                radius: -50.,
                gap: 92.,
                semi: 6.,
                conic: -1.,
                even: [1.3e-6, -2e-8, 3e-10],
                ..Default::default()
            }
        );
        assert_eq!(l.fields, [[0., 1.], [-4., 0.5]]);
        assert_eq!(l.lines, [[550., 1.5], [1040., 2.]]);
        assert_eq!(doc.line, 1);
        let export = doc.zmx().unwrap();
        for line in [
            "  TYPE EVENASPH",
            "  CURV -0.02",
            "  PARM 2 0.0000013",
            "WAVM 2 1.04 2",
            "  CLAP 0 6",
        ] {
            assert!(export.lines().any(|s| s == line), "{line}");
        }
        assert_eq!(Document::from_zmx(&export).unwrap(), doc);
    }

    #[test]
    fn triplet_readback_preserves_signed_rays_and_clips() {
        let mut original = Document::new(Lens::triplet());
        original.field = 2;
        original.line = 0;
        original.lens.name = "Cooke Δ 2".into();
        // Force a mix of vignetted and transmitted rays.
        original.lens.rows[1].semi = 4.5;
        let copy = Document::from_zmx(&original.zmx().unwrap()).unwrap();
        assert_eq!(copy.field, 2);
        assert_eq!(copy.line, 0);
        assert_eq!(copy.lens.name, original.lens.name);
        assert_eq!(copy.lens.fields, original.lens.fields);
        let mut transmitted = 0;
        let mut clipped = 0;
        for (line, &[nm, w]) in original.lens.lines.iter().enumerate() {
            let [nm2, w2] = copy.lens.lines[line];
            assert_eq!(w, w2);
            assert!((nm - nm2).abs() < 1e-12);
            let a = Train::new(&original.lens, nm).unwrap();
            let b = Train::new(&copy.lens, nm2).unwrap();
            for &[angle, _] in &original.lens.fields {
                for pupil in [[0., 0.], [0.25, -0.63], [-0.55, 0.21], [0., 0.96]] {
                    match (a.trace(angle, pupil), b.trace(angle, pupil)) {
                        (Ok(first), Ok(second)) => {
                            for (x, y) in first.xy.into_iter().zip(second.xy) {
                                assert!((x - y).abs() <= 1e-9, "{x} vs {y} mm")
                            }
                            transmitted += 1;
                        }
                        (Err(x), Err(y)) => {
                            assert_eq!(x, y);
                            clipped += 1;
                        }
                        _ => panic!("Ray outcome changed"),
                    }
                }
            }
        }
        assert_eq!((transmitted, clipped), (27, 9));
    }

    #[test]
    fn signed_ray_samples_against_optiland_0_7_1() {
        // External read of Meridian's export and trace_generic. See docs/zmx.md.
        let triplet = Document::new(Lens::triplet());
        let asphere = Document::from_zmx(SINGLET).unwrap();
        for (source, line, field, pupil, reference) in [
            (
                &triplet,
                1,
                2,
                [0.25, -0.63],
                [-0.006332893938393314, 14.127099473928652],
            ),
            (
                &asphere,
                0,
                1,
                [-0.55, 0.21],
                [-0.08917042296524347, -6.41519617424051],
            ),
            (&asphere, 1, 1, [0., 0.], [0., -6.444274718695087]),
        ] {
            let l = Document::from_zmx(&source.zmx().unwrap()).unwrap().lens;
            let ray = Train::new(&l, l.lines[line][0])
                .unwrap()
                .trace(l.fields[field][0], pupil)
                .unwrap();
            for (v, r) in ray.xy.into_iter().zip(reference) {
                assert!((v - r).abs() < 1e-9, "{v} vs {r} mm");
            }
        }
    }

    #[test]
    fn catalog_identity_survives_case_insensitive_exchange() {
        let mut original = Document::new(Lens::default());
        for glass in glass::CATALOG {
            original.lens.rows[0].material = glass.name.to_owned();
            let text = original
                .zmx()
                .unwrap()
                .replace(glass.name, &glass.name.to_ascii_uppercase());
            assert_eq!(Document::from_zmx(&text).unwrap(), original);
        }
    }

    #[test]
    fn ambiguous_or_incompatible_records_fail_closed() {
        for (old, new) in [
            ("MODE SEQ", "MODE NSC"),
            ("UNIT MM", "UNIT CM"),
            ("RAIM 0 0", "RAIM 0 2"),
            ("FTYP 0", "FTYP 1"),
            ("XFLN 0 0", "XFLN 0 3"),
            ("YFLN 0 -4 12", "YFLN 0"),
            ("PWAV 2", "PWAV 3"),
            ("PWAV 2", "PWAV 2\nPWAV 1"),
            ("WAVM 2", "WAVM 1"),
            ("WAVM 2", "WAVM 4"),
            ("WAVM 2 1.040", "WAVM 2 nan"),
            ("DISZ INFINITY", "DISZ 100"),
            ("DISZ 4", "DISZ -4"),
            ("TYPE EVENASPH", "TYPE STANDARD"),
            ("TYPE EVENASPH", "TYPE COORDBRK"),
            ("CLAP 0 6", "CLAP 1 6"),
            ("CLAP 0 6", "OBDC 0 1"),
            ("CLAP 0 6", ""),
            ("CLAP 0 6", "COAT AR"),
            ("CLAP 0 6", "CLAP 0 6\n  HIDE 0 0 0 0 0 1 0 0 0 0"),
            ("SURF 3", "  GLAS N-BK7\nSURF 3\n  DIAM 2 1"),
            ("SURF 1", "SURF 2"),
            ("STOP", ""),
            ("PARM 8 0", "PARM 8 1e-12"),
            ("PARM 1 0", "PARM 1 1e-6"),
            ("PARM 1 0", "PARM 2 0"),
            ("PARM 1 0", "PARM 1 0 2"),
            ("DIAM 5 1", "DIAM 5 3"),
            ("N-BK7 0 0", "N-BK7 1 0"),
            ("N-BK7", "BK7"),
            ("GCAT SCHOTT", "GCAT OTHER"),
            ("GLAS N-BK7", "GLAS MIRROR"),
            ("CURV 0\n  DISZ 0", "CURV .001\n  DISZ 0"),
            ("DISZ 0", "UNKNOWN 9"),
        ] {
            let input = SINGLET.replacen(old, new, 1);
            assert_ne!(input, SINGLET);
            assert!(Document::from_zmx(&input).is_err(), "{old} → {new}");
        }
    }

    #[test]
    fn cannot_export_unsupported_surfaces_as_centered_bare_glass() {
        let mut l = Lens::triplet();
        for row in [
            Row {
                layers: vec![Layer {
                    index: 1.3,
                    thickness_nm: 100.,
                }],
                ..Default::default()
            },
            Row {
                mirror: true,
                ..Default::default()
            },
            Row {
                tilt: [1., 0.],
                ..Default::default()
            },
            Row {
                shift: [0., 1.],
                ..Default::default()
            },
            Row {
                material: "1.5".into(),
                ..Default::default()
            },
            Row {
                even: [1e-8, 0., 0.],
                ..Default::default()
            },
        ] {
            l.rows[0] = row;
            assert!(Document::new(l.clone()).zmx().is_err());
        }
    }

    #[test]
    #[cfg(unix)]
    fn read_new_or_utf16_exchange_files_without_overwriting() {
        use std::fs;
        let _files = crate::FILE_TESTS.read().unwrap();
        let path = std::env::temp_dir().join(format!("P05-{}.ZMX", std::process::id()));
        let d = Document::from_zmx(SINGLET).unwrap();
        assert!(d.export_zmx(&path.with_extension("json")).is_err());
        d.export_zmx(&path).unwrap();
        assert!(Document::new(Lens::default()).export_zmx(&path).is_err());
        assert_eq!(Document::open(&path).unwrap(), d);
        fs::remove_file(&path).unwrap();
        let bytes = "\u{feff}"
            .encode_utf16()
            .chain(SINGLET.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        let mut new = fs::File::create_new(&path).unwrap();
        std::io::Write::write_all(&mut new, &bytes).unwrap();
        assert_eq!(Document::open(&path).unwrap(), d);
        fs::remove_file(path).unwrap();
    }
}
