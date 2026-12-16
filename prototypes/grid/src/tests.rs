use super::*;
use egui::{ImeEvent, Modifiers, Pos2, RawInput, Rect, accesskit::Role, vec2};

fn frame(grid: &mut Grid, ctx: &Context, events: Vec<Event>, scale: f32) -> egui::FullOutput {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(840., 580.) / scale)),
        events,
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    ctx.run(input, |ctx| grid.show(ctx))
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn focus_survives_virtualization_and_scaling() {
    for scale in [1., 1.5, 2.] {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut grid = Grid::default();
        frame(&mut grid, &ctx, vec![], scale);
        frame(
            &mut grid,
            &ctx,
            vec![key(Key::End), key(Key::ArrowRight)],
            scale,
        );
        let output = frame(&mut grid, &ctx, vec![], scale);
        assert_eq!(output.pixels_per_point, scale);
        let tree = output.platform_output.accesskit_update.unwrap();
        let cells: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == Role::Cell)
            .collect();
        assert!(cells.len() < 25 * COLUMNS.len());
        let (_, focus) = cells.iter().find(|(id, _)| *id == tree.focus).unwrap();
        assert_eq!(focus.label(), Some("Surface 200, Gap (mm)"));
        assert_eq!(focus.is_selected(), Some(true));
        assert_eq!(focus.value(), Some("12.5"));
        assert!(focus.description().unwrap().starts_with("12.5."));
        let bounds = focus.bounds().unwrap();
        assert!(bounds.y1 <= 580. / f64::from(scale));
        assert!(bounds.y0 > 0.);
        frame(&mut grid, &ctx, vec![key(Key::Tab); 3], scale);
        frame(&mut grid, &ctx, vec![key(Key::Enter)], scale);
        let output = frame(&mut grid, &ctx, vec![], scale);
        let ime = output.platform_output.ime.unwrap();
        assert!(ime.rect.left() >= 0. && ime.rect.right() <= 840. / scale);
    }
}

#[test]
fn invalid_draft_has_repair_text_and_escape_preserves_value() {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut grid = Grid::default();
    let mut step = |events| frame(&mut grid, &ctx, events, 1.);
    step(vec![]);
    step(vec![Event::Paste("8".into())]);
    step(vec![key(Key::Enter)]);
    let tree = step(vec![]).platform_output.accesskit_update.unwrap();
    let (_, editor) = tree.nodes.iter().find(|(id, _)| *id == tree.focus).unwrap();
    assert_eq!(editor.role(), Role::TextInput);
    assert!(editor.description().unwrap().contains("semi-diameter"));
    assert!(editor.invalid().is_some());
    step(vec![key(Key::Escape)]);
    let output = step(vec![Event::Copy]);
    assert!(
        output
            .platform_output
            .commands
            .iter()
            .any(|cmd| matches!(cmd, egui::OutputCommand::CopyText(text) if text == "50"))
    );
    assert_eq!(grid.rows[0][0], "50");
}

#[test]
fn composition_and_tab_commit_to_the_right_row() {
    let ctx = Context::default();
    let mut grid = Grid::default();
    let mut step = |events| frame(&mut grid, &ctx, events, 1.);
    step(vec![]);
    step(vec![key(Key::Tab); 4]);
    step(vec![key(Key::Enter)]);
    step(vec![]);
    step(vec![Event::Ime(ImeEvent::Enabled)]);
    step(vec![Event::Ime(ImeEvent::Preedit("e".into()))]);
    step(vec![Event::Ime(ImeEvent::Commit("Étalon ± 2 µm".into()))]);
    step(vec![key(Key::Tab)]);
    assert_eq!(grid.rows[0][4], "Étalon ± 2 µm");
    assert_eq!((grid.row, grid.col), (1, 0));
}

#[test]
fn row_checks_are_local_and_finite() {
    let mut grid = Grid::default();
    for value in ["0", "NaN", "1e999", "9.999", "-1"] {
        assert!(grid.validate(value).is_err());
    }
    assert!(grid.validate("-10").is_ok());
    grid.col = 1;
    assert!(grid.validate("-1").is_err());
    grid.col = 3;
    assert!(grid.validate("51").is_err());
}
