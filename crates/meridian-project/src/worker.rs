//! Latest-only CPU spot and imaging jobs. See docs/worker.md.
//! The UI owns drafts and its last displayed frame. Only completed jobs
//! matching the current immutable request can leave this worker.

use crate::{
    Design,
    comparison::Comparison,
    job::{JobError, Report, Run},
    schema::Sampling,
};
use meridian_core::{Cancelled, RayResult, spot};
use std::{
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

/// Bound memory for selected layout paths independently of the area sample.
pub const MAX_LAYOUT_RAYS: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    /// Unique within this worker. Revisions can recur across undo and preview.
    pub id: u64,
    pub revision: u64,
    pub sampling: Sampling,
    pub gap_m: f64,
    /// Empty for imaging. Oversized spot selections retain just the first 65 IDs to report the error.
    pub layout_ids: Arc<[u64]>,
}

/// One launch and terminal state per sample, in stable order.
pub struct Exits {
    pub pupil: spot::Pupil,
    pub results: Vec<RayResult>,
}

pub struct Frame {
    pub report: Report,
    pub exits: Arc<Exits>,
    /// Same indices as exits.results. Failures have no detector position.
    pub intercepts_m: Vec<Option<[f64; 2]>>,
    pub reprojected: bool,
}

/// A completed comparison and the exact design that produced it.
/// Cloning shares both allocations. Revision numbers can coincide across
/// documents, so callers cannot assemble a snapshot from separate parts.
#[derive(Clone)]
pub struct ImagingSnapshot {
    design: Arc<Design>,
    report: Arc<Comparison>,
}

impl ImagingSnapshot {
    /// Compute synchronously, returning no snapshot on cancellation or failure.
    pub fn compute(design: Arc<Design>, cancel: &AtomicBool) -> Result<Self, JobError> {
        let report = Arc::new(design.compare(cancel)?);
        Ok(Self { design, report })
    }

    pub fn design(&self) -> &Arc<Design> {
        &self.design
    }

    pub fn report(&self) -> &Arc<Comparison> {
        &self.report
    }
}

pub struct Completion<T = Arc<Frame>> {
    pub ticket: Ticket,
    pub design: Arc<Design>,
    pub result: Result<T, JobError>,
}

// Prepared output is caller-defined. As with the wake callback, keep a
// panic in its destructor from taking the worker down on a stale result.
fn discard<T>(old: Option<Completion<T>>) {
    if let Some(job) = old {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(job)));
    }
}

struct Request {
    ticket: Ticket,
    design: Arc<Design>,
    cancel: AtomicBool,
}

impl Request {
    fn check(&self) -> Result<(), JobError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        Ok(())
    }
}

// Keep the most recent complete frame. A revision alone is insufficient:
// distinct documents and unrelated preview edits can use the same number.
struct Cache {
    design: Arc<Design>,
    layout_ids: Arc<[u64]>,
    frame: Arc<Frame>,
}

impl Cache {
    fn matches(&self, request: &Request) -> bool {
        if self.layout_ids != request.ticket.layout_ids {
            return false;
        }
        // Compare all source fields except the detector gap, including IDs
        // used by failure counts and any future sampling settings.
        let mut source = self.design.prescription().clone();
        let current = request.design.prescription();
        source.surfaces.last_mut().unwrap().gap = current.surfaces.last().unwrap().gap;
        &source == current
    }

    fn refocus(
        &self,
        design: &Design,
        check: impl FnMut() -> Result<(), JobError>,
    ) -> Result<Report, JobError> {
        let exits = &self.frame.exits;
        let mut spot = spot::analyze_checked(
            &exits.results,
            &exits.pupil.weights,
            design.rear_z_m(),
            design.gap_m(),
            check,
        )?;
        spot.best = spot.best.filter(|s| design.clears_optics(s.gap_m));
        let old = &self.frame.report;
        Ok(Report {
            revision: design.revision(),
            first_order: old.first_order,
            spot,
            transmitted_rings: old.transmitted_rings,
            status_counts: old.status_counts.clone(),
            failures: old.failures.clone(),
        })
    }
}

fn compute(request: &Request, cache: &mut Option<Cache>) -> Result<Arc<Frame>, JobError> {
    request.check()?;
    let ticket = &request.ticket;
    let design = &request.design;
    if ticket.layout_ids.len() > MAX_LAYOUT_RAYS {
        return Err(format!("select at most {MAX_LAYOUT_RAYS} layout rays").into());
    }
    let count = ticket.sampling.rings * ticket.sampling.azimuths;
    if ticket.layout_ids.iter().any(|&id| id >= count as u64) {
        return Err("layout ray ID outside the pupil sample".into());
    }
    let (report, exits, reprojected) = match cache.as_ref() {
        Some(hit) if hit.matches(request) => {
            request.check()?;
            (
                hit.refocus(design, || request.check())?,
                hit.frame.exits.clone(),
                true,
            )
        }
        _ => {
            *cache = None;
            let Run {
                pupil,
                results,
                report,
            } = design.analyze(&ticket.layout_ids, &request.cancel)?;
            report.require_resolved()?;
            (report, Arc::new(Exits { pupil, results }), false)
        }
    };

    request.check()?;
    let rear_z_m = design.rear_z_m();
    let mut intercepts_m = Vec::with_capacity(exits.results.len());
    for chunk in exits.results.chunks(4096) {
        request.check()?;
        for ray in chunk {
            intercepts_m.push(spot::intercept(ray.outcome, rear_z_m, ticket.gap_m)?);
        }
    }
    request.check()?;
    let frame = Arc::new(Frame {
        report,
        exits,
        intercepts_m,
        reprojected,
    });
    *cache = Some(Cache {
        design: design.clone(),
        layout_ids: ticket.layout_ids.clone(),
        frame: frame.clone(),
    });
    Ok(frame)
}

struct State<T> {
    // The running task holds its own Arc. The slot holds only the latest
    // request, even if the user makes many edits while a trace winds down.
    current: Option<Arc<Request>>,
    pending: bool,
    ready: Option<Completion<T>>,
    stop: bool,
}

impl<T> State<T> {
    fn replace(&mut self, next: Option<Arc<Request>>) -> Option<Completion<T>> {
        if let Some(old) = self.current.take() {
            old.cancel.store(true, Ordering::Relaxed);
        }
        self.pending = next.is_some();
        self.current = next;
        self.ready.take()
    }

    // Return rejected or evicted outputs to be dropped outside the mutex.
    // A caller-supplied result can own large buffers or run custom Drop code.
    fn publish(
        &mut self,
        job: &Arc<Request>,
        result: Result<T, JobError>,
    ) -> Option<Completion<T>> {
        let done = Completion {
            ticket: job.ticket.clone(),
            design: job.design.clone(),
            result,
        };
        // This allocation owns the snapshot, all settings and the request ID.
        // Pointer identity also distinguishes retries of exactly the same job.
        if self.ready.is_some()
            || !self
                .current
                .as_ref()
                .is_some_and(|now| Arc::ptr_eq(now, job))
        {
            return Some(done);
        }
        self.ready = Some(done);
        None
    }
}

struct Shared<T> {
    state: Mutex<State<T>>,
    work: Condvar,
}

impl<T> Shared<T> {
    fn next(&self) -> Option<Arc<Request>> {
        let mut state = self
            .work
            .wait_while(self.state.lock().unwrap(), |s| !s.stop && !s.pending)
            .unwrap();
        state.pending = false;
        state.current.clone()
    }
}

/// One sleeping CPU thread, one pending request and one completion slot.
/// Drop cancels any work and joins the thread.
pub struct SpotWorker<T = Arc<Frame>> {
    queue: Queue<T>,
}

/// One latest-only worker for multi-field CPU comparisons. Each request
/// computes all configured fields and wavelengths without using a spot cache.
pub struct ComparisonWorker<T = Arc<Comparison>> {
    queue: Queue<T>,
}

struct Queue<T> {
    shared: Arc<Shared<T>>,
    thread: Option<JoinHandle<()>>,
    serial: u64,
}

impl SpotWorker {
    /// Call wake on the worker thread when a result is ready. It should
    /// request a repaint and return promptly. Always get data through poll.
    pub fn new(wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        Self::with_output(wake, |_, frame, _| Ok(frame))
    }
}

impl<T: Send + 'static> SpotWorker<T> {
    /// Prepare a typed result on the same worker before publishing it.
    /// Long passes must call check regularly. Replacement, cancellation and
    /// panic handling cover preparation just as they cover the trace.
    pub fn with_output(
        wake: impl Fn() + Send + 'static,
        mut prepare: impl FnMut(
            Arc<Design>,
            Arc<Frame>,
            &dyn Fn() -> Result<(), JobError>,
        ) -> Result<T, JobError>
        + Send
        + 'static,
    ) -> io::Result<Self> {
        let mut cache = None;
        Self::start(wake, move |request| {
            let frame = compute(request, &mut cache)?;
            request.check()?;
            prepare(request.design.clone(), frame, &|| request.check())
        })
    }

    fn start(
        wake: impl Fn() + Send + 'static,
        execute: impl FnMut(&Request) -> Result<T, JobError> + Send + 'static,
    ) -> io::Result<Self> {
        Ok(Self {
            queue: Queue::start("spot", wake, execute)?,
        })
    }

    /// Replace any running, pending or uncollected request. The snapshot
    /// includes the detector gap and full sampling settings from the design.
    /// Unsupported imaging jobs and bad selections return errors via poll.
    pub fn submit(&mut self, design: &Design, layout_ids: &[u64]) -> Ticket {
        self.queue.submit(Arc::new(design.clone()), layout_ids)
    }

    /// Discard uncollected successes and errors, even after a wake signal.
    pub fn cancel(&mut self) {
        self.queue.cancel();
    }

    /// True until the latest request is collected or cancelled.
    pub fn is_busy(&self) -> bool {
        self.queue.is_busy()
    }

    /// Collect the current request once. Never wait for computation.
    pub fn poll(&mut self) -> Option<Completion<T>> {
        self.queue.poll()
    }
}

impl ComparisonWorker {
    /// Request a repaint on completion. Consume results only through poll.
    pub fn new(wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        Self::with_output(wake, |_, comparison, _| Ok(comparison))
    }
}

impl<T: Send + 'static> ComparisonWorker<T> {
    /// Prepare views on the comparison thread. Check for cancellation
    /// during long passes and return promptly even when the UI is closing.
    pub fn with_output(
        wake: impl Fn() + Send + 'static,
        mut prepare: impl FnMut(
            Arc<Design>,
            Arc<Comparison>,
            &dyn Fn() -> Result<(), JobError>,
        ) -> Result<T, JobError>
        + Send
        + 'static,
    ) -> io::Result<Self> {
        Self::with_snapshot(wake, move |snapshot, check| {
            prepare(snapshot.design, snapshot.report, check)
        })
    }

    /// Prepare a result while retaining the design and its comparison together.
    /// Call `check` regularly to stop work when the request is replaced or cancelled.
    pub fn with_snapshot(
        wake: impl Fn() + Send + 'static,
        mut prepare: impl FnMut(
            ImagingSnapshot,
            &dyn Fn() -> Result<(), JobError>,
        ) -> Result<T, JobError>
        + Send
        + 'static,
    ) -> io::Result<Self> {
        let queue = Queue::start("comparison", wake, move |request| {
            let snapshot = ImagingSnapshot::compute(request.design.clone(), &request.cancel)?;
            request.check()?;
            prepare(snapshot, &|| request.check())
        })?;
        Ok(Self { queue })
    }

    /// Opt in to verifying a 1.0 source as a separate on-axis study.
    /// The completion keeps the submitted design. The prepared snapshot
    /// binds the checked 1.1 copy to its own report, retaining the source
    /// revision. Inputs that already have imaging settings trace normally.
    pub fn with_study_copies(
        wake: impl Fn() + Send + 'static,
        mut prepare: impl FnMut(
            ImagingSnapshot,
            &dyn Fn() -> Result<(), JobError>,
        ) -> Result<T, JobError>
        + Send
        + 'static,
    ) -> io::Result<Self> {
        let queue = Queue::start("study", wake, move |request| {
            let source = &request.design;
            let snapshot = if source.imaging().is_some() {
                ImagingSnapshot::compute(source.clone(), &request.cancel)?
            } else {
                let (design, report) = source.checked_study(source.revision(), &request.cancel)?;
                ImagingSnapshot {
                    design: Arc::new(design),
                    report: Arc::new(report),
                }
            };
            request.check()?;
            prepare(snapshot, &|| request.check())
        })?;
        Ok(Self { queue })
    }

    /// Snapshot a design and replace any outstanding job. Missing imaging
    /// settings or other calculation failures arrive through poll.
    pub fn submit(&mut self, design: &Design) -> Ticket {
        self.submit_shared(Arc::new(design.clone()))
    }

    /// Reuse an immutable snapshot without cloning its spectral systems.
    pub fn submit_shared(&mut self, design: Arc<Design>) -> Ticket {
        self.queue.submit(design, &[])
    }

    /// Discard uncollected successes and errors, even after a wake signal.
    pub fn cancel(&mut self) {
        self.queue.cancel();
    }

    /// True until the latest request is collected or cancelled.
    pub fn is_busy(&self) -> bool {
        self.queue.is_busy()
    }

    /// Collect the current request once. Never wait for computation.
    pub fn poll(&mut self) -> Option<Completion<T>> {
        self.queue.poll()
    }
}

impl<T: Send + 'static> Queue<T> {
    fn start(
        kind: &'static str,
        wake: impl Fn() + Send + 'static,
        mut execute: impl FnMut(&Request) -> Result<T, JobError> + Send + 'static,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                current: None,
                pending: false,
                ready: None,
                stop: false,
            }),
            work: Condvar::new(),
        });
        let worker = shared.clone();
        let thread = thread::Builder::new()
            .name(format!("meridian-{kind}"))
            .spawn(move || {
                while let Some(request) = worker.next() {
                    // Keep the next edit usable if a calculation unwinds.
                    let result = catch_unwind(AssertUnwindSafe(|| execute(&request)))
                        .unwrap_or_else(|_| Err(format!("{kind} calculation panicked").into()));
                    let rejected = worker.state.lock().unwrap().publish(&request, result);
                    if rejected.is_none() {
                        // Never call application code while holding the mutex.
                        let _ = catch_unwind(AssertUnwindSafe(&wake));
                    } else {
                        discard(rejected);
                    }
                }
            })?;
        Ok(Self {
            shared,
            thread: Some(thread),
            serial: 0,
        })
    }

    fn submit(&mut self, design: Arc<Design>, layout_ids: &[u64]) -> Ticket {
        self.serial = self.serial.checked_add(1).expect("request ID exhausted");
        let ticket = Ticket {
            id: self.serial,
            revision: design.revision(),
            sampling: design.prescription().analysis,
            gap_m: design.gap_m(),
            layout_ids: layout_ids[..layout_ids.len().min(MAX_LAYOUT_RAYS + 1)].into(),
        };
        let request = Arc::new(Request {
            ticket: ticket.clone(),
            design,
            cancel: AtomicBool::new(false),
        });
        let evicted = self.shared.state.lock().unwrap().replace(Some(request));
        self.shared.work.notify_one();
        discard(evicted);
        ticket
    }

    fn cancel(&mut self) {
        let evicted = self.shared.state.lock().unwrap().replace(None);
        discard(evicted);
    }

    fn is_busy(&self) -> bool {
        self.shared.state.lock().unwrap().current.is_some()
    }

    fn poll(&mut self) -> Option<Completion<T>> {
        let mut state = self.shared.state.lock().unwrap();
        let ready = state.ready.take()?;
        state.current = None;
        Some(ready)
    }
}

impl<T> Drop for Queue<T> {
    fn drop(&mut self) {
        let evicted = {
            let mut state = self.shared.state.lock().unwrap();
            state.stop = true;
            state.replace(None)
        };
        self.shared.work.notify_one();
        discard(evicted);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Shape;
    use std::{
        sync::mpsc::{self, Receiver},
        time::{Duration, Instant},
    };

    const TIMEOUT: Duration = Duration::from_secs(5);

    fn singlet() -> Design {
        Design::load(include_str!("../../../examples/singlet.json"), 7).unwrap()
    }

    fn worker() -> (SpotWorker, Receiver<()>) {
        let (send, receive) = mpsc::channel();
        (
            SpotWorker::new(move || send.send(()).unwrap()).unwrap(),
            receive,
        )
    }

    fn run(
        worker: &mut SpotWorker,
        ready: &Receiver<()>,
        design: &Design,
        layout: &[u64],
    ) -> Completion {
        let ticket = worker.submit(design, layout);
        assert!(worker.is_busy());
        ready.recv_timeout(TIMEOUT).unwrap();
        let done = worker.poll().unwrap();
        assert_eq!(ticket, done.ticket);
        assert_eq!(done.design.to_json(), design.to_json());
        assert_eq!(done.design.revision(), ticket.revision);
        assert!(!worker.is_busy());
        assert!(worker.poll().is_none());
        done
    }

    #[test]
    fn unresolved_rays_never_enter_the_refocus_cache() {
        let (mut w, ready) = worker();
        let uncertain = Design::load(
            include_str!("../../../data/validation/grazing-lens.json"),
            2,
        )
        .unwrap();
        let mut p = uncertain.prescription().clone();
        p.surfaces[0].gap += 1e-8;
        let good = Design::compile(p.clone(), 1).unwrap();
        let first = run(&mut w, &ready, &good, &[4]).result.unwrap();
        assert!(first.report.spot.current.is_some());
        for design in [&uncertain, &uncertain.trial_detector(0.016, 3).unwrap()] {
            let err = run(&mut w, &ready, design, &[4])
                .result
                .err()
                .expect("unresolved")
                .to_string();
            assert!(err.contains("grazing") && err.contains("rear"), "{err}");
        }
        let corrected = Design::compile(p, 4).unwrap();
        let recovered = run(&mut w, &ready, &corrected, &[4]).result.unwrap();
        assert!(!recovered.reprojected);
        assert_eq!(recovered.report.spot, first.report.spot);
        let moved = corrected.trial_detector(0.016, 5).unwrap();
        let fresh = run(&mut w, &ready, &moved, &[4]).result.unwrap();
        assert!(fresh.reprojected && Arc::ptr_eq(&fresh.exits, &recovered.exits));
        assert_eq!(fresh.report.spot.current.unwrap().gap_m, moved.gap_m());
    }

    #[test]
    fn transmitting_rings_survive_reprojection_and_change_with_the_pupil() {
        let (mut w, ready) = worker();
        let mut p = singlet().prescription().clone();
        // One transmitted ring spans more than two worker chunks.
        p.analysis.rings = 4;
        p.analysis.azimuths = 8205;
        p.surfaces[0].semi_diameter = 2.5;
        let lens = Design::compile(p.clone(), 1).unwrap();
        let a = run(&mut w, &ready, &lens, &[]).result.unwrap();
        assert_eq!(a.report.spot.transmitted, 8205);
        assert_eq!(a.report.transmitted_rings, 1);
        assert!(a.report.sampling_warning().is_some());
        let gap = a.report.spot.best.unwrap().gap_m;
        assert!((gap * 1e3 - 49.05478076353024).abs() < 1e-10);
        let moved = lens.trial_detector(gap, 2).unwrap();
        let b = run(&mut w, &ready, &moved, &[]).result.unwrap();
        assert!(b.reprojected && Arc::ptr_eq(&a.exits, &b.exits));
        assert_eq!(b.report.transmitted_rings, 1);
        assert_eq!(b.report.sampling_warning(), a.report.sampling_warning());
        assert!(b.report.spot.current.unwrap().rms_radius_m < 1e-14);

        p.analysis.rings = 8;
        let finer = Design::compile(p.clone(), 3).unwrap();
        let c = run(&mut w, &ready, &finer, &[]).result.unwrap();
        assert!(!c.reprojected);
        assert_eq!(c.report.transmitted_rings, 2);
        assert_eq!(c.report.sampling_warning(), None);
        p.surfaces[0].semi_diameter = 0.1;
        let dark = Design::compile(p, 4).unwrap();
        let d = run(&mut w, &ready, &dark, &[]).result.unwrap();
        assert_eq!(d.report.transmitted_rings, 0);
        assert_eq!(d.report.sampling_warning(), None);
    }

    #[test]
    fn focus_only_reuses_exits_and_matches_a_complete_cpu_job() {
        let (mut w, ready) = worker();
        let mut p = singlet().prescription().clone();
        p.surfaces[0].semi_diameter = 4.0;
        let layout = [0, 2047];
        let original = Design::compile(p.clone(), 8).unwrap();
        let a = run(&mut w, &ready, &original, &layout).result.unwrap();
        assert!(!a.reprojected);
        assert_eq!(a.exits.results[0].path.len(), 2);
        assert_eq!(a.exits.results[2047].path.len(), 1);
        assert!(a.intercepts_m[2047].is_none());
        p.surfaces[1].gap = 48.625;
        let focused = Design::compile(p, 9).unwrap();
        let b = run(&mut w, &ready, &focused, &layout).result.unwrap();
        assert!(b.reprojected);
        assert!(Arc::ptr_eq(&a.exits, &b.exits));
        assert_ne!(a.intercepts_m[0], b.intercepts_m[0]);
        assert_eq!(a.report.revision, 8);
        assert_eq!(b.report.revision, 9);
        let fresh = focused.analyze(&layout, &AtomicBool::new(false)).unwrap();
        assert_eq!(b.report.spot, fresh.report.spot);
        assert_eq!(b.report.first_order, fresh.report.first_order);
        assert_eq!(b.report.failures, fresh.report.failures);
        assert_eq!(b.report.status_counts, fresh.report.status_counts);
        assert_eq!(b.exits.results, fresh.results);
        for (point, ray) in b.intercepts_m.iter().zip(fresh.results) {
            assert_eq!(
                *point,
                spot::intercept(ray.outcome, focused.rear_z_m(), focused.gap_m()).unwrap()
            );
        }
    }

    #[test]
    fn interrupt_a_cached_fit_inside_the_weight_pass_then_retry() {
        let (wake, ready) = mpsc::channel();
        let (pause, paused) = mpsc::channel();
        let (resume, gate) = mpsc::channel();
        let (report, interrupted) = mpsc::channel();
        let mut cache = None;
        let mut worker = SpotWorker::start(
            move || wake.send(()).unwrap(),
            move |request| {
                if request.ticket.id != 2 {
                    return compute(request, &mut cache);
                }
                let mut checks = 0;
                let error = cache
                    .as_ref()
                    .unwrap()
                    .refocus(&request.design, || {
                        checks += 1;
                        if checks == 2 {
                            pause.send(()).unwrap();
                            gate.recv_timeout(TIMEOUT).unwrap();
                        }
                        request.check()
                    })
                    .unwrap_err();
                // Assertions belong on the test thread. The worker traps panics.
                report.send((checks, error.is::<Cancelled>())).unwrap();
                Err(error)
            },
        )
        .unwrap();

        let mut p = singlet().prescription().clone();
        p.analysis.rings = 1024;
        let d = Design::compile(p.clone(), 7).unwrap();
        let original = run(&mut worker, &ready, &d, &[]).result.unwrap();
        p.surfaces[1].gap = 48.625;
        let focused = Design::compile(p, 8).unwrap();
        worker.submit(&focused, &[]);
        paused.recv_timeout(TIMEOUT).unwrap();
        worker.cancel();
        resume.send(()).unwrap();
        assert_eq!(interrupted.recv_timeout(TIMEOUT).unwrap(), (2, true));
        let retry = run(&mut worker, &ready, &focused, &[]).result.unwrap();
        assert!(Arc::ptr_eq(&original.exits, &retry.exits));
        assert_eq!(retry.report.spot.current.unwrap().gap_m, focused.gap_m());
    }

    #[test]
    fn projected_best_focus_must_still_clear_unsampled_glass() {
        let (mut w, ready) = worker();
        let mut p = singlet().prescription().clone();
        p.object.beam_diameter = 2.;
        p.surfaces[0].semi_diameter = 3.;
        p.surfaces[0].shape = Shape::Sphere { radius: 20. };
        p.surfaces[0].gap = 59.;
        p.surfaces[1].shape = Shape::Sphere { radius: 10. };
        for (i, gap) in [20., 21.].into_iter().enumerate() {
            p.surfaces[1].gap = gap;
            let design = Design::compile(p.clone(), i as u64).unwrap();
            let frame = run(&mut w, &ready, &design, &[]).result.unwrap();
            assert_eq!(frame.reprojected, i == 1);
            assert!(frame.report.spot.current.is_some());
            assert!(frame.report.spot.best.is_none());
        }
    }

    #[test]
    fn same_revision_different_model_sampling_or_paths_invalidates_exits() {
        let (mut w, ready) = worker();
        let mut p = singlet().prescription().clone();
        for i in 0..5 {
            match i {
                1 => p.surfaces[0].shape = Shape::Sphere { radius: 55. },
                2 => p.analysis.rings /= 2,
                3 => p.surfaces[1].id = "exit".to_owned(),
                _ => (),
            }
            let d = Design::compile(p.clone(), 7).unwrap();
            let id = u64::from(i == 4);
            let done = run(&mut w, &ready, &d, &[id]);
            assert_eq!(done.ticket.sampling, p.analysis);
            let frame = done.result.unwrap();
            assert!(!frame.reprojected);
            assert_eq!(
                frame.exits.results.len(),
                p.analysis.rings * p.analysis.azimuths
            );
            assert!(!frame.exits.results[id as usize].path.is_empty());
        }
    }

    #[test]
    fn blocked_trace_is_cancelled_and_pending_previews_coalesce() {
        let (started, jobs) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (wake, ready) = mpsc::channel();
        let (check, cancelled) = mpsc::channel();
        let mut w = SpotWorker::start(
            move || wake.send(()).unwrap(),
            move |r| {
                if r.ticket.id == 1 {
                    // Gate a real CPU trace after its first of four chunks.
                    let mut chunks = 0;
                    let job = r.design.run(meridian_core::Paths::None, &r.cancel, |_| {
                        chunks += 1;
                        if chunks == 1 {
                            started.send(r.ticket.id).unwrap();
                            gate.recv_timeout(TIMEOUT).unwrap();
                        }
                        Ok(())
                    });
                    let error = job.err().expect("obsolete trace must stop");
                    check.send((chunks, error.is::<Cancelled>())).unwrap();
                    return Err(error);
                }
                started.send(r.ticket.id).unwrap();
                compute(r, &mut None)
            },
        )
        .unwrap();
        let committed = singlet();
        let mut draft = committed.prescription().clone();
        draft.analysis.rings = 1024;
        let dense = Design::compile(draft, 8).unwrap();
        let first = w.submit(&dense, &[]);
        assert_eq!(jobs.recv_timeout(TIMEOUT).unwrap(), first.id);
        for _ in 0..100 {
            w.submit(&dense, &[0]);
        }
        // Cancel the last preview and restore the earlier committed revision.
        w.cancel();
        assert!(!w.is_busy());
        let latest = w.submit(&committed, &[1]);
        release.send(()).unwrap();
        assert_eq!(cancelled.recv_timeout(TIMEOUT).unwrap(), (1, true));
        assert_eq!(jobs.recv_timeout(TIMEOUT).unwrap(), latest.id);
        ready.recv_timeout(TIMEOUT).unwrap();
        let done = w.poll().unwrap();
        assert_eq!(done.ticket, latest);
        assert_eq!(done.result.unwrap().report.revision, 7);
        assert!(jobs.try_recv().is_err());
        assert!(ready.try_recv().is_err());
    }

    #[test]
    fn rapidly_moving_the_sensor_publishes_only_the_last_requested_gap() {
        let (mut w, ready) = worker();
        let mut p = singlet().prescription().clone();
        let mut latest = w.submit(&singlet(), &[]);
        for step in 0..128 {
            p.surfaces[1].gap = 48.0 + f64::from(step) / 128.0;
            let design = Design::compile(p.clone(), 7).unwrap();
            latest = w.submit(&design, &[0]);
        }
        // Older wake signals can already be queued by the event loop.
        let deadline = Instant::now() + TIMEOUT;
        let done = loop {
            if let Some(done) = w.poll() {
                break done;
            }
            ready
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap();
        };
        assert_eq!(done.ticket, latest);
        let spot = done.result.unwrap().report.spot.current.unwrap();
        assert_eq!(spot.gap_m, latest.gap_m);
        assert_eq!(spot.gap_m, done.design.gap_m());
    }

    #[test]
    fn stale_success_and_error_arriving_last_cannot_replace_a_current_completion() {
        let (mut w, ready) = worker();
        let d = singlet();
        let first = w.submit(&d, &[]);
        ready.recv_timeout(TIMEOUT).unwrap();
        let (old, old_frame) = {
            let s = w.queue.shared.state.lock().unwrap();
            (
                s.current.clone().unwrap(),
                s.ready.as_ref().unwrap().result.as_ref().unwrap().clone(),
            )
        };
        let latest = w.submit(&d, &[]);
        assert_ne!(first.id, latest.id);
        ready.recv_timeout(TIMEOUT).unwrap();
        {
            let mut state = w.queue.shared.state.lock().unwrap();
            assert!(state.publish(&old, Ok(old_frame)).is_some());
            assert!(state.publish(&old, Err("late error".into())).is_some());
        }
        let done = w.poll().unwrap();
        assert_eq!(done.ticket, latest);
        assert!(done.result.is_ok());
        assert!(w.poll().is_none());
    }

    #[test]
    fn rejected_and_evicted_payloads_drop_after_unlocking() {
        struct Probe(std::sync::Weak<Shared<Probe>>, mpsc::Sender<bool>);
        impl Drop for Probe {
            fn drop(&mut self) {
                let shared = self.0.upgrade().unwrap();
                self.1.send(shared.state.try_lock().is_ok()).unwrap();
                panic!("test destructor panic");
            }
        }

        let (entered, painting) = mpsc::channel();
        let (finish, release) = mpsc::channel();
        let (wake, ready) = mpsc::channel();
        let (resume, paused) = mpsc::channel();
        let (notify, dropped) = mpsc::channel();
        let mut worker = SpotWorker::with_output(
            move || {
                wake.send(()).unwrap();
                paused.recv_timeout(TIMEOUT).unwrap();
            },
            move |_, _, _| {
                entered.send(()).unwrap();
                Ok(release.recv_timeout(TIMEOUT).unwrap())
            },
        )
        .unwrap();
        for reject in [true, false] {
            worker.submit(&singlet(), &[]);
            painting.recv_timeout(TIMEOUT).unwrap();
            if reject {
                worker.cancel();
            }
            finish
                .send(Probe(Arc::downgrade(&worker.queue.shared), notify.clone()))
                .unwrap();
            if !reject {
                ready.recv_timeout(TIMEOUT).unwrap();
                worker.cancel();
            }
            assert!(dropped.recv_timeout(TIMEOUT).unwrap());
        }
        resume.send(()).unwrap();
    }

    #[test]
    fn a_replaced_presentation_cannot_publish_on_a_matching_revision() {
        let (wake, ready) = mpsc::channel();
        let (started, paused) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let (observed, cancelled) = mpsc::channel();
        let mut sequence = 0;
        let mut worker = SpotWorker::with_output(
            move || wake.send(()).unwrap(),
            move |_, frame, check| {
                sequence += 1;
                if sequence <= 2 {
                    started.send(sequence).unwrap();
                    resume.recv_timeout(TIMEOUT).unwrap();
                    observed
                        .send(check().is_err_and(|e| e.is::<Cancelled>()))
                        .unwrap();
                }
                // Even a non-cooperative preparer returning a stale success
                // cannot replace the latest completion.
                Ok((sequence, frame.report.revision))
            },
        )
        .unwrap();
        let d = singlet();
        worker.submit(&d, &[]);
        assert_eq!(paused.recv_timeout(TIMEOUT).unwrap(), 1);
        assert!(worker.is_busy() && worker.poll().is_none());
        worker.cancel();
        release.send(()).unwrap();
        assert!(cancelled.recv_timeout(TIMEOUT).unwrap());
        worker.submit(&d, &[]);
        assert_eq!(paused.recv_timeout(TIMEOUT).unwrap(), 2);
        let latest = worker.submit(&d, &[]);
        release.send(()).unwrap();
        assert!(cancelled.recv_timeout(TIMEOUT).unwrap());
        ready.recv_timeout(TIMEOUT).unwrap();
        let job = worker.poll().unwrap();
        assert_eq!(job.ticket, latest);
        assert_eq!(job.result.unwrap(), (3, d.revision()));
        assert!(ready.try_recv().is_err());
    }

    #[test]
    fn cancellation_after_wake_discards_success_or_failure_and_allows_retry() {
        let (mut w, ready) = worker();
        let d = singlet();
        for ids in [&[][..], &[2048]] {
            w.submit(&d, ids);
            ready.recv_timeout(TIMEOUT).unwrap();
            w.cancel();
            assert!(w.poll().is_none());
            assert!(!w.is_busy());
        }
        let bad = run(&mut w, &ready, &d, &[0; MAX_LAYOUT_RAYS * 100]);
        assert_eq!(bad.ticket.layout_ids.len(), MAX_LAYOUT_RAYS + 1);
        assert!(bad.result.is_err());
        let comparison = Design::load(include_str!("../../../examples/crown.json"), 7).unwrap();
        let err = run(&mut w, &ready, &comparison, &[]).result.err().unwrap();
        assert!(err.to_string().contains("compare"));
        assert!(run(&mut w, &ready, &d, &[]).result.is_ok());
    }

    #[test]
    fn dropping_a_busy_worker_cancels_and_joins_without_delivering() {
        let (wake, ready) = mpsc::channel();
        let (start, started) = mpsc::channel();
        let (finish, finished) = mpsc::channel();
        let mut w: SpotWorker = SpotWorker::start(
            move || wake.send(()).unwrap(),
            move |r| {
                start.send(()).unwrap();
                let start = Instant::now();
                while r.check().is_ok() && start.elapsed() < TIMEOUT {
                    thread::yield_now();
                }
                finish.send(r.check().is_err()).unwrap();
                Err(Cancelled.into())
            },
        )
        .unwrap();
        w.submit(&singlet(), &[]);
        started.recv_timeout(TIMEOUT).unwrap();
        drop(w);
        assert!(finished.try_recv().unwrap());
        assert!(ready.try_recv().is_err());
    }

    const CROWN: &str = include_str!("../../../examples/crown.json");
    const ACHROMAT: &str = include_str!("../../../examples/achromat.json");

    #[test]
    fn imaging_snapshot_checks_cancellation_and_shares_both_allocations() {
        let design = Arc::new(Design::load(CROWN, 7).unwrap());
        let cancel = AtomicBool::new(true);
        assert!(
            ImagingSnapshot::compute(design.clone(), &cancel).is_err_and(|e| e.is::<Cancelled>())
        );

        cancel.store(false, Ordering::Relaxed);
        let snapshot = ImagingSnapshot::compute(design.clone(), &cancel).unwrap();
        let copy = snapshot.clone();
        assert!(Arc::ptr_eq(snapshot.design(), &design));
        assert!(Arc::ptr_eq(copy.design(), &design));
        assert!(Arc::ptr_eq(copy.report(), snapshot.report()));
        assert_eq!(copy.report().revision, design.revision());
    }

    #[test]
    fn study_copy_worker_distinguishes_the_original_from_the_checked_result() {
        let (wake, ready) = mpsc::channel();
        let mut worker = ComparisonWorker::with_study_copies(
            move || wake.send(()).unwrap(),
            |snapshot, check| {
                check()?;
                Ok(snapshot)
            },
        )
        .unwrap();
        let source = Arc::new(singlet());
        let ticket = worker.submit_shared(source.clone());
        ready.recv_timeout(TIMEOUT).unwrap();
        let done = worker.poll().unwrap();
        assert_eq!(done.ticket, ticket);
        assert!(Arc::ptr_eq(&done.design, &source));
        let study = done.result.unwrap();
        assert!(source.imaging().is_none());
        assert_eq!(study.design().imaging().unwrap().fields.len(), 1);
        assert_eq!(study.design().revision(), source.revision());
        assert_eq!(study.report().revision, source.revision());
        assert_eq!(
            study.report().fields[0].lines[0].metrics.unwrap().spot,
            source
                .analyze(&[], &AtomicBool::new(false))
                .unwrap()
                .report
                .spot
        );
        let mut invalid = source.prescription().clone();
        invalid.stop = "rear".into();
        let bad = Design::compile(invalid, source.revision()).unwrap();
        worker.submit(&bad);
        ready.recv_timeout(TIMEOUT).unwrap();
        let err = worker.poll().unwrap().result.err().unwrap();
        assert!(err.to_string().contains("first surface"));
        worker.submit_shared(source.clone());
        ready.recv_timeout(TIMEOUT).unwrap();
        worker.cancel();
        assert!(worker.poll().is_none());
        let other = Arc::new(Design::load(CROWN, source.revision()).unwrap());
        worker.submit_shared(other.clone());
        ready.recv_timeout(TIMEOUT).unwrap();
        let study = worker.poll().unwrap().result.unwrap();
        assert!(Arc::ptr_eq(study.design(), &other));
    }

    #[test]
    fn comparison_matches_the_cli_calculation_and_retains_its_snapshot() {
        use crate::comparison::{LineReport, Sample};
        fn rays(line: &LineReport) -> impl Iterator<Item = &Sample> {
            line.samples.iter().chain([&line.chief]).chain(&line.fan)
        }

        let (wake, ready) = mpsc::channel();
        let mut worker = ComparisonWorker::new(move || wake.send(()).unwrap()).unwrap();
        for source in [CROWN, ACHROMAT] {
            let design = Arc::new(Design::load(source, 7).unwrap());
            let ticket = worker.submit_shared(design.clone());
            assert!(ticket.layout_ids.is_empty());
            assert_eq!(ticket.sampling, design.prescription().analysis);
            assert_eq!(ticket.gap_m, design.gap_m());
            // The CLI export computes a fresh comparison at the common detector.
            let reference = design.compare(&AtomicBool::new(false)).unwrap();
            ready.recv_timeout(TIMEOUT).unwrap();
            let done = worker.poll().unwrap();
            assert_eq!(ticket, done.ticket);
            assert!(Arc::ptr_eq(&done.design, &design));
            let actual = done.result.unwrap();
            assert_eq!(actual.revision, ticket.revision);
            assert_eq!(actual.first_order, reference.first_order);
            assert_eq!(actual.rms_radius_m, reference.rms_radius_m);
            assert_eq!(actual.axial_color_m, reference.axial_color_m);
            assert_eq!(actual.fields.len(), reference.fields.len());
            for (field, expected) in actual.fields.iter().zip(reference.fields) {
                assert_eq!(field.combined, expected.combined);
                assert_eq!(field.lines.len(), expected.lines.len());
                for (a, b) in field.lines.iter().zip(expected.lines) {
                    assert_eq!(a.metrics, b.metrics);
                    assert_eq!(a.status_counts, b.status_counts);
                    assert_eq!(a.samples.len(), b.samples.len());
                    assert_eq!(a.fan.len(), b.fan.len());
                    for (x, y) in rays(a).zip(rays(&b)) {
                        assert_eq!(x.id, y.id);
                        assert_eq!(x.aimed, y.aimed);
                        assert_eq!(x.sensor_m, y.sensor_m);
                        assert_eq!(x.fan_y_m, y.fan_y_m);
                    }
                }
            }
            assert!(!worker.is_busy() && worker.poll().is_none());
        }
    }

    #[test]
    fn comparisons_coalesce_and_reject_stale_views_and_errors_at_one_revision() {
        let (wake, ready) = mpsc::channel();
        let (enter, paused) = mpsc::channel();
        let (resume, gate) = mpsc::channel();
        let (observe, cancelled) = mpsc::channel();
        let mut sequence = 0;
        let mut worker = ComparisonWorker::with_snapshot(
            move || wake.send(()).unwrap(),
            move |snapshot, check| {
                sequence += 1;
                if sequence <= 2 {
                    enter.send(snapshot.clone()).unwrap();
                    gate.recv_timeout(TIMEOUT).unwrap();
                    observe
                        .send(check().is_err_and(|e| e.is::<Cancelled>()))
                        .unwrap();
                    // A non-cooperative preparer can return either kind of late result.
                    if sequence == 2 {
                        return Err("obsolete error".into());
                    }
                }
                Ok((sequence, snapshot))
            },
        )
        .unwrap();
        let crown = Arc::new(Design::load(CROWN, 7).unwrap());
        let achromat = Arc::new(Design::load(ACHROMAT, 7).unwrap());
        worker.submit_shared(crown.clone());
        let first = paused.recv_timeout(TIMEOUT).unwrap();
        assert!(Arc::ptr_eq(first.design(), &crown));
        for _ in 0..100 {
            worker.submit_shared(crown.clone());
        }
        let old = worker.submit_shared(achromat.clone());
        resume.send(()).unwrap();
        assert!(cancelled.recv_timeout(TIMEOUT).unwrap());
        let second = paused.recv_timeout(TIMEOUT).unwrap();
        assert!(Arc::ptr_eq(second.design(), &achromat));
        // The two documents share a revision, but their detector gaps differ.
        assert_ne!(crown.gap_m(), achromat.gap_m());
        for snapshot in [&first, &second] {
            let spot = snapshot.report().fields[0].combined.unwrap().spot;
            assert_eq!(spot.current.unwrap().gap_m, snapshot.design().gap_m());
        }
        assert!(worker.is_busy() && worker.poll().is_none());
        let latest = worker.submit_shared(achromat.clone());
        assert_ne!(old.id, latest.id);
        resume.send(()).unwrap();
        assert!(cancelled.recv_timeout(TIMEOUT).unwrap());
        ready.recv_timeout(TIMEOUT).unwrap();
        let done = worker.poll().unwrap();
        assert_eq!(done.ticket, latest);
        let (count, snapshot) = done.result.unwrap();
        assert_eq!((count, snapshot.report().revision), (3, 7));
        assert!(Arc::ptr_eq(snapshot.design(), &achromat));
        assert!(Arc::ptr_eq(snapshot.design(), &done.design));
        assert_eq!(snapshot.report().rms_radius_m, second.report().rms_radius_m);
        assert!(ready.try_recv().is_err());
    }

    #[test]
    fn comparison_cancel_after_wake_and_retry_after_wrong_document() {
        let (wake, ready) = mpsc::channel();
        let mut worker = ComparisonWorker::new(move || wake.send(()).unwrap()).unwrap();
        let crown = Design::load(CROWN, 7).unwrap();
        let first = worker.submit(&crown);
        ready.recv_timeout(TIMEOUT).unwrap();
        worker.cancel();
        assert!(!worker.is_busy() && worker.poll().is_none());
        worker.submit(&singlet());
        ready.recv_timeout(TIMEOUT).unwrap();
        let error = worker.poll().unwrap().result.unwrap_err();
        assert!(error.to_string().contains("imaging settings"));
        let retry = worker.submit(&crown);
        assert_ne!(first.id, retry.id);
        ready.recv_timeout(TIMEOUT).unwrap();
        let done = worker.poll().unwrap();
        assert_eq!(done.ticket, retry);
        assert!(done.result.is_ok());
    }

    #[test]
    fn dropping_a_comparison_joins_active_preparation() {
        let (wake, ready) = mpsc::channel();
        let (start, started) = mpsc::channel();
        let (exit, finished) = mpsc::channel();
        let mut worker = ComparisonWorker::with_output(
            move || wake.send(()).unwrap(),
            move |_, _, check| {
                start.send(()).unwrap();
                let deadline = Instant::now() + TIMEOUT;
                while check().is_ok() && Instant::now() < deadline {
                    thread::yield_now();
                }
                exit.send(check().is_err_and(|e| e.is::<Cancelled>()))
                    .unwrap();
                Ok(())
            },
        )
        .unwrap();
        worker.submit(&Design::load(CROWN, 7).unwrap());
        started.recv_timeout(TIMEOUT).unwrap();
        drop(worker);
        assert!(finished.try_recv().unwrap());
        assert!(ready.try_recv().is_err());
    }
}
