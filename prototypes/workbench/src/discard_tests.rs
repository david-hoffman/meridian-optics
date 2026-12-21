use super::*;
use egui::{
    Event, Key, Modifiers,
    accesskit::{ActionRequest, Node, NodeId, Role, TreeUpdate},
};

fn frame(b: &mut Bench, ctx: &Context, events: Vec<Event>) -> TreeUpdate {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(770., 600.),
        )),
        events,
        focused: true,
        ..Default::default()
    };
    ctx.run(input, |ctx| b.paint(ctx))
        .platform_output
        .accesskit_update
        .unwrap()
}

fn dirty() -> (Bench, Context) {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut b = Bench::new(&ctx).unwrap();
    b.focus(FocusEdit::Commit(48.625));
    frame(&mut b, &ctx, vec![]);
    assert!(b.dirty());
    (b, ctx)
}

fn press(b: &mut Bench, ctx: &Context, key: Key) {
    let events = [true, false].map(|pressed| Event::Key {
        key,
        pressed,
        physical_key: None,
        modifiers: Modifiers::NONE,
        repeat: false,
    });
    frame(b, ctx, events.into());
}

fn button<'a>(tree: &'a TreeUpdate, label: &str) -> &'a (NodeId, Node) {
    tree.nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Button && node.label() == Some(label))
        .unwrap_or_else(|| panic!("missing {label}"))
}

fn open(b: &mut Bench, ctx: &Context, action: Action) -> TreeUpdate {
    b.ask(ctx, action);
    frame(b, ctx, vec![]); // Allow egui to measure the modal.
    let tree = frame(b, ctx, vec![]);
    assert_eq!(tree.focus, button(&tree, "Keep editing").0);
    tree
}

#[test]
fn every_opening_has_fresh_buttons_that_describe_the_pending_action() {
    let (mut b, ctx) = dirty();
    let before = b.editor.design().to_json().to_owned();
    let mut seen = std::collections::HashSet::new();
    let opening = "Opening another project will discard your edits.";
    for (action, reason) in [
        (
            Action::New,
            "Starting a new prescription will discard your edits.",
        ),
        (Action::Open(false), opening),
        (Action::Open(true), opening),
        (
            Action::Reset,
            "Loading the example singlet will discard your edits.",
        ),
        (
            Action::Restore,
            "Restoring a copy will discard your current edits.",
        ),
        (Action::Quit, "Quitting will discard your edits."),
    ] {
        b.file_announcement = Some("Project saved");
        let tree = open(&mut b, &ctx, action);
        assert!(b.file_announcement.is_none());
        let description = format!("Unsaved changes. {reason}");
        let status = egui::accesskit::NodeId(egui::Id::new("file-result").value());
        let node = &tree.nodes.iter().find(|n| n.0 == status).unwrap().1;
        assert_eq!(node.live(), Some(egui::accesskit::Live::Polite));
        assert_eq!(node.label(), Some(description.as_str()));
        #[cfg(target_os = "macos")]
        assert_eq!(node.value(), Some(description.as_str()));
        for label in ["Keep editing", "Discard and continue"] {
            let (id, node) = button(&tree, label);
            assert!(seen.insert(*id), "reused {label} for {reason}");
            assert_eq!(node.description(), Some(description.as_str()));
        }
        press(&mut b, &ctx, Key::Escape);
        let closed = frame(&mut b, &ctx, vec![]);
        let node = &closed.nodes.iter().find(|n| n.0 == status).unwrap().1;
        assert_eq!(node.live(), None);
        assert_eq!(node.label(), None);
        assert!(!b.blocked() && !b.quitting && b.dirty());
        assert_eq!(b.editor.design().to_json(), before);
    }
}

#[test]
fn reopening_after_tab_and_escape_defaults_to_preserving_the_draft() {
    let (mut b, ctx) = dirty();
    let before = b.editor.design().to_json().to_owned();
    b.table.restore_draft(
        &ctx,
        &mut b.editor,
        meridian_project::recovery::DraftText {
            row: 1,
            column: Column::Radius,
            text: "bad".into(),
        },
    );
    frame(&mut b, &ctx, vec![]);
    let first = open(&mut b, &ctx, Action::New);
    // The reader gets the warning from the focused button when leaving
    // a field. Repeating it on the live status would interrupt the first.
    let status = egui::accesskit::NodeId(egui::Id::new("file-result").value());
    assert_eq!(
        first.nodes.iter().find(|n| n.0 == status).unwrap().1.live(),
        None
    );
    let discard = button(&first, "Discard and continue").0;
    press(&mut b, &ctx, Key::Tab);
    assert_eq!(frame(&mut b, &ctx, vec![]).focus, discard);
    press(&mut b, &ctx, Key::Escape);
    frame(&mut b, &ctx, vec![]);
    assert!(b.confirm.is_none() && b.table.editing());
    let second = open(&mut b, &ctx, Action::New);
    assert_ne!(first.focus, second.focus);
    // A late activation from the old dialog must not discard this edit.
    let stale = Event::AccessKitActionRequest(ActionRequest {
        action: egui::accesskit::Action::Click,
        target: discard,
        data: None,
    });
    assert_eq!(frame(&mut b, &ctx, vec![stale]).focus, second.focus);
    assert!(matches!(b.confirm, Some(Action::New)));
    press(&mut b, &ctx, Key::Enter);
    frame(&mut b, &ctx, vec![]);
    assert!(!b.blocked() && b.table.editing() && b.dirty());
    assert_eq!(b.editor.draft().unwrap().text, "bad");
    assert_eq!(b.editor.design().to_json(), before);
}

#[test]
fn tab_keeps_the_destructive_button_focused_until_deliberate_enter() {
    let (mut b, ctx) = dirty();
    let tree = open(&mut b, &ctx, Action::New);
    press(&mut b, &ctx, Key::Tab);
    let settled = frame(&mut b, &ctx, vec![]);
    assert_eq!(settled.focus, button(&tree, "Discard and continue").0);
    assert!(b.dirty() && b.confirm.is_some());
    press(&mut b, &ctx, Key::Enter);
    assert!(b.confirm.is_none() && b.untitled == Untitled::Starter && !b.dirty());
}
