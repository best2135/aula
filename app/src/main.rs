//! Aula Studio: the Rune desktop app for the AULA F75.
//!
//! First screen only: a shell with a placeholder keyboard. No keyboard is
//! contacted yet, so nothing here writes to a device.

#![forbid(unsafe_code)]

mod state;
mod view;

use rune::{AppSpec, Tx};

use state::{Event, Studio};

fn poll(s: &mut Studio, t: f64, tx: &mut Tx) -> bool {
    // The rainbow wave is clock-driven: report a change whenever the
    // virtual/real clock has moved, so the stage keeps animating.
    let changed = s.step(Event::Tick(t));
    if changed {
        tx.instant();
    }
    true
}

fn main() {
    rune::run(AppSpec {
        poll: Some(poll),
        scenes: &[
            ("default", |_| {}),
            ("solid", |s| {
                s.step(Event::SetEffect(state::Effect::SolidColor));
            }),
        ],
        ..AppSpec::new("Aula", (1240.0, 640.0), Studio::default, view::view)
    });
}

#[cfg(test)]
mod tests {
    use rune::{Env, Runtime};

    use super::*;
    use crate::state::Section;

    #[test]
    fn first_frame_shows_the_shell() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut rt = Runtime::new(Studio::default(), view::view, (1240.0, 640.0), env);
        rt.frame(0.0);
        for key in [
            "sidebar",
            "nav-lighting",
            "nav-keys",
            "keyboard",
            "device-status",
            "effect-rainbow-wave",
            "effect-solid-color",
        ] {
            assert!(rt.find(key).is_some(), "missing {key}");
        }
        assert_eq!(rt.state.section, Section::Lighting);
    }

    #[test]
    fn the_clock_moves_the_wave_and_the_effect_button_switches_it() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut rt = Runtime::new(Studio::default(), view::view, (1240.0, 640.0), env);
        rt.frame(0.0);
        assert!(rt.presented("key-0-0").is_some());

        // `poll` is what the running app calls with the clock; drive the
        // same transition here.
        rt.update(|s, _| {
            s.step(Event::Tick(1.25));
        });
        rt.frame(0.0);
        assert_eq!(rt.state.phase, 1.25);

        let (x, y) = rt.find("effect-solid-color").expect("solid effect button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.effect, state::Effect::SolidColor);
    }
}
