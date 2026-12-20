//! Compile an immutable table per spectral line, sharing geometry checks.
use crate::{
    Design, DesignError, invalid, positive, row,
    schema::{Medium, ObjectKind, Prescription, Wavelength},
};
use meridian_core::{System, glass, spot::MAX_SAMPLES};

pub(super) fn validate(p: &Prescription, wavelengths: &[Wavelength]) -> Result<(), DesignError> {
    let Some(settings) = &p.imaging else {
        if p.schema.minor != 0 {
            return Err(invalid(
                "schema.minor",
                "use version 1.0 for collimated input without imaging settings",
            ));
        }
        if p.object.kind != ObjectKind::CollimatedOnAxis {
            return Err(invalid(
                "object.kind",
                "infinite_fields requires imaging settings",
            ));
        }
        return Ok(());
    };
    if p.schema.minor != 1 {
        return Err(invalid("schema.minor", "imaging requires version 1.1"));
    }
    if p.object.kind != ObjectKind::InfiniteFields {
        return Err(invalid(
            "object.kind",
            "use infinite_fields with imaging settings",
        ));
    }
    if settings.reference_line >= wavelengths.len() {
        return Err(invalid(
            "imaging.reference_line",
            "expected a zero-based wavelength index",
        ));
    }
    let count = settings.fields.len().saturating_mul(wavelengths.len());
    if count == 0 || count > crate::comparison::MAX_COMBINATIONS {
        return Err(invalid(
            "imaging.fields",
            "expected 1 to 4096 field and wavelength combinations",
        ));
    }
    if p.analysis.rings * p.analysis.azimuths > MAX_SAMPLES / count {
        return Err(invalid(
            "analysis",
            "at most 1048576 area samples across all fields and lines",
        ));
    }
    if p.surfaces.len() > MAX_SAMPLES / wavelengths.len() {
        return Err(invalid(
            "wavelengths",
            "spectral surface tables exceed 1048576 entries",
        ));
    }
    let mut total = 0.0;
    for (i, field) in settings.fields.iter().enumerate() {
        if !field.angle_deg.is_finite() || field.angle_deg.abs() >= 90.0 {
            return Err(invalid(
                &format!("imaging.fields[{i}].angle_deg"),
                "field must be strictly between -90 and 90 degrees",
            ));
        }
        total += field.weight;
        if !positive(field.weight) || !total.is_finite() {
            return Err(invalid(
                &format!("imaging.fields[{i}].weight"),
                "expected a positive weight and finite sum",
            ));
        }
    }
    let spectral_total = wavelengths.iter().map(|w| w.weight).sum::<f64>();
    let smallest = wavelengths
        .iter()
        .map(|w| w.weight / spectral_total)
        .fold(1., f64::min)
        * settings
            .fields
            .iter()
            .map(|f| f.weight / total)
            .fold(1., f64::min);
    if !(smallest / (p.analysis.rings * p.analysis.azimuths) as f64).is_normal() {
        return Err(invalid(
            "imaging",
            "normalized sample weight outside numerical range",
        ));
    }
    Ok(())
}

pub(super) fn index(s: &Medium, i: usize, line: f64, imaging: bool) -> Result<f64, DesignError> {
    match s {
        Medium::Constant { index } if positive(*index) => Ok(*index),
        Medium::Constant { .. } => Err(row(i, "medium.index", "expected a positive finite index")),
        Medium::Glass { .. } if !imaging => {
            Err(row(i, "medium", "a glass record requires prescription 1.1"))
        }
        Medium::Glass {
            name,
            source_sha256,
        } => glass::resolve(name, source_sha256)
            .and_then(|g| g.index(line))
            .map_err(|e| row(i, "medium", &format!("{name} at {} nm: {e}", line * 1e9))),
    }
}

pub(super) fn tables(
    p: &Prescription,
    wavelengths: &[Wavelength],
    first: System,
) -> Result<Vec<System>, DesignError> {
    let mut systems = vec![first];
    if p.imaging.is_some() {
        for line in &wavelengths[1..] {
            let indices = p
                .surfaces
                .iter()
                .enumerate()
                .map(|(i, s)| index(&s.medium, i, line.value, true))
                .collect::<Result<Vec<_>, _>>()?;
            systems.push(
                systems[0]
                    .with_indices(&indices)
                    .map_err(|e| row(e.surface, "medium", e.reason))?,
            );
        }
    }
    Ok(systems)
}

impl Design {
    /// Make an independent version 1.1 trial by changing only the glass
    /// immediately after `surface_id`. Use the exact catalog name and source
    /// digest. The caller assigns the trial's revision as in [Self::compile].
    pub fn trial_glass(
        &self,
        surface_id: &str,
        name: &str,
        source_sha256: &str,
        revision: u64,
    ) -> Result<Self, DesignError> {
        let p = self.prescription();
        if (p.schema.major, p.schema.minor) != (1, 1) || p.imaging.is_none() {
            return Err(invalid(
                "schema",
                "glass trials require a version 1.1 imaging project",
            ));
        }
        // Compilation guarantees unique surface IDs and pinned glass records.
        let i = p
            .surfaces
            .iter()
            .position(|s| s.id == surface_id)
            .ok_or_else(|| invalid("surface.id", "expected an existing optical interface ID"))?;
        let Medium::Glass { name: current, .. } = &p.surfaces[i].medium else {
            return Err(row(
                i,
                "medium",
                "select an existing glass instead of a constant index",
            ));
        };
        let next =
            glass::resolve(name, source_sha256).map_err(|e| row(i, "medium", &e.to_string()))?;
        if current == next.name {
            return Err(row(i, "medium", "this glass is already assigned"));
        }
        let mut trial = p.clone();
        trial.surfaces[i].medium = Medium::Glass {
            name: next.name.into(),
            source_sha256: next.source_sha256.into(),
        };
        Self::compile(trial, revision)
    }
}
