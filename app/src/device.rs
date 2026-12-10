//! The Device tab's state: what the engine knows about the keyboard,
//! and a key test fed by presses read from the F75 itself.

use std::collections::VecDeque;

use aula_proto::F75_ANSI;

#[cfg(test)]
#[path = "device_tests.rs"]
mod tests;

/// How many recent presses the key test lists.
const RECENT: usize = 8;

/// Facts about the keyboard, each unknown until the engine learns it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub model: Option<String>,
    pub firmware: Option<String>,
    pub transport: Option<&'static str>,
    pub battery: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyTest {
    /// Presses per key, in layout order.
    pub counts: Vec<u32>,
    /// Keys held right now, in layout order.
    pub down: Vec<bool>,
    /// Layout indices of the latest presses, newest first.
    pub recent: VecDeque<usize>,
    pub total: u32,
}

impl Default for KeyTest {
    fn default() -> Self {
        let n = F75_ANSI.keys.len();
        KeyTest {
            counts: vec![0; n],
            down: vec![false; n],
            recent: VecDeque::with_capacity(RECENT),
            total: 0,
        }
    }
}

impl KeyTest {
    /// One press or release of the key with HID `usage`. Usages the
    /// layout does not have are ignored.
    pub fn key(&mut self, usage: u8, down: bool) {
        let Some(i) = F75_ANSI
            .keys
            .iter()
            .position(|k| k.usage == usage && usage != 0)
        else {
            return;
        };
        if down && !self.down[i] {
            self.counts[i] += 1;
            self.total += 1;
            self.recent.push_front(i);
            self.recent.truncate(RECENT);
        }
        self.down[i] = down;
    }

    pub fn most(&self) -> u32 {
        self.counts.iter().copied().max().unwrap_or(0)
    }

    /// Keys that have been pressed at least once.
    pub fn tested(&self) -> usize {
        self.counts.iter().filter(|&&c| c > 0).count()
    }
}
