//! Shared host-side G01/G02 workload definitions. Bump the workload
//! version whenever geometry, launch sampling or detector settings change.
use meridian_core::{LAUNCH_Z, Surface, System, glass, singlet, spot};

#[derive(Clone, Copy)]
pub enum Scene {
    Singlet,
    Train,
}
pub const SCENES: [Scene; 2] = [Scene::Singlet, Scene::Train];
pub const SIDES: [usize; 4] = [16, 64, 256, 1024];

pub struct Case {
    pub name: &'static str,
    pub system: System,
    pub first: System,
    pub gap_m: f64,
    pub pupil: spot::Pupil,
}

impl Case {
    pub fn new(scene: Scene, side: usize) -> Self {
        let mut pupil = spot::disk(0.005, LAUNCH_Z, side, side).expect("generate CPU workload");
        let (name, lens, gap_m) = match scene {
            Scene::Singlet => ("singlet_v1", singlet().to_vec(), 2.9 / 59.0),
            Scene::Train => {
                // Stress case derived from examples/achromat.json. Repeat its
                // group three times and intentionally vignette the final face.
                let slope = 3.0_f64.to_radians().tan();
                for ray in &mut pupil.rays {
                    ray.position[1] += LAUNCH_Z * slope;
                    ray.direction[1] = slope;
                }
                let crown = glass::N_BK7.index(glass::D_M).unwrap();
                let flint = glass::N_F2.index(glass::D_M).unwrap();
                let mut train = vec![Surface {
                    vertex_z: 0.0,
                    radius: None,
                    semi_diameter: 0.005,
                    n_after: 1.0,
                }];
                for group in 0..3 {
                    for (z, r, n_after) in [
                        (1.0, 45.721293, crown),
                        (5.0, -41.931312, flint),
                        (8.0, -544.625022, 1.0),
                    ] {
                        train.push(Surface {
                            vertex_z: (z + 12.0 * f64::from(group)) * 1e-3,
                            radius: Some(r * 1e-3),
                            semi_diameter: 0.008,
                            n_after,
                        });
                    }
                }
                train.last_mut().unwrap().semi_diameter = 0.004;
                ("three_doublets_d_3deg_v1", train, 0.025)
            }
        };
        let first = System::new(vec![lens[0]]).unwrap();
        let system = System::new(lens).unwrap();
        Self {
            name,
            system,
            first,
            gap_m,
            pupil,
        }
    }
}
