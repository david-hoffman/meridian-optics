//! Protocol 1. Each array element consists solely of aligned 16-byte lanes.
use bytemuck::{Pod, Zeroable};
use meridian_core::{Failure, Outcome, Ray, System};

pub const VERSION: u32 = 1;
pub const MAX_SURFACES: usize = 32;
pub const CAPACITY: usize = 16_384;
pub const WORKGROUP: u32 = 64;
pub const RETRIES: [&str; 5] = ["input", "intersection", "rim", "critical", "direction"];

#[repr(C, align(16))]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct Interface {
    pub shape: [f32; 4], // previous vertex gap, signed curvature, radius of aperture, n_in/n_out
    pub tag: [u32; 4],   // 1 plane, 2 sphere
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct Slot {
    pub p: [f32; 4], // launch z from front vertex, exit z from last vertex
    pub d: [f32; 4],
    pub id: [u32; 4],    // id low/high, zero-based surface, status
    pub stamp: [u32; 4], // protocol, dispatch nonce, local slot, completion marker
}

pub fn surfaces(system: &System) -> Result<Vec<Interface>, String> {
    let rows = system.surfaces();
    if !(1..=MAX_SURFACES).contains(&rows.len()) {
        return Err("outside surface-count envelope".into());
    }
    let mut prior = rows[0].vertex_z;
    let mut index = 1.0;
    let mut packed = Vec::with_capacity(rows.len());
    for (i, s) in rows.iter().enumerate() {
        let gap = s.vertex_z - prior;
        let ratio = index / s.n_after;
        // Exclude frames where rounding global f64 positions can erase
        // substantial sag before comparing forward travel with the CPU.
        if s.vertex_z.abs() > 16_384.0
            || (i > 0 && !(1e-6..=2.0).contains(&gap))
            || !(1e-6..=1.0).contains(&s.semi_diameter)
            || !(0.25..=4.0).contains(&ratio)
            || (ratio != 1.0 && ratio as f32 == 1.0)
            || s.radius.is_some_and(|r| !(1e-6..=1e9).contains(&r.abs()))
        {
            return Err(format!("surface {i} outside geometric or index envelope"));
        }
        packed.push(Interface {
            shape: [
                gap as f32,
                s.radius.map_or(0.0, |r| r.recip()) as f32,
                s.semi_diameter as f32,
                ratio as f32,
            ],
            tag: [if s.radius.is_some() { 2 } else { 1 }, 0, 0, 0],
        });
        prior = s.vertex_z;
        index = s.n_after;
    }
    Ok(packed)
}

fn pair(id: u64) -> [u32; 2] {
    [id as u32, (id >> 32) as u32]
}

pub fn pack(ray: Ray, front: f64, nonce: u32, slot: usize) -> Slot {
    let [lo, hi] = pair(ray.id);
    let mut input = Slot {
        p: [0.0; 4],
        d: [0.0; 4],
        id: [lo, hi, 0, 10], // unresolved input, CPU must see the original
        stamp: [VERSION, nonce, slot as u32, 0],
    };
    let [x, y, z] = ray.position;
    let [u, v, w] = ray.direction;
    let z = z - front;
    if [x, y, z].iter().all(|a| a.abs() <= 2.0)
        && [u, v, w].iter().all(|a| a.is_finite())
        && w > 0.0
    {
        let scale = u.abs().max(v.abs()).max(w);
        let [u, v, w] = [u, v, w].map(|a| a / scale);
        let norm = (u * u + v * v + w * w).sqrt();
        if w / norm >= 0.001 {
            input.p = [x as f32, y as f32, z as f32, 0.0];
            input.d = [u, v, w, 0.0].map(|a| (a / norm) as f32);
            input.id[3] = 0;
        }
    }
    input
}

#[derive(Debug, PartialEq)]
pub enum Decoded {
    Final(Outcome),
    Retry(usize),
}

pub fn decode(record: Slot, expected: &Slot, system: &System) -> Result<Decoded, String> {
    let [_, _, surface, status] = record.id;
    let surface = surface as usize;
    let rows = system.surfaces();
    if record.stamp[..3] != expected.stamp[..3]
        || record.stamp[3] != 1
        || record.id[..2] != expected.id[..2]
        || surface >= rows.len()
        || (expected.id[3] == 10) != (status == 10)
        || !record.p.into_iter().chain(record.d).all(f32::is_finite)
    {
        return Err("stale, missing or malformed device record".into());
    }
    let reason = match status {
        1 => {
            let [x, y, z, _] = record.p.map(f64::from);
            let [u, v, w, _] = record.d.map(f64::from);
            let last = rows[surface];
            let h = x.hypot(y);
            if surface + 1 != rows.len()
                || h > last.semi_diameter
                || w <= 0.0
                || (u * u + v * v + w * w - 1.0).abs() > 2e-5
                || !(last.vertex_z + z).is_finite()
                || (last.vertex_z + z - last.z_at(h)).abs() > 2e-6
            {
                return Err("invalid transmitted exit state".into());
            }
            return Ok(Decoded::Final(Outcome::Transmitted {
                position: [x, y, last.vertex_z + z],
                direction: [u, v, w],
            }));
        }
        2 => Failure::Miss,
        3 => Failure::Clipped,
        4 => Failure::TotalInternalReflection,
        5 => Failure::NonForward,
        10..=14 => return Ok(Decoded::Retry((status - 10) as usize)),
        _ => return Err("unrecognized device status".into()),
    };
    Ok(Decoded::Final(Outcome::Failed { surface, reason }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn abi_offsets_and_strides() {
        assert_eq!(align_of::<Slot>(), 16);
        assert_eq!(align_of::<Interface>(), 16);
        assert_eq!(size_of::<[Slot; 2]>(), 128);
        assert_eq!(size_of::<[Interface; 2]>(), 64);
        assert_eq!(offset_of!(Slot, p), 0);
        assert_eq!(offset_of!(Slot, d), 16);
        assert_eq!(offset_of!(Slot, id), 32);
        assert_eq!(offset_of!(Slot, stamp), 48);
        assert_eq!(offset_of!(Interface, tag), 16);
    }

    #[test]
    fn rejected_input_stays_finite_and_bad_output_is_rejected() {
        let system = System::new(meridian_core::singlet().to_vec()).unwrap();
        let mut ray = Ray {
            id: 0xfedcba9800000123,
            position: [0.0, 0.0, -0.001],
            direction: [0., 0., 1.],
        };
        let input = pack(ray, 0.0, 73, 4);
        let mut out = input;
        out.id[2] = 1;
        out.id[3] = 1;
        out.stamp[3] = 1;
        out.p[2] = 0.0;
        assert!(decode(out, &input, &system).is_ok());
        for i in 0..4 {
            let mut bad = out;
            bad.stamp[i] ^= 1;
            assert!(decode(bad, &input, &system).is_err());
            bad = out;
            bad.id[i] = u32::MAX;
            assert!(decode(bad, &input, &system).is_err());
        }
        out.d[1] = f32::NAN;
        assert!(decode(out, &input, &system).is_err());
        ray.position[2] = f64::NAN;
        let invalid = pack(ray, 0.0, 73, 5);
        assert_eq!(invalid.id[3], 10);
        assert!(invalid.p.iter().all(|x| x.is_finite()));
    }
}
