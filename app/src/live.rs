//! The running lighting engine, seen from the UI.
//!
//! The engine renders effects on its own thread and streams them to the
//! keyboard. Its frames come back here for the on-screen preview, so the
//! screen shows exactly what the board shows.

use std::sync::{Arc, Mutex};
use std::thread;

use std::sync::mpsc::Receiver;

use aula_engine::{
    Config, DeviceInfo, DeviceOpError, EngineHandle, FrameSnapshot, State, TimedKeyEvent,
};
use aula_fx::Effect;
use aula_hid::Transport;
use aula_proto::{F75_ANSI, Keymap, Layer, Model, Rgb};
use rune::Waker;

use crate::device::Facts;
use crate::state::{Cmd, Link};

type KeymapReply = Receiver<Result<Keymap, DeviceOpError>>;

/// Reading the keyboard's keymap once it first answers.
enum Fetch {
    /// Waiting for the keyboard to come online.
    Waiting,
    /// Reads in flight, one per layer still unanswered.
    Reading(Vec<(Layer, KeymapReply)>),
    Done,
}

pub struct Live {
    engine: EngineHandle,
    latest: Arc<Mutex<Option<Vec<Rgb>>>>,
    keys: Receiver<TimedKeyEvent>,
    fetch: Fetch,
}

fn facts(info: DeviceInfo) -> Facts {
    Facts {
        model: info.model.map(|m| match m {
            Model::F75 => "AULA F75".to_owned(),
            Model::F99 => "AULA F99".to_owned(),
            Model::Unknown(id) => format!("Unknown model 0x{id:02x}"),
        }),
        firmware: info.firmware.map(|f| f.to_string()),
        transport: info.transport.map(|t| match t {
            Transport::Dongle => "2.4 GHz receiver",
            Transport::Wired => "USB cable",
        }),
        battery: info.battery,
    }
}

/// One frame, reordered to match `F75_ANSI.keys`.
fn layout_colors(snapshot: &FrameSnapshot) -> Vec<Rgb> {
    F75_ANSI
        .keys
        .iter()
        .map(|k| snapshot.frame.get(k.led).unwrap_or_default())
        .collect()
}

impl Live {
    pub fn start(effect: Effect, brightness: f32, wake: Waker) -> Live {
        let engine = EngineHandle::start(Config {
            effect,
            brightness,
            ..Config::default()
        });
        let keys = engine.subscribe_keys();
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
        Live {
            engine,
            latest,
            keys,
            fetch: Fetch::Waiting,
        }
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

    /// Key presses read from the F75 since the last call, as
    /// `(usage, down)`.
    pub fn take_keys(&self) -> Vec<(u8, bool)> {
        self.keys.try_iter().map(|e| (e.usage, e.down)).collect()
    }

    /// Starts the keymap read when the keyboard first goes live, then
    /// returns each layer's result as it arrives. Reads only: the
    /// keymap get (`0x41`) is confirmed on the F75.
    pub fn take_keymaps(&mut self, link: Link) -> Vec<(Layer, Result<Keymap, String>)> {
        if matches!(self.fetch, Fetch::Waiting) && link == Link::Live {
            self.fetch = Fetch::Reading(
                [Layer::Normal, Layer::Fn]
                    .into_iter()
                    .map(|l| (l, self.engine.read_keymap(l)))
                    .collect(),
            );
        }
        let Fetch::Reading(pending) = &mut self.fetch else {
            return Vec::new();
        };
        let mut done = Vec::new();
        pending.retain(|(layer, rx)| match rx.try_recv() {
            Ok(r) => {
                done.push((*layer, r.map_err(|e| e.to_string())));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                done.push((*layer, Err("the engine stopped".to_owned())));
                false
            }
        });
        if pending.is_empty() {
            self.fetch = Fetch::Done;
        }
        done
    }

    pub fn facts(&self) -> Facts {
        facts(self.engine.device_info())
    }

    pub fn link(&self) -> Link {
        match self.engine.status() {
            State::Running => Link::Live,
            State::Unresponsive { .. } => Link::Asleep,
            _ => Link::Searching,
        }
    }
}
