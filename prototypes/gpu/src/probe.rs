use crate::{
    device::Device,
    wire::{self, CAPACITY, Decoded, RETRIES},
};
use meridian_core::{Backend, Cancelled, Cpu, Paths, Ray, RayResult, System};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub struct Job<'a> {
    pub revision: u64,
    pub latest: &'a AtomicU64,
    pub cancel: &'a AtomicBool,
}

impl Job<'_> {
    fn check(&self) -> Result<(), Cancelled> {
        if self.cancel.load(Ordering::Relaxed)
            || self.revision != self.latest.load(Ordering::Acquire)
        {
            return Err(Cancelled);
        }
        Ok(())
    }
}

// Keep diagnostic allocations out of the sweep and its timed path.
#[cfg(test)]
#[derive(Debug)]
pub struct Retry {
    pub index: usize,
    pub id: u64,
    pub reason: usize,
    // An input guard fires before the first surface.
    pub surface: Option<usize>,
}

#[derive(Debug, Default)]
pub struct Preview {
    pub results: Vec<RayResult>,
    pub deferred: [usize; RETRIES.len()],
    #[cfg(test)]
    pub retries: Vec<Retry>,
    pub fallback: Option<String>,
    pub chunks: usize,
}

// Only the probe can request device work. The application continues to use Cpu.
pub struct Probe(pub Result<Device, String>);

impl Probe {
    pub fn trace(
        &mut self,
        job: &Job<'_>,
        system: &System,
        rays: &[Ray],
    ) -> Result<Preview, Cancelled> {
        job.check()?;
        let trial = match &mut self.0 {
            Err(e) => Err(e.clone()),
            Ok(device) => match wire::surfaces(system) {
                Err(e) => Err(e),
                Ok(geometry) => {
                    let result = device.prepare(job.revision, geometry).and_then(|()| {
                        let front = system.surfaces()[0].vertex_z;
                        run(job, system, rays, |part| {
                            let nonce = device.next_nonce()?;
                            let input: Vec<_> = part
                                .iter()
                                .enumerate()
                                .map(|(i, ray)| wire::pack(*ray, front, nonce, i))
                                .collect();
                            let output = device.dispatch(&input)?;
                            Ok((input, output))
                        })
                    });
                    // Never reuse a failed device or its pending readback.
                    if let Err(error) = &result {
                        self.0 = Err(error.clone());
                    }
                    result
                }
            },
        };
        job.check()?;
        let preview = match trial {
            Ok(Some(output)) => output,
            Ok(None) => return Err(Cancelled),
            Err(reason) => Preview {
                results: Cpu.trace_batch(system, rays, Paths::None, job.cancel)?,
                fallback: Some(reason),
                ..Default::default()
            },
        };
        job.check()?;
        Ok(preview)
    }
}

fn run(
    job: &Job<'_>,
    system: &System,
    rays: &[Ray],
    mut dispatch: impl FnMut(&[Ray]) -> Result<(Vec<wire::Slot>, Vec<wire::Slot>), String>,
) -> Result<Option<Preview>, String> {
    let mut preview = Preview::default();
    preview
        .results
        .try_reserve_exact(rays.len())
        .map_err(|e| e.to_string())?;
    for part in rays.chunks(CAPACITY) {
        if job.check().is_err() {
            return Ok(None);
        }
        let (input, output) = dispatch(part)?;
        if job.check().is_err() {
            return Ok(None);
        }
        if input.len() != part.len() || output.len() != part.len() {
            return Err("incomplete device response".into());
        }
        preview.chunks += 1;
        for ((slot, expected), ray) in output.into_iter().zip(&input).zip(part) {
            let result = match wire::decode(slot, expected, system)? {
                Decoded::Final(outcome) => RayResult {
                    id: ray.id,
                    outcome,
                    path: Vec::new(),
                },
                Decoded::Retry(reason) => {
                    preview.deferred[reason] += 1;
                    #[cfg(test)]
                    preview.retries.push(Retry {
                        index: preview.results.len(),
                        id: ray.id,
                        reason,
                        surface: (reason != 0).then_some(slot.id[2] as usize),
                    });
                    system.trace(std::slice::from_ref(ray)).pop().unwrap()
                }
            };
            preview.results.push(result);
        }
    }
    Ok(Some(preview))
}

#[cfg(test)]
mod tests {
    use super::*;
    use meridian_core::{LAUNCH_Z, singlet, spot};

    #[test]
    fn cancelled_or_stale_readback_is_discarded_before_retry() {
        let system = System::new(singlet().into()).unwrap();
        let rays = spot::disk(0.005, LAUNCH_Z, 129, 128).unwrap().rays;
        for stale in [false, true] {
            let job = Job {
                revision: 6,
                latest: &AtomicU64::new(6),
                cancel: &AtomicBool::new(false),
            };
            let mut submissions = 0;
            let result = run(&job, &system, &rays, |part| {
                assert_eq!(part.len(), CAPACITY);
                submissions += 1;
                if stale {
                    job.latest.store(7, Ordering::Release);
                } else {
                    job.cancel.store(true, Ordering::Release);
                }
                Ok((vec![], vec![]))
            })
            .unwrap();
            assert!(result.is_none());
            assert_eq!(submissions, 1);
        }
    }

    #[test]
    fn no_adapter_or_device_fault_keeps_full_cpu_output_and_cancellation_wins() {
        let system = System::new(singlet().into()).unwrap();
        let rays = spot::disk(0.005, LAUNCH_Z, 3, 4).unwrap().rays;
        for reason in [
            "no adapter",
            "device loss",
            "allocation failed",
            "invalid response",
        ] {
            let mut probe = Probe(Err(reason.to_owned()));
            let job = Job {
                revision: 3,
                latest: &AtomicU64::new(3),
                cancel: &AtomicBool::new(false),
            };
            let preview = probe.trace(&job, &system, &rays).unwrap();
            assert_eq!(preview.results, system.trace(&rays));
            assert_eq!(preview.fallback.as_deref(), Some(reason));
            assert!(preview.retries.is_empty());
            job.latest.store(4, Ordering::Release);
            assert!(probe.trace(&job, &system, &rays).is_err());
            job.latest.store(3, Ordering::Release);
            job.cancel.store(true, Ordering::Relaxed);
            assert!(probe.trace(&job, &system, &rays).is_err());
        }
    }
}
