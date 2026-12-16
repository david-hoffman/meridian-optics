// Meridian U30. Exercise AT-SPI GetState with a pending redraw on Linux.
// SPDX-License-Identifier: MIT

use super::*;
use crate::{Adapter, AdapterCallback, AppContext, Event, WindowBounds};
use accesskit::{ActionHandler, Node as RawNode, Tree as RawTree, TreeUpdate};
use std::{
    cell::Cell,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(5);

thread_local! {
    // Pause exactly the test reader, after it has acquired the tree.
    static PAUSE: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
}

pub(super) fn after_lookup() {
    if let Some(pause) = PAUSE.take() {
        pause();
    }
}

struct Handler;

impl AdapterCallback for Handler {
    fn register_interfaces(&self, _: &Adapter, _: NodeId, _: InterfaceSet) {}
    fn unregister_interfaces(&self, _: &Adapter, _: NodeId, _: InterfaceSet) {}
    fn emit_event(&self, _: &Adapter, _: Event) {}
}

impl ActionHandler for Handler {
    fn do_action(&mut self, _: ActionRequest) {}
}

#[test]
fn state_query_completes_while_a_redraw_waits() {
    let app = AppContext::new(None);
    let id = NodeId(1);
    let initial = TreeUpdate {
        nodes: vec![(id, RawNode::new(Role::Window))],
        tree: Some(RawTree::new(id)),
        focus: id,
    };
    let adapter = Adapter::new(
        &app,
        Handler,
        initial,
        true,
        WindowBounds::default(),
        Handler,
    );
    let node = adapter.platform_node(id);
    let context = node.upgrade_context().unwrap();
    assert!(node.state().contains(State::Active));
    assert!(node.relative(NodeId(99)).state().contains(State::Defunct));

    let (entered, held) = mpsc::channel();
    let (resume, waiting) = mpsc::channel();
    let (done, result) = mpsc::channel();
    let reader = thread::spawn(move || {
        PAUSE.set(Some(Box::new(move || {
            entered.send(()).unwrap();
            waiting.recv_timeout(TIMEOUT).unwrap();
        })));
        done.send(node.state()).unwrap();
    });
    held.recv_timeout(TIMEOUT).unwrap();
    let writer = thread::spawn(move || {
        let mut adapter = adapter;
        adapter.update(TreeUpdate {
            nodes: vec![],
            tree: None,
            focus: id,
        });
        adapter
    });

    // Rust's Linux RwLock refuses another reader once the writer is queued.
    // At this point only the paused reader holds the lock. A second read in
    // GetState would block forever, so bound the wait for the reader's reply.
    let deadline = Instant::now() + TIMEOUT;
    while context.tree.try_read().is_ok() {
        assert!(Instant::now() < deadline, "redraw did not queue");
        thread::yield_now();
    }
    resume.send(()).unwrap();
    let state = result
        .recv_timeout(TIMEOUT)
        .expect("AT-SPI state query stalled behind a waiting redraw");
    assert!(state.contains(State::Active));
    reader.join().unwrap();
    let mut adapter = writer.join().unwrap();
    adapter.update_window_focus_state(false);
    assert!(!adapter.platform_node(id).state().contains(State::Active));
}
