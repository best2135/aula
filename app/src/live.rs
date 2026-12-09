//! The running lighting engine, seen from the UI.
//!
//! The engine renders effects on its own thread and streams them to the
//! keyboard. Its frames come back here for the on-screen preview, so the
//! screen shows exactly what the board shows.

use std::sync::{Arc, Mutex};
use std::thread;

use aula_engine::{Config, EngineHandle, FrameSnapshot, State};
use aula_fx::Effect;
use aula_proto::{F75_ANSI, Rgb};
use rune::Waker;

use crate::state::{Cmd, Link};

pub struct Live {
    engine: EngineHandle,
    latest: Arc<Mutex<Option<Vec<Rgb>>>>,
}

/// One frame, reordered to match `F75_ANSI.keys`.
fn layout_colors(snapshot: &FrameSnapshot) -> Vec<Rgb> {
    F75_ANSI
        .keys
        .iter()
        .map(|k| snapshot.frame.get(k.usage).unwrap_or_default())
        .collect()
}

impl Live {
    pub fn start(effect: Effect, brightness: f32, wake: Waker) -> Live {
        let engine = EngineHandle::start(Config {
            effect,
            brightness,
            ..Config::default()
        });
        let latest = Arc::new(Mutex::new(None));
        let frames = engine.subscribe_frames();
        let slot = Arc::clone(&latest);
        // Ends when the engine stops and drops its sender.
        thread::spawn(move || {
            for snapshot in frames {
                if let Ok(mut s) = slot.lock() {
                    *s = Some(layout_colors(&snapshot));
                }
                wake();
            }
        });
        Live { engine, latest }
    }

    pub fn apply(&self, cmds: Vec<Cmd>) {
        for cmd in cmds {
            match cmd {
                Cmd::Effect(effect) => self.engine.set_effect(effect),
                Cmd::Param(name, value) => self.engine.set_param(name, value),
                Cmd::Brightness(v) => self.engine.set_brightness(v),
            };
        }
    }

    pub fn take_frame(&self) -> Option<Vec<Rgb>> {
        self.latest.lock().ok().and_then(|mut s| s.take())
    }

    pub fn link(&self) -> Link {
        match self.engine.status() {
            State::Running => Link::Live,
            State::Unresponsive { .. } => Link::Asleep,
            _ => Link::Searching,
        }
    }
}
