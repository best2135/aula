//! Pure planning of streamed lighting frames: [`Frame`] in, minimal
//! packets out. No I/O and no clock reads; the caller supplies the time.
//!
//! Rate: measured on the real dongle — see "Throughput" in
//! `docs/protocol/wireless.md`. A full-frame effect here costs about
//! 29 packets per frame; the dongle accepted about 1,700 packets per
//! second with no write errors, so 30 fps (about 870 packets per
//! second) is sustainable with a zero inter-packet gap.

use crate::lighting::Rgb;
use crate::lighting::per_key;
use crate::lighting::solid;
use crate::packet::Packet;
use std::time::Duration;

/// The color a key with no entry in a frame is taken to show: off.
const OFF: Rgb = Rgb::new(0, 0, 0);

/// A frame: the color of each key, by LED index.
///
/// The key byte in realtime `0x88` per-key packets is the F75 LED
/// index (0..125, column-major scanning order), not a HID usage ID:
/// Space is LED 35, U is LED 44, Fn is LED 53 (see `Key::led`).
/// Fixed `[Option<Rgb>; 256]` because LED indexes are `u8`, so the
/// array is exhaustive, `Copy`, allocation-free, and scanning it is
/// 256 compares. A key with no entry is off when compared against a
/// shown frame, and is not sent at all if it is in neither the shown
/// nor the next frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    leds: [Option<Rgb>; 256],
}

impl Default for Frame {
    fn default() -> Self {
        Frame::new()
    }
}

impl Frame {
    pub const fn new() -> Self {
        Frame { leds: [None; 256] }
    }

    pub fn from_entries(entries: impl IntoIterator<Item = (u8, Rgb)>) -> Self {
        let mut frame = Frame::new();
        for (led, color) in entries {
            frame.set(led, color);
        }
        frame
    }

    pub fn set(&mut self, led: u8, color: Rgb) {
        self.leds[led as usize] = Some(color);
    }

    pub fn get(&self, led: u8) -> Option<Rgb> {
        self.leds[led as usize]
    }

    pub fn remove(&mut self, led: u8) {
        self.leds[led as usize] = None;
    }

    /// Number of keys with an entry.
    pub fn len(&self) -> usize {
        self.leds.iter().filter(|c| c.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.leds.iter().all(|c| c.is_none())
    }

    /// Entries in ascending LED index order.
    pub fn iter(&self) -> impl Iterator<Item = (u8, Rgb)> + '_ {
        self.leds
            .iter()
            .enumerate()
            .filter_map(|(led, c)| c.map(|color| (led as u8, color)))
    }

    fn color_or_off(&self, led: u8) -> Rgb {
        self.get(led).unwrap_or(OFF)
    }
}

impl std::ops::Index<u8> for Frame {
    type Output = Option<Rgb>;

    fn index(&self, led: u8) -> &Option<Rgb> {
        &self.leds[led as usize]
    }
}

impl std::ops::IndexMut<u8> for Frame {
    fn index_mut(&mut self, led: u8) -> &mut Option<Rgb> {
        &mut self.leds[led as usize]
    }
}

/// What a [`Plan`] sends, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlanKind {
    /// Only keys that changed since the shown frame.
    Delta,
    /// The whole frame again, because the keyframe interval elapsed, a
    /// keyframe was requested, or nothing was known to be shown.
    Keyframe,
    /// One solid packet for the dominant color, plus per-key packets for
    /// every key that is not that color. Chosen only when it is fewer
    /// packets than the per-key plan.
    Solid,
    /// Nothing changed (within the threshold); send nothing.
    Nothing,
}

/// Packets to send for one frame, and which strategy produced them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub packets: Vec<Packet>,
    pub kind: PlanKind,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.packets.is_empty()
    }

    pub fn len(&self) -> usize {
        self.packets.len()
    }
}

/// What the keyboard is known to show. The variants carry only the data
/// valid in them; [`Planner::plan`] is the step function over this state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Nothing is known; the next plan must establish the whole frame.
    Unsynced,
    /// `shown` is what the keyboard shows, as actually sent (representative
    /// colors, so sub-threshold drift cannot accumulate unseen).
    /// `keyframed_at` is the caller-supplied time of the last full sync.
    Synced {
        shown: Frame,
        keyframed_at: Duration,
    },
    /// A full sync was requested with [`Planner::request_keyframe`] and
    /// the next plan must do it.
    KeyframeDue { shown: Frame },
}

/// Plans minimal packets for successive frames without doing any I/O.
///
/// A plan is computed from the shown frame, the next frame, and the
/// caller-supplied `now`; the planner never reads a clock.
///
/// Colors are compared per channel: a color within `threshold` on every
/// channel of the color actually shown counts as unchanged, and changed
/// keys within that distance of a group's representative color share the
/// group. The default threshold is 2, so a per-channel delta of at most
/// 2 is near-identical. Keys are grouped by that quantized color because
/// a group costs 4 bytes of header plus one byte per key, so grouping by
/// sent color minimizes the stream bytes for the colors sent.
///
/// Whether the per-key plan or a solid-plus-deltas plan is sent is decided
/// by packet count; ties go to the per-key plan, which leaves keys it does
/// not mention untouched. A solid plan is a full sync (it sets every key
/// in the frame), so it also restarts the keyframe interval.
///
/// A full resend (keyframe) happens when the interval since the last full
/// sync has elapsed, when [`request_keyframe`](Planner::request_keyframe)
/// was called, or when nothing is known to be shown yet. Packets on this
/// wireless link can be lost with no acknowledgement, so a delta lost in
/// transit would otherwise leave a key wrong indefinitely.
pub struct Planner {
    state: State,
    threshold: u8,
    keyframe_interval: Duration,
}

impl Planner {
    pub const DEFAULT_THRESHOLD: u8 = 2;
    /// 900 ms: the OEM software resends the last frame about every
    /// 990 ms to keep the keyboard in direct mode (see
    /// `docs/protocol/wireless.md`), so a longer interval may let the
    /// board fall back to its firmware effect.
    pub const DEFAULT_KEYFRAME_INTERVAL: Duration = Duration::from_millis(900);

    pub fn new() -> Self {
        Planner {
            state: State::Unsynced,
            threshold: Self::DEFAULT_THRESHOLD,
            keyframe_interval: Self::DEFAULT_KEYFRAME_INTERVAL,
        }
    }

    pub fn with_options(threshold: u8, keyframe_interval: Duration) -> Self {
        Planner {
            state: State::Unsynced,
            threshold,
            keyframe_interval,
        }
    }

    /// Builder-style threshold override; the default interval is kept.
    pub fn with_threshold(mut self, threshold: u8) -> Self {
        self.threshold = threshold;
        self
    }

    /// Builder-style keyframe interval override; the default threshold is kept.
    pub fn with_keyframe_interval(mut self, keyframe_interval: Duration) -> Self {
        self.keyframe_interval = keyframe_interval;
        self
    }

    pub fn threshold(&self) -> u8 {
        self.threshold
    }

    pub fn keyframe_interval(&self) -> Duration {
        self.keyframe_interval
    }

    /// The frame the keyboard is known to show, as sent, if known.
    pub fn shown(&self) -> Option<&Frame> {
        match &self.state {
            State::Unsynced => None,
            State::Synced { shown, .. } | State::KeyframeDue { shown } => Some(shown),
        }
    }

    /// Ask for the next plan to be a full resend, whatever the timer says.
    pub fn request_keyframe(&mut self) {
        if let State::Synced { shown, .. } = self.state {
            self.state = State::KeyframeDue { shown };
        }
    }

    /// Forget what the keyboard shows; the next plan establishes it afresh.
    pub fn forget(&mut self) {
        self.state = State::Unsynced;
    }

    /// Plan the packets for `next`, given the caller-supplied time `now`
    /// (any consistent epoch; only differences between calls are used).
    pub fn plan(&mut self, next: &Frame, now: Duration) -> Plan {
        let (shown, full) = match self.state {
            State::Unsynced => (Frame::new(), true),
            State::KeyframeDue { shown } => (shown, true),
            State::Synced {
                shown,
                keyframed_at,
            } => (shown, self.keyframe_due(keyframed_at, now)),
        };
        let target = target_items(&shown, next);
        if target.is_empty() {
            return self.plan_empty(shown, full, now);
        }
        if full {
            self.plan_full(&shown, &target, now)
        } else {
            self.plan_delta(&shown, &target, now)
        }
    }

    fn keyframe_due(&self, keyframed_at: Duration, now: Duration) -> bool {
        // `now` before the last sync (caller clock reset) is treated as due
        // rather than as a negative wait: resending is the safe side.
        self.keyframe_interval.is_zero()
            || now < keyframed_at
            || now - keyframed_at >= self.keyframe_interval
    }

    fn plan_empty(&mut self, shown: Frame, full: bool, now: Duration) -> Plan {
        if full {
            // Nothing to list, but the keyboard state is unknown or stale:
            // one solid black packet establishes "everything off".
            self.state = State::Synced {
                shown: Frame::new(),
                keyframed_at: now,
            };
            Plan {
                packets: vec![solid(OFF)],
                kind: PlanKind::Solid,
            }
        } else {
            debug_assert!(shown.is_empty());
            Plan {
                packets: Vec::new(),
                kind: PlanKind::Nothing,
            }
        }
    }

    fn plan_full(&mut self, shown: &Frame, target: &[(u8, Rgb)], now: Duration) -> Plan {
        let per_key_plan = per_key_candidate(target, target, shown, self.threshold);
        let solid_plan = solid_candidate(target, self.threshold);
        let (plan, shown_after) = if solid_plan.packets.len() < per_key_plan.packets.len() {
            (
                Plan {
                    packets: solid_plan.packets,
                    kind: PlanKind::Solid,
                },
                solid_plan.shown_after,
            )
        } else {
            (
                Plan {
                    packets: per_key_plan.packets,
                    kind: PlanKind::Keyframe,
                },
                per_key_plan.shown_after,
            )
        };
        self.state = State::Synced {
            shown: shown_after,
            keyframed_at: now,
        };
        plan
    }

    fn plan_delta(&mut self, shown: &Frame, target: &[(u8, Rgb)], now: Duration) -> Plan {
        let changed: Vec<(u8, Rgb)> = target
            .iter()
            .copied()
            .filter(|&(led, color)| !near(color, shown.color_or_off(led), self.threshold))
            .collect();
        if changed.is_empty() {
            // Keep `shown` exactly as sent: adopting the near colors of
            // `next` would let slow drift accumulate forever under the
            // threshold without ever being sent.
            return Plan {
                packets: Vec::new(),
                kind: PlanKind::Nothing,
            };
        }
        let per_key_plan = per_key_candidate(&changed, target, shown, self.threshold);
        let solid_plan = solid_candidate(target, self.threshold);
        if solid_plan.packets.len() < per_key_plan.packets.len() {
            // A solid packet rewrites every key, so this is a full sync.
            self.state = State::Synced {
                shown: solid_plan.shown_after,
                keyframed_at: now,
            };
            Plan {
                packets: solid_plan.packets,
                kind: PlanKind::Solid,
            }
        } else {
            let shown_after = per_key_plan.shown_after;
            if let State::Synced { keyframed_at, .. } = self.state {
                self.state = State::Synced {
                    shown: shown_after,
                    keyframed_at,
                };
            }
            Plan {
                packets: per_key_plan.packets,
                kind: PlanKind::Delta,
            }
        }
    }
}

impl Default for Planner {
    fn default() -> Self {
        Planner::new()
    }
}

/// One sent color and the LEDs that take it, in ascending LED index order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Group {
    color: Rgb,
    leds: Vec<u8>,
}

/// A candidate plan: its packets and the frame the keyboard shows after.
struct Candidate {
    packets: Vec<Packet>,
    shown_after: Frame,
}

/// Every key mentioned by either frame, with the color `next` wants on it
/// (off if `next` does not mention it). Ascending LED index order.
fn target_items(shown: &Frame, next: &Frame) -> Vec<(u8, Rgb)> {
    (0..=255u8)
        .filter(|&led| shown.get(led).is_some() || next.get(led).is_some())
        .map(|led| (led, next.color_or_off(led)))
        .collect()
}

/// Per-channel near-equality: at most `threshold` apart on every channel.
fn near(a: Rgb, b: Rgb, threshold: u8) -> bool {
    a.r.abs_diff(b.r) <= threshold
        && a.g.abs_diff(b.g) <= threshold
        && a.b.abs_diff(b.b) <= threshold
}

/// Group keys by quantized color: a key joins the first group whose
/// representative (sent) color it is near, else it starts a new group.
/// Exact colors always share the group of their first occurrence.
fn group_items(items: &[(u8, Rgb)], threshold: u8) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for &(led, color) in items {
        match groups.iter_mut().find(|g| near(color, g.color, threshold)) {
            Some(g) => g.leds.push(led),
            None => groups.push(Group {
                color,
                leds: vec![led],
            }),
        }
    }
    groups
}

fn packets_for(groups: &[Group]) -> Vec<Packet> {
    per_key(groups.iter().map(|g| (g.color, g.leds.as_slice())))
}

/// The representative color sent for `led`, if a group contains it.
fn sent_color(groups: &[Group], led: u8) -> Option<Rgb> {
    groups
        .iter()
        .find(|g| g.leds.contains(&led))
        .map(|g| g.color)
}

/// Per-key candidate sending `to_send`. Keys in `target` that are not sent
/// keep the color they already show according to `shown`.
fn per_key_candidate(
    to_send: &[(u8, Rgb)],
    target: &[(u8, Rgb)],
    shown: &Frame,
    threshold: u8,
) -> Candidate {
    let groups = group_items(to_send, threshold);
    let mut shown_after = Frame::new();
    for &(led, _) in target {
        let color = sent_color(&groups, led).unwrap_or_else(|| shown.color_or_off(led));
        shown_after.set(led, color);
    }
    Candidate {
        packets: packets_for(&groups),
        shown_after,
    }
}

/// Solid candidate: the largest near-color group in `target` becomes the
/// solid color; every other key is sent per-key. This sets every key in
/// `target`, so `shown_after` is fully determined by the candidate.
fn solid_candidate(target: &[(u8, Rgb)], threshold: u8) -> Candidate {
    let groups = group_items(target, threshold);
    // First largest group wins ties, keeping the choice deterministic.
    let background = groups
        .iter()
        .fold(None::<&Group>, |best, g| match best {
            Some(b) if b.leds.len() >= g.leds.len() => Some(b),
            _ => Some(g),
        })
        .map(|g| g.color)
        .unwrap_or(OFF);
    let rest: Vec<(u8, Rgb)> = target
        .iter()
        .copied()
        .filter(|&(_, color)| !near(color, background, threshold))
        .collect();
    let rest_groups = group_items(&rest, threshold);
    let mut packets = vec![solid(background)];
    packets.extend(packets_for(&rest_groups));
    let mut shown_after = Frame::new();
    for &(led, color) in target {
        let shown_color = if near(color, background, threshold) {
            background
        } else {
            sent_color(&rest_groups, led).unwrap_or(color)
        };
        shown_after.set(led, shown_color);
    }
    Candidate {
        packets,
        shown_after,
    }
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;
