//! Macros as the editor sees them: named lists of taps and waits.
//!
//! A step list can never hold an unmatched press or two waits in a
//! row, so every macro here converts to a valid `aula_proto::Macro`.
//! Which key runs a macro lives in the keymap (`crate::keys`), as the
//! keyboard stores it.

use aula_proto::{
    Action, KeyAction, MACRO_MAX_DELAY_MS, MACRO_MAX_NAME_CHARS, Macro, MacroError, Repeat,
};
use rune::TextEdit;

#[cfg(test)]
#[path = "macros_tests.rs"]
mod tests;

/// Waits recorded shorter than this are dropped: they are just typing.
const MIN_WAIT_MS: u32 = 10;
/// How far one press of a wait's minus or plus moves it.
pub const WAIT_STEP_MS: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Press and release a key, holding its modifiers around it.
    Tap(KeyAction),
    Wait(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub name: String,
    pub repeat: Repeat,
    pub steps: Vec<Step>,
}

/// What the Macros tab is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Idle,
    /// Key presses are added as taps; `last_ms` is when the previous
    /// one came, for the wait before the next.
    Recording {
        last_ms: Option<u64>,
    },
    /// The next key clicked on the board runs the selected macro.
    Choosing,
}

#[derive(Clone, Debug)]
pub enum MacrosEvent {
    Select(usize),
    New,
    Delete,
    /// The name field changed; copy it into the macro.
    Renamed,
    Record(bool),
    /// A key pressed while recording, at `at_ms` on a monotonic clock.
    Pressed {
        tap: KeyAction,
        at_ms: u64,
    },
    RemoveStep(usize),
    /// Lengthen (`true`) or shorten a wait step.
    Nudge(usize, bool),
    SetRepeat(Repeat),
    ChooseKey(bool),
}

pub struct Macros {
    pub list: Vec<Recipe>,
    pub selected: Option<usize>,
    pub mode: Mode,
    pub name: TextEdit,
}

impl Default for Macros {
    fn default() -> Self {
        Macros {
            list: Vec::new(),
            selected: None,
            mode: Mode::Idle,
            name: TextEdit::new(""),
        }
    }
}

/// What the keymap must change after a macros event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeymapFix {
    None,
    /// Macro `i` is gone: unbind its keys and shift later macros down.
    Removed(usize),
    /// Macro `i` loops differently: rewrite its keys' entries.
    Repeat(usize, Repeat),
}

/// Adds a step, keeping waits from doubling up or leading.
fn push(steps: &mut Vec<Step>, step: Step) {
    match (steps.last_mut(), step) {
        (None, Step::Wait(_)) => {}
        (Some(Step::Wait(a)), Step::Wait(b)) => *a = (*a + b).min(MACRO_MAX_DELAY_MS),
        _ => steps.push(step),
    }
}

/// Drops waits left at either end and merges waits that now touch.
fn normalize(steps: Vec<Step>) -> Vec<Step> {
    let mut out = Vec::with_capacity(steps.len());
    for s in steps {
        push(&mut out, s);
    }
    if matches!(out.last(), Some(Step::Wait(_))) {
        out.pop();
    }
    out
}

impl Recipe {
    pub fn new(n: usize) -> Self {
        Recipe {
            name: format!("Macro {n}"),
            repeat: Repeat::Times(1),
            steps: Vec::new(),
        }
    }

    pub fn taps(&self) -> usize {
        self.steps
            .iter()
            .filter(|s| matches!(s, Step::Tap(_)))
            .count()
    }

    /// The device form of this macro.
    pub fn to_macro(&self) -> Result<Macro, MacroError> {
        let mut actions = Vec::new();
        for step in &self.steps {
            match *step {
                Step::Wait(ms) => actions.push(Action::Delay(ms)),
                Step::Tap(KeyAction::Keyboard {
                    modifiers, second, ..
                }) => {
                    let mods: Vec<u8> = (0..8)
                        .filter(|b| modifiers & (1 << b) != 0)
                        .map(|b| 0xe0 + b)
                        .collect();
                    for &usage in &mods {
                        actions.push(Action::ModifierDown { usage });
                    }
                    if second != 0 {
                        actions.push(Action::KeyDown { usage: second });
                        actions.push(Action::KeyUp { usage: second });
                    }
                    for &usage in mods.iter().rev() {
                        actions.push(Action::ModifierUp { usage });
                    }
                }
                Step::Tap(_) => {}
            }
        }
        Macro::new(self.name.clone(), self.repeat, actions)
    }
}

impl Macros {
    pub fn current(&self) -> Option<&Recipe> {
        self.selected.and_then(|i| self.list.get(i))
    }

    fn current_mut(&mut self) -> Option<&mut Recipe> {
        self.selected.and_then(|i| self.list.get_mut(i))
    }

    fn select(&mut self, i: Option<usize>) {
        self.selected = i.filter(|&i| i < self.list.len());
        self.mode = Mode::Idle;
        let name = self.current().map_or(String::new(), |m| m.name.clone());
        self.name = TextEdit::new(&name);
    }

    pub fn step(&mut self, event: MacrosEvent) -> KeymapFix {
        match event {
            MacrosEvent::Select(i) => self.select(Some(i)),
            MacrosEvent::New => {
                self.list.push(Recipe::new(self.list.len() + 1));
                self.select(Some(self.list.len() - 1));
            }
            MacrosEvent::Delete => {
                if let Some(i) = self.selected.filter(|&i| i < self.list.len()) {
                    self.list.remove(i);
                    let next = if self.list.is_empty() {
                        None
                    } else {
                        Some(i.min(self.list.len() - 1))
                    };
                    self.select(next);
                    return KeymapFix::Removed(i);
                }
            }
            MacrosEvent::Renamed => {
                let name: String = self.name.text.chars().take(MACRO_MAX_NAME_CHARS).collect();
                if let Some(m) = self.current_mut() {
                    m.name = name;
                }
            }
            MacrosEvent::Record(on) => {
                self.mode = if on && self.current().is_some() {
                    Mode::Recording { last_ms: None }
                } else {
                    Mode::Idle
                };
            }
            MacrosEvent::Pressed { tap, at_ms } => {
                let Mode::Recording { last_ms } = self.mode else {
                    return KeymapFix::None;
                };
                if let Some(m) = self.current_mut() {
                    if let Some(last) = last_ms {
                        let gap = at_ms
                            .saturating_sub(last)
                            .min(u64::from(MACRO_MAX_DELAY_MS));
                        let gap = gap as u32;
                        if gap >= MIN_WAIT_MS {
                            push(&mut m.steps, Step::Wait(gap));
                        }
                    }
                    push(&mut m.steps, Step::Tap(tap));
                }
                self.mode = Mode::Recording {
                    last_ms: Some(at_ms),
                };
            }
            MacrosEvent::RemoveStep(s) => {
                if let Some(m) = self.current_mut().filter(|m| s < m.steps.len()) {
                    let mut steps = std::mem::take(&mut m.steps);
                    steps.remove(s);
                    m.steps = normalize(steps);
                }
            }
            MacrosEvent::Nudge(s, longer) => {
                if let Some(Step::Wait(ms)) = self.current_mut().and_then(|m| m.steps.get_mut(s)) {
                    *ms = if longer {
                        (*ms + WAIT_STEP_MS).min(MACRO_MAX_DELAY_MS)
                    } else {
                        ms.saturating_sub(WAIT_STEP_MS).max(1)
                    };
                }
            }
            MacrosEvent::SetRepeat(repeat) => {
                if let Some(i) = self.selected
                    && let Some(m) = self.list.get_mut(i)
                {
                    m.repeat = repeat;
                    return KeymapFix::Repeat(i, repeat);
                }
            }
            MacrosEvent::ChooseKey(on) => {
                self.mode = if on && self.current().is_some() {
                    Mode::Choosing
                } else {
                    Mode::Idle
                };
            }
        }
        KeymapFix::None
    }
}
