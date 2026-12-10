//! Typed macros: the in-app model, the device buffer image, and the
//! dongle upload framing. Evidence: `docs/protocol/oem/macros.md`,
//! `decompiled` throughout unless a line says otherwise. Nothing in
//! this module performs I/O; the packet builders are pure.
//!
//! Two placements matter and are easy to conflate:
//!
//! - The device record (`[name_len][name][events]`, §2) carries no
//!   loop setting. Loop mode and count live in the key binding
//!   (§1.3, §3, §4): a type-`0x03` matrix entry. [`Macro::repeat`] is
//!   therefore app-side data; [`encode_macro_buffer`] does not write
//!   it, [`parse_macro_buffer`] fills in [`Repeat::default`], and
//!   [`Macro::matrix_entry`] writes it into a binding.
//! - A delay is not a wire event. Each 4-byte event packs the delay
//!   that precedes it (§1.2, §2.2), so [`Action::Delay`] is a
//!   standalone app-side action that the encoder folds into the next
//!   event. The wired/wireless split between app item and event is
//!   §1.2/§2.2; the merge is this crate's modelling choice.

use crate::packet::Command;
use crate::packet::PAYLOAD_LEN;
use crate::packet::Packet;
use crate::transfer::packet_count;

/// Dongle write command for the macro buffer (§5.1, `decompiled`):
/// [`Command::SetMacro`].
pub const MACRO_WRITE_CMD: u8 = 0x03;
/// Dongle read command for the macro buffer (§6, `decompiled`):
/// [`Command::GetMacro`].
pub const MACRO_READ_CMD: u8 = 0x43;
/// Dongle upload block size in bytes (§5.1, `decompiled`): the buffer
/// is cut into 512-byte blocks, sub-mode = block index.
pub const MACRO_BLOCK_SIZE: usize = 512;
/// Device macro buffer budget in bytes (§2.1: `MacroBufferSize`
/// default `0x1000`, absent from every F75 row, `decompiled`/`data`).
pub const MACRO_BUFFER_SIZE: usize = 0x1000;
/// Macros the directory can hold (§2: 200 `u16` = 100 entries,
/// `decompiled`).
pub const MAX_MACROS: usize = 100;
/// Longest macro name, in UTF-16 code units (§1.1: `wchar[30]`,
/// `decompiled`). The wire counts bytes, so this is also the
/// 60-byte cap on §2's `name_len`.
pub const MACRO_MAX_NAME_CHARS: usize = 30;
/// Longest single delay in milliseconds (§2.2: 20-bit field, clamped
/// to `0xFFFFF` by the OEM builder, `decompiled`; the millisecond
/// unit itself is `inferred`, §1.2). This crate rejects larger
/// delays at construction instead of clamping.
pub const MACRO_MAX_DELAY_MS: u32 = 0xFFFFF;

/// How a macro repeats when its key is pressed. App-side data: the
/// loop setting lives in the key entry (§1.3), converted to the
/// hardware mode/count bytes of §3. This crate does not enforce
/// `MaxLoopCnt` (§2.1): the F75 rows leave it unset (default 0) and
/// what 0 means in the editor was not traced (§10), so only the
/// hardware count byte's range is enforced.
///
/// The 2↔released / 4↔any-key assignment follows the app enum order
/// (§3) and is `inferred`, not `decompiled`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    /// Cycle `n` times: hardware mode 1, count `n` (§3).
    /// `n` must be at least 1; build with [`Repeat::times`] or let
    /// [`Macro::new`] check it.
    Times(u8),
    /// Cycle until the key is released: hardware mode 2, count 1 (§3).
    UntilReleased,
    /// Cycle until any key is pressed: hardware mode 4, count 1 (§3).
    UntilAnyKeyPressed,
    /// No loop setting decoded: hardware mode 0, count written 1 (§3
    /// fallthrough for an unset/invalid app loop type).
    Unset,
    /// A hardware mode byte this crate does not name (not 0, 1, 2 or
    /// 4), kept raw. Encodes with count 1, as §3 writes 1 for every
    /// mode but 1.
    Other(u8),
}

impl Default for Repeat {
    /// Cycle once. This is what [`parse_macro_buffer`] fills in,
    /// because the device record carries no loop setting (§1.3).
    fn default() -> Self {
        Repeat::Times(1)
    }
}

impl Repeat {
    /// `Times(count)` for a count wider than the hardware byte.
    pub fn times(count: u16) -> Result<Self, MacroError> {
        if count == 0 {
            return Err(MacroError::ZeroLoopCount);
        }
        u8::try_from(count)
            .map(Repeat::Times)
            .map_err(|_| MacroError::LoopCountTooLarge(count))
    }

    /// `(hardware mode byte, hardware count byte)` for a matrix
    /// entry (§3 table, `decompiled` encoding).
    pub fn hardware_mode_count(self) -> (u8, u8) {
        match self {
            Repeat::Times(n) => (1, n),
            Repeat::UntilReleased => (2, 1),
            Repeat::UntilAnyKeyPressed => (4, 1),
            Repeat::Unset => (0, 1),
            Repeat::Other(mode) => (mode, 1),
        }
    }

    /// Decodes a hardware `(mode, count)` pair from a matrix entry
    /// (§3). Mode 1 takes the count; every other mode ignores it
    /// (§3 writes 1). A mode-1 count of 0 is rejected.
    pub fn from_hardware(mode: u8, count: u8) -> Result<Self, MacroError> {
        match mode {
            0 => Ok(Repeat::Unset),
            1 => {
                if count == 0 {
                    Err(MacroError::ZeroLoopCount)
                } else {
                    Ok(Repeat::Times(count))
                }
            }
            2 => Ok(Repeat::UntilReleased),
            4 => Ok(Repeat::UntilAnyKeyPressed),
            mode => Ok(Repeat::Other(mode)),
        }
    }
}

/// A mouse button in a macro event (§2.4: codes `1, 2, 4, 8, 16`,
/// `decompiled`). One conditional swap exists in the OEM builder
/// when a device-type word equals 1 (§2.4); that word's value for
/// the F75 rows was not read (§10), so this crate uses the unswapped
/// mapping, as §2.4 infers for the F75.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Forward,
    Back,
}

impl MouseButton {
    /// Wire code byte for kind-2 events (§2.4 table).
    pub fn code(self) -> u8 {
        match self {
            MouseButton::Left => 1,
            MouseButton::Right => 2,
            MouseButton::Middle => 4,
            MouseButton::Forward => 8,
            MouseButton::Back => 16,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(MouseButton::Left),
            2 => Some(MouseButton::Right),
            4 => Some(MouseButton::Middle),
            8 => Some(MouseButton::Forward),
            16 => Some(MouseButton::Back),
            _ => None,
        }
    }
}

/// One macro action. The first six pairs map to wire kinds 0–2
/// (§2.3, `decompiled`); the release bit is never set for kinds 3–5
/// (§2.2). [`Action::Delay`] carries no wire event of its own: the
/// encoder folds it into the next event's 20-bit delay field (§2.2),
/// and the parser emits one for every non-zero wire delay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Kind 0 press: a HID keyboard usage that is not a modifier.
    KeyDown {
        /// HID usage ID. Must not be 0 or `0xe0..=0xe7`.
        usage: u8,
    },
    /// Kind 0 release (release bit set, §2.2).
    KeyUp {
        /// HID usage ID. Must not be 0 or `0xe0..=0xe7`.
        usage: u8,
    },
    /// Kind 1 press: a HID modifier usage `0xe0..=0xe7` (§2.3).
    ModifierDown {
        /// HID modifier usage ID.
        usage: u8,
    },
    /// Kind 1 release.
    ModifierUp {
        /// HID modifier usage ID.
        usage: u8,
    },
    /// Kind 2 press (§2.3).
    MouseButtonDown { button: MouseButton },
    /// Kind 2 release.
    MouseButtonUp { button: MouseButton },
    /// Kind 3: relative X motion. The code byte is the signed
    /// parameter byte (§2.3).
    MouseMoveX { delta: i8 },
    /// Kind 4: relative Y motion (§2.3).
    MouseMoveY { delta: i8 },
    /// Kind 5: wheel. The code byte is the signed wire byte:
    /// positive scrolls up, negative down (§2.3: `0xf5` writes the
    /// parameter as-is, `0xf6` writes its negation). Zero is
    /// rejected: the OEM builder skips a zero wheel parameter
    /// instead of emitting an event (§2.4).
    MouseWheel { delta: i8 },
    /// Milliseconds to wait before the next action (§1.2 delay
    /// field; unit `inferred` there). Must be `1..=0xFFFFF`, must
    /// not follow another delay, trail the action list, or precede
    /// an [`Action::Unknown`], whose bytes are kept verbatim.
    Delay(u32),
    /// A 4-byte wire event this crate does not decode: a kind above
    /// 5, a release bit on kinds 3–5, or a code outside the tables
    /// above (§2.2–§2.4). Written back byte-for-byte so a buffer
    /// round-trips through [`parse_macro_buffer`] unchanged.
    Unknown([u8; 4]),
}

/// Why a macro or a macro set was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroError {
    /// Name longer than [`MACRO_MAX_NAME_CHARS`] UTF-16 code units
    /// (§1.1). Carries the unit count.
    NameTooLong(usize),
    /// `Times(0)`: a cycle count of zero has no hardware meaning
    /// (mode 1 writes the count byte as-is, §3).
    ZeroLoopCount,
    /// Loop count wider than the hardware count byte (§3).
    LoopCountTooLarge(u16),
    /// Delay over the 20-bit wire field (§2.2). Carries milliseconds.
    DelayTooLarge(u32),
    /// A zero delay: the parser never emits one, so accepting it
    /// would break the encode/parse round-trip.
    ZeroDelay,
    /// Two delays in a row; combine them into one.
    ConsecutiveDelays,
    /// A delay with no following action: the wire has nowhere to
    /// put it (§2.2 delay is a prefix of an event).
    TrailingDelay,
    /// A delay before [`Action::Unknown`], whose delay bytes are
    /// part of the raw event and cannot be merged into.
    DelayBeforeUnknown,
    /// HID usage 0 on a key action. In the app item list a code of
    /// 0 terminates the list (§1.2), so it names no key.
    ZeroKeyUsage,
    /// A modifier usage (`0xe0..=0xe7`) in a plain key action;
    /// use the modifier actions (kind 1, §2.3).
    ModifierUsageAsKey(u8),
    /// A usage outside `0xe0..=0xe7` in a modifier action (§2.3).
    InvalidModifierUsage(u8),
    /// A zero wheel delta; the OEM builder skips the event (§2.4).
    ZeroWheelDelta,
    /// More macros than the directory holds (§2). Carries the count.
    TooManyMacros(usize),
    /// Encoded buffer over the [`MACRO_BUFFER_SIZE`] budget (§2.1).
    /// Carries the encoded length in bytes.
    BufferTooLarge(usize),
}

/// Why a device macro buffer could not be parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroParseError {
    /// The buffer ends before the directory or a record it names
    /// does. `needed` is the first missing end offset.
    Truncated { needed: usize, found: usize },
    /// A directory entry disagrees with the contiguous layout of
    /// §2 (first record at `N*4`, records back to back), or the
    /// entry count implied by the first address is unusable.
    BadDirectory { index: usize, addr: u16, size: u16 },
    /// More macros than the directory holds (§2). Carries the count.
    TooManyMacros(usize),
    /// `name_len` over 60 bytes (§2 record row).
    NameTooLong { index: usize, bytes: usize },
    /// The name bytes are not valid UTF-16LE (odd length or an
    /// unpaired surrogate, §2 record row).
    InvalidName { index: usize },
    /// The record size cannot hold the name plus whole 4-byte
    /// events (§2 record/event rows).
    BadRecordSize {
        index: usize,
        size: u16,
        name_len: u8,
    },
}

/// One macro. `repeat` is binding data and is not stored in the
/// device record (§1.3, §3); everything else is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Macro {
    /// Display name. At most [`MACRO_MAX_NAME_CHARS`] UTF-16 code
    /// units (§1.1); stored as UTF-16LE with no terminator (§2).
    pub name: String,
    /// Loop setting, written into the key's matrix entry, not the
    /// record (§4).
    pub repeat: Repeat,
    /// Actions in playback order. Press/release pairing is not
    /// checked here: the OEM validator rejects an unmatched press
    /// (`InitByMacro`, §1.2), but an editor model must be able to
    /// hold a half-recorded macro, and a device store must parse
    /// back as-is.
    pub actions: Vec<Action>,
}

impl Macro {
    /// Builds a macro, enforcing the decoded limits of §1.1
    /// (name), §2.2 (delay field) and §3 (loop count): see
    /// [`MacroError`] and [`Macro::validate`].
    pub fn new(
        name: impl Into<String>,
        repeat: Repeat,
        actions: Vec<Action>,
    ) -> Result<Self, MacroError> {
        let m = Macro {
            name: name.into(),
            repeat,
            actions,
        };
        m.validate()?;
        Ok(m)
    }

    /// Checks the decoded limits without consuming the macro.
    /// [`encode_macro_buffer`] runs this on every macro, so a
    /// `Macro` assembled through its public fields is still
    /// checked before anything is encoded.
    pub fn validate(&self) -> Result<(), MacroError> {
        let units = self.name.encode_utf16().count();
        if units > MACRO_MAX_NAME_CHARS {
            return Err(MacroError::NameTooLong(units));
        }
        if self.repeat == Repeat::Times(0) {
            return Err(MacroError::ZeroLoopCount);
        }
        let mut pending_delay = false;
        for a in &self.actions {
            match *a {
                Action::Delay(ms) => {
                    if ms == 0 {
                        return Err(MacroError::ZeroDelay);
                    }
                    if ms > MACRO_MAX_DELAY_MS {
                        return Err(MacroError::DelayTooLarge(ms));
                    }
                    if pending_delay {
                        return Err(MacroError::ConsecutiveDelays);
                    }
                    pending_delay = true;
                }
                Action::Unknown(_) => {
                    if pending_delay {
                        return Err(MacroError::DelayBeforeUnknown);
                    }
                }
                Action::KeyDown { usage } | Action::KeyUp { usage } => {
                    check_key_usage(usage)?;
                    pending_delay = false;
                }
                Action::ModifierDown { usage } | Action::ModifierUp { usage } => {
                    if !(0xe0..=0xe7).contains(&usage) {
                        return Err(MacroError::InvalidModifierUsage(usage));
                    }
                    pending_delay = false;
                }
                Action::MouseWheel { delta } => {
                    if delta == 0 {
                        return Err(MacroError::ZeroWheelDelta);
                    }
                    pending_delay = false;
                }
                Action::MouseButtonDown { .. }
                | Action::MouseButtonUp { .. }
                | Action::MouseMoveX { .. }
                | Action::MouseMoveY { .. } => {
                    pending_delay = false;
                }
            }
        }
        if pending_delay {
            return Err(MacroError::TrailingDelay);
        }
        Ok(())
    }

    /// The type-`0x03` matrix entry binding a key to this macro at
    /// buffer index `buffer_index` (0-based, §4): `[03, mode,
    /// count, index]`.
    pub fn matrix_entry(&self, buffer_index: u8) -> [u8; 4] {
        let (mode, count) = self.repeat.hardware_mode_count();
        [0x03, mode, count, buffer_index]
    }

    /// The type-`0x03` key action binding a key to this macro at
    /// buffer index `buffer_index`.
    pub fn key_action(&self, buffer_index: u8) -> crate::keymap::KeyAction {
        crate::keymap::KeyAction::from_bytes(self.matrix_entry(buffer_index))
    }
}

fn check_key_usage(usage: u8) -> Result<(), MacroError> {
    if usage == 0 {
        Err(MacroError::ZeroKeyUsage)
    } else if (0xe0..=0xe7).contains(&usage) {
        Err(MacroError::ModifierUsageAsKey(usage))
    } else {
        Ok(())
    }
}

/// Encodes one event (§2.2 byte0/bit layout, `decompiled`):
/// `(kind<<4) | (release<<7) | ((delay>>16)&0xf)`, delay bytes
/// big-endian, then the code byte.
fn encode_event(kind: u8, release: bool, delay_ms: u32, code: u8) -> [u8; 4] {
    debug_assert!(delay_ms <= MACRO_MAX_DELAY_MS);
    [
        (kind << 4) | u8::from(release) << 7 | ((delay_ms >> 16) as u8 & 0x0f),
        (delay_ms >> 8) as u8,
        delay_ms as u8,
        code,
    ]
}

/// Folds the validated action list into 4-byte wire events (§2.2).
/// Assumes [`Macro::validate`] passed; the delay match arms are
/// defensive so a direct call can never fold silently.
fn encode_actions(actions: &[Action]) -> Result<Vec<u8>, MacroError> {
    let mut out = Vec::with_capacity(actions.len() * 4);
    let mut delay_ms: u32 = 0;
    for a in actions {
        let ev = match *a {
            Action::Delay(ms) => {
                delay_ms = ms;
                continue;
            }
            Action::Unknown(b) => b,
            Action::KeyDown { usage } => encode_event(0, false, delay_ms, usage),
            Action::KeyUp { usage } => encode_event(0, true, delay_ms, usage),
            Action::ModifierDown { usage } => encode_event(1, false, delay_ms, usage),
            Action::ModifierUp { usage } => encode_event(1, true, delay_ms, usage),
            Action::MouseButtonDown { button } => encode_event(2, false, delay_ms, button.code()),
            Action::MouseButtonUp { button } => encode_event(2, true, delay_ms, button.code()),
            Action::MouseMoveX { delta } => encode_event(3, false, delay_ms, delta as u8),
            Action::MouseMoveY { delta } => encode_event(4, false, delay_ms, delta as u8),
            Action::MouseWheel { delta } => encode_event(5, false, delay_ms, delta as u8),
        };
        delay_ms = 0;
        out.extend_from_slice(&ev);
    }
    Ok(out)
}

/// Encodes one record: `[name_len][name UTF-16LE][events]` (§2).
fn encode_record(m: &Macro) -> Result<Vec<u8>, MacroError> {
    m.validate()?;
    let mut name = Vec::with_capacity(m.name.len() * 2);
    for u in m.name.encode_utf16() {
        name.extend_from_slice(&u.to_le_bytes());
    }
    let mut record = Vec::with_capacity(1 + name.len() + m.actions.len() * 4);
    record.push(name.len() as u8);
    record.extend_from_slice(&name);
    record.extend_from_slice(&encode_actions(&m.actions)?);
    Ok(record)
}

/// Encodes a macro set to the device buffer image (§2, `decompiled`
/// FUN_0048d2d0 build): a directory of `[addr u16 LE, size u16 LE]`
/// entries followed by the records, `addr` including the directory
/// itself, `size` including the name. An empty set encodes to zero
/// bytes; the OEM app sends no macro write at all when nothing is
/// bound (§4).
///
/// The budget is the whole encoded buffer against
/// [`MACRO_BUFFER_SIZE`]. The OEM builder instead refuses a macro
/// when the running record data already reaches the budget, before
/// appending, and adds the directory afterwards (§2.1); the total
/// check here is stricter by at most the directory size.
pub fn encode_macro_buffer(macros: &[Macro]) -> Result<Vec<u8>, MacroError> {
    if macros.len() > MAX_MACROS {
        return Err(MacroError::TooManyMacros(macros.len()));
    }
    let mut records = Vec::with_capacity(macros.len());
    for m in macros {
        records.push(encode_record(m)?);
    }
    let total = macros.len() * 4 + records.iter().map(Vec::len).sum::<usize>();
    if total > MACRO_BUFFER_SIZE {
        return Err(MacroError::BufferTooLarge(total));
    }
    let mut out = Vec::with_capacity(total);
    let mut addr = (macros.len() * 4) as u16;
    for r in &records {
        out.extend_from_slice(&addr.to_le_bytes());
        out.extend_from_slice(&(r.len() as u16).to_le_bytes());
        addr += r.len() as u16;
    }
    for r in &records {
        out.extend_from_slice(r);
    }
    Ok(out)
}

fn decode_action(b: [u8; 4]) -> Action {
    let release = b[0] & 0x80 != 0;
    let kind = (b[0] >> 4) & 0x07;
    let code = b[3];
    let known = match (kind, release) {
        (0, false) if code != 0 && !(0xe0..=0xe7).contains(&code) => {
            Some(Action::KeyDown { usage: code })
        }
        (0, true) if code != 0 && !(0xe0..=0xe7).contains(&code) => {
            Some(Action::KeyUp { usage: code })
        }
        (1, false) if (0xe0..=0xe7).contains(&code) => Some(Action::ModifierDown { usage: code }),
        (1, true) if (0xe0..=0xe7).contains(&code) => Some(Action::ModifierUp { usage: code }),
        (2, false) => MouseButton::from_code(code).map(|button| Action::MouseButtonDown { button }),
        (2, true) => MouseButton::from_code(code).map(|button| Action::MouseButtonUp { button }),
        (3, false) => Some(Action::MouseMoveX { delta: code as i8 }),
        (4, false) => Some(Action::MouseMoveY { delta: code as i8 }),
        (5, false) if code != 0 => Some(Action::MouseWheel { delta: code as i8 }),
        _ => None,
    };
    // The caller turns a non-zero delay into a preceding
    // Action::Delay, read from the raw bytes there.
    match known {
        Some(a) => a,
        None => Action::Unknown(b),
    }
}

fn decode_record(index: usize, record: &[u8]) -> Result<Macro, MacroParseError> {
    let name_len = record[0] as usize;
    if name_len > MACRO_MAX_NAME_CHARS * 2 {
        return Err(MacroParseError::NameTooLong {
            index,
            bytes: name_len,
        });
    }
    if record.len() < 1 + name_len || !(record.len() - 1 - name_len).is_multiple_of(4) {
        return Err(MacroParseError::BadRecordSize {
            index,
            size: record.len() as u16,
            name_len: record[0],
        });
    }
    let name_bytes = &record[1..1 + name_len];
    if !name_len.is_multiple_of(2) {
        return Err(MacroParseError::InvalidName { index });
    }
    let units: Vec<u16> = name_bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let name = String::from_utf16(&units).map_err(|_| MacroParseError::InvalidName { index })?;
    let mut actions = Vec::new();
    for e in record[1 + name_len..].as_chunks::<4>().0 {
        let b: [u8; 4] = *e;
        let a = decode_action(b);
        if let Action::Unknown(raw) = a {
            actions.push(Action::Unknown(raw));
        } else {
            let delay = ((b[0] as u32 & 0x0f) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
            if delay > 0 {
                actions.push(Action::Delay(delay));
            }
            actions.push(a);
        }
    }
    Ok(Macro {
        name,
        repeat: Repeat::default(),
        actions,
    })
}

/// Parses a device buffer image (§2) back into macros. The count
/// comes from the first directory address: the first record sits at
/// `N*4`, so `N = addr(def0)/4` (§2 directory row). Records must be
/// contiguous from there, as the builder writes them. Bytes past
/// the last record are ignored: the app's stack copy is zero-filled
/// past the used length (§2) and a read-back may return the full
/// [`MACRO_BUFFER_SIZE`] (§6). An all-zero buffer of at least 4
/// bytes parses as an empty `Vec`: that is the confirmed empty F75
/// macro store, 4,096 zero bytes in `research/f75-wired-readback.md`.
///
/// Loop settings are not in the record (§1.3), so every parsed
/// macro carries [`Repeat::default`]; overlay the binding's repeat
/// from its matrix entry (§4) for display or re-upload.
pub fn parse_macro_buffer(bytes: &[u8]) -> Result<Vec<Macro>, MacroParseError> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if bytes.len() < 4 {
        return Err(MacroParseError::Truncated {
            needed: 4,
            found: bytes.len(),
        });
    }
    if bytes.iter().all(|&b| b == 0) {
        return Ok(Vec::new());
    }
    let first_addr = u16::from_le_bytes([bytes[0], bytes[1]]);
    if first_addr == 0 || !first_addr.is_multiple_of(4) {
        return Err(MacroParseError::BadDirectory {
            index: 0,
            addr: first_addr,
            size: u16::from_le_bytes([bytes[2], bytes[3]]),
        });
    }
    let n = (first_addr / 4) as usize;
    if n > MAX_MACROS {
        return Err(MacroParseError::TooManyMacros(n));
    }
    if bytes.len() < n * 4 {
        return Err(MacroParseError::Truncated {
            needed: n * 4,
            found: bytes.len(),
        });
    }
    let mut out = Vec::with_capacity(n);
    let mut expected = n * 4;
    for i in 0..n {
        let addr = u16::from_le_bytes([bytes[4 * i], bytes[4 * i + 1]]) as usize;
        let size = u16::from_le_bytes([bytes[4 * i + 2], bytes[4 * i + 3]]);
        if addr != expected {
            return Err(MacroParseError::BadDirectory {
                index: i,
                addr: addr as u16,
                size,
            });
        }
        if size == 0 {
            return Err(MacroParseError::BadRecordSize {
                index: i,
                size,
                name_len: 0,
            });
        }
        if addr + size as usize > bytes.len() {
            return Err(MacroParseError::Truncated {
                needed: addr + size as usize,
                found: bytes.len(),
            });
        }
        let record = &bytes[addr..addr + size as usize];
        let name_len = record[0];
        if (size as usize) < 1 + name_len as usize {
            return Err(MacroParseError::BadRecordSize {
                index: i,
                size,
                name_len,
            });
        }
        out.push(decode_record(i, record)?);
        expected += size as usize;
    }
    Ok(out)
}

/// Cuts a device buffer image into the dongle upload packet
/// sequence (§5.1, `decompiled`): 512-byte blocks, sub-mode
/// (byte 4 high nibble) = block index, each block cut into 14-byte
/// packets with byte 2 = packets in this block, byte 3 = packet
/// index within the block, byte 4 = `(block<<4)|chunk_len`. Pure:
/// the per-packet echo wait, retries and pacing of §5.1 steps 3–4
/// belong to the sender, not this framing. An empty buffer yields
/// no packets, matching the OEM sending nothing when no macro is
/// bound (§4). Buffers over [`MACRO_BUFFER_SIZE`] are rejected.
pub fn macro_upload_packets(buffer: &[u8]) -> Result<Vec<Packet>, MacroError> {
    if buffer.len() > MACRO_BUFFER_SIZE {
        return Err(MacroError::BufferTooLarge(buffer.len()));
    }
    let mut out = Vec::new();
    for (block_idx, block) in buffer.chunks(MACRO_BLOCK_SIZE).enumerate() {
        let total = packet_count(block.len()) as u8;
        for (i, chunk) in block.chunks(PAYLOAD_LEN).enumerate() {
            out.push(Packet::new(
                Command::SetMacro,
                total,
                i as u8,
                ((block_idx as u8) << 4) | chunk.len() as u8,
                chunk,
            ));
        }
    }
    Ok(out)
}

/// The single dongle read request packet (§6, `decompiled`):
/// cmd `0x43`, total 1, index 0, sub 0, length 0, plus checksum.
pub fn macro_read_request() -> Packet {
    Packet::new(Command::GetMacro, 1, 0, 0, &[])
}

#[cfg(test)]
#[path = "macros_tests.rs"]
mod tests;
