//! U26. Run in release mode with --ignored --nocapture --test-threads=1.
//! Includes egui tessellation but excludes native input, GPU and presentation.
use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, vec2};
use std::time::{Duration, Instant};

fn elapsed_ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn paint(b: &mut Bench, ctx: &Context, events: Vec<Event>, width: f32) -> egui::FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 820.))),
        events,
        focused: true,
        ..Default::default()
    };
    let mut output = ctx.run(raw, |ctx| b.paint(ctx));
    let primitives = ctx.tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);
    std::hint::black_box(primitives);
    output
}

fn await_result(b: &mut Bench) {
    let start = Instant::now();
    loop {
        let poll = Instant::now();
        b.collect();
        if b.current() {
            println!(
                "job and view {:.3} ms, UI collection {:.3} ms",
                elapsed_ms(start),
                elapsed_ms(poll)
            );
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(45));
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
#[ignore = "manual release-mode UI timing"]
fn dense_response_time() {
    let n = std::env::var("PUPIL_SIDE")
        .unwrap_or_else(|_| "1024".to_owned())
        .parse::<usize>()
        .unwrap();
    let ctx = Context::default();
    let mut b = Bench::new(&ctx).unwrap();
    let mut source = b.editor.design().prescription().clone();
    source.analysis.rings = n;
    source.analysis.azimuths = n;
    b.load(Design::compile(source, 7).unwrap());
    await_result(&mut b);
    let start = Instant::now();
    paint(&mut b, &ctx, vec![], 1280.);
    println!("{} rays first paint {:.3} ms", n * n, elapsed_ms(start));
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
        ..Default::default()
    };
    let output = ctx.run(input, |ctx| b.paint(ctx));
    let center = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Rect(r) if r.fill == egui::Color32::from_rgb(13, 34, 52) => {
                Some(r.rect.center())
            }
            _ => None,
        })
        .unwrap();
    let pin = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == "Pin baseline" => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .unwrap();
    drop(output);
    println!("chart center {center:?} pin {pin:?}");
    let series = |bench: &mut Bench, label: &str, hover: bool, resize: bool| {
        let mut times = Vec::new();
        for i in 0..34 {
            let pos = if hover {
                center + vec2((i % 23) as f32, 0.)
            } else {
                Pos2::new(2., 2.)
            };
            let width = 1280. + if resize { (i % 19) as f32 } else { 0. };
            let t = Instant::now();
            paint(bench, &ctx, vec![Event::PointerMoved(pos)], width);
            if i >= 4 {
                times.push(elapsed_ms(t));
            }
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{label} p50 {:.3} ms, p95 {:.3} ms",
            (times[14] + times[15]) / 2.,
            times[28]
        );
    };
    series(&mut b, "away", false, false);
    series(&mut b, "hover", true, false);
    b.plots.selected_ray = Some((n * n - 1) as u64);
    series(&mut b, "selected", true, false);
    for pressed in [true, false] {
        paint(
            &mut b,
            &ctx,
            vec![
                Event::PointerMoved(pin),
                Event::PointerButton {
                    pos: pin,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
            1280.,
        );
    }
    let output = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
            ..Default::default()
        },
        |ctx| b.paint(ctx),
    );
    assert!(
        output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()=="Unpin"))
    );
    drop(output);
    b.focus(FocusEdit::Commit(48.625));
    await_result(&mut b);
    let start = Instant::now();
    paint(&mut b, &ctx, vec![], 1280.);
    println!("pinned after focus first paint {:.3} ms", elapsed_ms(start));
    series(&mut b, "pinned", true, false);
    series(&mut b, "pinned resize", true, true);
    b.plots.lock_range_for_test(20.);
    series(&mut b, "pinned clipped resize", true, true);
    let d = b.display.as_ref().unwrap();
    assert!(d.frame.reprojected);
    assert_eq!(d.views.spots.len(), n * n);
    assert_eq!(b.plots.selected_ray, Some((n * n - 1) as u64));
    println!("fit {:?}", d.frame.report.spot);
}
