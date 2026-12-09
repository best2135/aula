# Wired USB protocol (Sinowealth)

The F75 wired over USB enumerates as `258a:010c` ("BY Tech Gaming Keyboard",
Sinowealth controller). This transport is separate from the 2.4G dongle in
[wireless.md](wireless.md): different device, different framing.

Nothing here is `confirmed` on a wired F75 in this repo yet — the keyboard
has not been plugged in by cable during this work. Labels used in this file:

- `related`: seen in code for this PID family (`258a:010c`) or a sibling
  Sinowealth board, not yet seen on a wired F75 here.
- `inferred`: derived from a sibling board's captures or code, or from an
  F87-derived reference. Needs a capture or a read-back on a real F75 wired
  before any write encoder exists for it.
- `decompiled`: read from the OEM software's wired class (`CDevG5KB`);
  see the notes in [oem/](oem/handshake.md). `decompiled` describes what
  the OEM app sends, not what a wired F75 was observed to accept.

The OEM command layer is shared across transports (`decompiled`): every
`CDevG5KB` accessor checks a wireless-delegate pointer; when present the
call goes through the dongle object at the same vtable slot instead of
the wired path. Same slot, different framing — e.g. wired realtime is
cmd `0x08` while dongle realtime is `0x88`, and wired `0x88` is a read.

## Interfaces

| Interface | Role | HID usage page / usage | Reports |
|---|---|---|---|
| 0 | Boot keyboard | `0x01` / `0x07` | boot keyboard |
| 1 | Vendor | `0xFF00` / `0x0001`, collection `0x06` | feature `0x06`, 520 bytes (report ID included) |

The OpenRGB detector registers `258a:010c` on interface 1, usage page
`0xFF00`, usage 1 (`related`). SignalRGB's plugin validates the same
endpoint, plus collection `0x06` (`related`). Whether interface 1 carries
further collections (system, consumer, NKRO, mouse) on the F75 is
`inferred` from sibling Sinowealth descriptors and is not needed for
lighting.

## Report layout

Every message is one 520-byte feature report, report ID included. There is
no checksum in the `CDevG5KB` wired path (`decompiled`). (The mouse
class `CDevG5MS` uses a different report-`0x09` framing whose byte 1 is a
checksum — not this transport.)

| Byte | Meaning |
|---|---|
| 0 | Report ID: `0x06` for `Fw=24`, `0x09` otherwise (`decompiled`: `((Fw != 0x18) - 1 & 0xfd) + 9`) |
| 1 | Command |
| 2 | Sub-command / param (e.g. matrix layer, block, or argument) (`decompiled`) |
| 3 | `0` in the wrappers seen (`decompiled`) |
| 4 | Packet count `ceil(len/512)` (`decompiled`) |
| 5 | Packet index (`decompiled`) |
| 6..8 | Chunk length, little-endian (512 max) (`decompiled`) |
| 8..520 | Payload, zero-padded |

Correction: an earlier `inferred` layout here read bytes 2–5 as a 4-byte
address `A0..A3`. The `decompiled` core (`FUN_0048b4d0`) shows they are
sub / 0 / total / index, as above ([oem/handshake.md](oem/handshake.md)).
The length-at-6..7 and report-`0x06`-for-`Fw=24` facts agree under both
readings. F87-derived address claims below are sibling leads only; for
the F75 wired path the `decompiled` header wins.

For the direct command (`0x08`) the header is constant across the `010c`
family: `06 08 00 00 01 00 7a 01`, then one `R G B` triplet per LED slot
from offset 8, in LED-index order (`related`). Slots are sparse: the F75
uses LED indexes 0–89 with gaps, and the length word `0x017A` (378 = 126
slots × 3) is a family constant, larger than the F75's 80 LEDs.

For detection (`0x82`) the request is `06 82 01 00 01 00 06` padded with
zeros to 520 bytes (`related` bytes; header fields now read sub `01`,
`00`, total `01`, index `00`, chunk length `06 00` under the `decompiled`
layout above). The OEM wired Psd read hard-codes cmd `0x82`, length 6
(`decompiled`, [oem/handshake.md](oem/handshake.md)).

Enumeration (`decompiled`): the `Fw=0x18` (24, F75) wired filter is usage
page `0xFF00` / usage 1 with the 520 length field; an `Fw=0x1a` branch
also matches usage page `0xFF02` / usage 2 with length fields `0x208`
and `8`. The dongle (`0xFF02` / 2, lengths `0x13`/`0x14`/`0x14`) and
consumer (`0x000C` / 1) interfaces only set flags inside
`FindHIDDevice` — the dongle is not opened there; its watcher opens it
separately. The Psd read is skipped (treated as a match) when row
`Psd[0]`, `Psd[4]` and `Psd[5]` are all zero.

## Commands

Byte 1 is the command. Read commands are sent as a feature report, then the
reply is read back with a feature GET on report `0x06`; a bare GET returns
no config data (`inferred`, from the F87-derived reference below).

| Byte 1 | Name | Direction | Evidence |
|---|---|---|---|
| `0x82` | Product signature / Psd read (6 bytes) | host to keyboard, then GET | `related` offset; OEM cmd/length `decompiled` |
| `0x03` | SetMatrix (sub = layer) | host to keyboard | `decompiled` ([oem/keymap.md](oem/keymap.md)) |
| `0x83` | GetMatrix (sub = layer) | host to keyboard, then GET | `decompiled` |
| `0x04` | SetLED (128-byte config block) | host to keyboard | `decompiled` ([oem/settings.md](oem/settings.md)); see wireless layout |
| `0x84` | GetLED (128 bytes) | host to keyboard, then GET | `decompiled` |
| `0x05` | SetMacro (sub 0) | host to keyboard | `decompiled` ([oem/macros.md](oem/macros.md)) |
| `0x85` | GetMacro | host to keyboard, then GET | `decompiled` |
| `0x06` | SetGame — per-key colors (sub = arg) | host to keyboard | `decompiled`. **Not** the dongle reset: wired `0x06` is a colour write; the dongle's `0x06` reset applies only through the wireless delegate |
| `0x86` | GetGame — per-key colors (sub = arg) | host to keyboard, then GET | `decompiled` |
| `0x08` | SetRealData — direct per-LED RGB stream (realtime write) | host to keyboard | `related` header; OEM slot `decompiled` |
| `0x88` | GetRealData — **read** | host to keyboard, then GET | `decompiled`. Wired `0x88` is a read request, the opposite direction from dongle `0x88` realtime writes; do not merge the two meanings |
| `0x0A` | SetLedRgbTab — RGB palette write (sub 0) | host to keyboard | `decompiled` |
| `0x8A` | GetLedRgbTab — RGB palette read (490 bytes in a 512 page) | host to keyboard, then GET | `decompiled` |
| `0x0B` | SetScreenParam (sub 0) | host to keyboard | `decompiled` |
| `0x0E` | Music data (slot 15; name inferred) | host to keyboard | `decompiled` cmd, name `inferred` |
| `0x11` | **DANGER — ResetDevice (factory reset)** | host to keyboard | `decompiled`. **Never send** |

Sibling `inferred` leads from the F87 reference and OpenRGB/SignalRGB
that do **not** match this table (address-style headers, `0x8A`/`0x0A` as
a 512-byte colour table, `0x84`/`0x04` config offsets) are kept below
labelled as sibling leads, not F75 wired facts.

Only `0x82` and `0x08` are encoded in `aula-proto` (`wired.rs`). The rest
are specified here as leads, not encoders: per this repo's protocol rules a
write encoder lands only with a capture or a read-back behind it. The
`decompiled` rows above describe what the OEM app sends; they are not by
themselves a licence to send — no wired F75 capture/read-back exists in
this repo yet.

Wired transfer shape (`decompiled`, [oem/handshake.md](oem/handshake.md)):
payloads chunk at 512 bytes per page; the reader reassembles from offset
8 using header bytes 6–7 and does **not** verify the reply cmd byte,
index or total. Caller delays are 20 ms before each chunk (7 ms
realtime); `SetFeature` failure retries with a 70 ms delay, at most 3
sends; a `GetFeature` failure is only logged and the payload is copied
anyway. When a wireless object is attached, the wired accessors delegate
to the dongle instead — so a wired-slot call may never touch this
transport.

### `0x82` model ID

Send the 520-byte request above, then read the 520-byte feature report.
Byte 13 of the reply is the model ID: `0xCD` is the F75, `0xA4` is the F99
(`related`, OpenRGB MR !3062 and SignalRGB use exactly this offset; the
SignalRGB plugin keys its whole device table on it). Under the
`decompiled` layout the payload starts at byte 8, so bytes 8–13 are the
6-byte Psd and byte 13 is Psd[5], the model byte — the same fingerprint
the dongle `0x05` reply carries at its byte 10 ([oem/handshake.md](oem/handshake.md)).
The OEM compares all 6 Psd bytes against the `KB.ini` row and closes the
handle on mismatch; byte 13 alone is the model only because Psd[5] is
the model ID. The read is skipped entirely when row Psd[0], Psd[4] and
Psd[5] are all zero.

### `0x08` direct RGB

```
06 08 00 00 01 00 7a 01  R G B  R G B  ..
```

`colors[i]` goes to LED slot `i`. The board leaves direct mode if frames
stop arriving: the OpenRGB driver resends the last frame whenever more
than one second has passed since the previous send, and SignalRGB simply
re-renders continuously (`related`). A one-shot frame does not persist.

`decompiled` ([oem/lighting.md](oem/lighting.md)): the OEM wired
`SetRealData` (`FUN_0048c6e0`) always uses cmd `0x08` sub 0 — the
caller's sub argument is dropped — with a 7 ms delay per 512-byte
chunk. There is no sub-mode nibble on the wired realtime path; the
`0x88` sub-modes are a wireless-transport feature. Wired `GetRealData`
(cmd `0x88` sub 0) has no wireless delegate, unlike the other getters.

### Config region (`0x84` / `0x04`) — `decompiled` on the OEM wired path

The OEM wired GetLED/SetLED use the same 128-byte block as the dongle
(`decompiled`, [oem/settings.md](oem/settings.md),
[oem/lighting.md](oem/lighting.md)): read it, check the
`5a a5` footer at `0x7e`–`0x7f` (retrying up to 5 times), rebuild the
named fields, write the whole block back. Effect slots start at block
offset `0x3a` (brightness byte, then `(speed HW << 4) | colour index`),
the mode byte is `0x0a`, the custom flag `0x09` (UI index equals
`GaoshouIndex`, not mode byte 21), byte `0x0b` is
`StartGp + GaoshouGroupIndex` (`0x20` + group, not a direction field),
bytes `0x38`–`0x39` are always `ff ff`, sleep raw `0x18` (0 = off),
debounce `0x03` — see the full byte map in [wireless.md](wireless.md).
**The OEM writes only effect slots 0–15 on the F75** (the runtime
count is 16: 20 named effects minus 4 `LedMask`-hidden); slots 16–19
are preserved from the preceding read. The wired
row has no sleep lists in its `KB.ini` (`data`), so the OEM parser falls
back to default lists (UI/30 = hardware, including raw 1 = 30 s).

No partial LED-block writes exist on either transport (`decompiled`):
the whole 128 bytes are sent every time (one 520-byte wired report,
20 ms before the chunk, `HidD_SetFeature` retry ×3 at 70 ms spacing).

Sibling lead, not F75: an F87-derived reference (`inferred`) placed
effect slots at region offsets 64 + 2n with an address header
`00 00 01 00` / length `0x0080`, claimed live writes with no save
command, and suspected the hardware effect numbering runs one ahead of
the OEM app's. Those offsets conflict with the `decompiled` block above
(slots at `0x3a`, `0x3a` = 58 decimal); keep them labelled `inferred`
sibling data. Nothing here is `confirmed` on a wired F75.

### Colour and palette tables (`0x06`/`0x86`, `0x0A`/`0x8A`) — `decompiled`

On the OEM wired path, per-key colours are SetGame/GetGame: write cmd
`0x06`, read cmd `0x86`, sub = arg (`decompiled`,
[oem/handshake.md](oem/handshake.md)). `decompiled` write shape
([oem/lighting.md](oem/lighting.md)): the Gaoshou/Self-define path —
the only SetGame caller in ApplySetting — writes cmd `0x06` sub =
group index with a **384-byte** planar buffer (`MatrixLen=128 × 3`
plane stride; 378 key bytes). The RGB palette table is
SetLedRgbTab/GetLedRgbTab: write `0x0A`, read `0x8A`, sub 0
(`decompiled`; delegates to the wireless object when present). The
490-byte read size and trailer are `confirmed` on the dongle only —
see [wireless.md](wireless.md). The OEM palette *write* builds entry
0's palette at offset 0 and sends `(count+1)*21` = 357 bytes on the
F75, or a 512-byte CRC-framed buffer (`5a a5` at offset 506, rest
zero) when `CRC=1` — which conflicts with the third-party
`(s+1)*21` addressing in wireless.md; unresolved, both kept there.

Sibling lead, not F75: the F87-derived reference (`inferred`) read
`0x8A` / wrote `0x0A` as a 512-byte colour table (`R G B 00` × 128) at
the config address, reported byte-exact read-back, but could not make
the board display it via the expected self-define slot. Unresolved as
a sibling claim; for the F75 OEM path `0x0A`/`0x8A` are the palette.

### Keymap matrix (`0x03` / `0x83`) — `decompiled`

Wired SetMatrix is cmd `0x03`, GetMatrix is cmd `0x83` (the formerly
unnamed wrapper in `research/oem-software/inventory.md` §4.3 is
GetMatrix), layer in byte 2, 512-byte payload chunks (`decompiled`,
[oem/keymap.md](oem/keymap.md)). The OEM writes whole layers (its
buffer is `MatrixLen=128` × 4 = 512 bytes, with a `00 00 5a a5` footer
at bytes 508–511 when `CRC=1`), never single entries. `MatrixLen=128`
is the OEM internal capacity (loader default `0x80`); the wire matrix
block is 126 entries / 504 bytes (`confirmed` on the dongle,
[oem/device-data.md](oem/device-data.md)). Whether a wired F75 replies
504 or 512 bytes is unobserved — keep both facts labelled.

Sibling lead, not F75: F87 factory blobs (`inferred`) had layer in
byte 2 (`0x00` base, `0x01` FN1), bytes 6..8 `00 FF`, then
`page 00 00 usage` slots (page `0x00` = HID page `0x07`, page `0x02` =
page `0x0C`) with a `5A A5` trailer at bytes 518..520. That slot/trailer
shape does not match the OEM F75 matrix path above.

### Macros (`0x05` / `0x85`) — `decompiled`

Wired SetMacro is cmd `0x05` (sub 0), GetMacro is cmd `0x85`, in the
520-byte frame above, 512 bytes per page, no ack on write (`decompiled`,
[oem/macros.md](oem/macros.md)). The buffer format (directory + records
+ 4-byte events) and the type-`0x03` matrix binding are transport-
independent; see [wireless.md](wireless.md). No macro bytes have been
seen on a real wired F75.

### DANGER — factory reset (`0x11`)

**DANGER — never send wired cmd `0x11`.** `CDevG5KB::ResetDevice` sends
cmd `0x11`, sub 0, one caller-supplied payload byte (value unresolved)
when no wireless object is present; with a wireless object it tail-calls
the dongle reset, cmd `0x06` (`decompiled`,
[oem/settings.md](oem/settings.md)). Both are whole-device factory
resets. Firmware/bootloader/update commands are likewise never sent
(AGENTS.md).

### Sibling Sinowealth controllers — related, different boards

These share the family shape (a small command report plus a bulk data
report) but different PIDs, report sizes and layouts. They are leads for
the `inferred` rows above, not F75 encoders:

| Board (PID) | Command channel | Data report |
|---|---|---|
| `0016` (Keyboard16) | report `0x05`, 6 bytes: init `05 01 AA BB 2F 3E`; reads `05 83` modes, `05 88` colors, `05 89` per-LED banks. Bit 7 of byte 1 marks a read reply | report `0x06`, 1032 bytes; mode byte at 21, per-key flag at 20, per-effect `brightness:speed` records from 32, planar B/G/R per-LED planes |
| FL ESPORTS F11 (Keyboard) | same `0x05` channel, detect read `05 83 B6 00 00 00` | report `0x06`, 1032 bytes; direct `06 09 BC 00 40` with planar B/G/R planes; mode packet `06 03 B6 ..` with mode at byte `0x15` and packed speed+brightness |
| Glorious mice (Sinowealth mouse) | report `0x05`: firmware `05 01`, profile read `05 11` | report `0x04`, 520 bytes; write flag `0x7B` at byte 3, mode at `0x35`, per-mode brightness/speed nibbles and `R B G` colors from `0x36` |
| Genesis Thor 300 (`0090`) | report `0x0A`, 8 bytes: `03` init, `0A` mode/brightness/speed/color, `0C` single LED, `0x89` commit | none |

No save/commit command exists for the `010c` boards in either OpenRGB or
SignalRGB: the OpenRGB `010c` controller advertises only Off and Direct
modes and marks save unsupported (`related`). On the F75 the Fn key has no
HID usage; its LED (53) is reachable only by raw LED index.

## F75 LED index map

Key name to LED index in the `0x08` direct payload, from the OpenRGB
`010c` device table, cross-checked against SignalRGB's F75 layout
(`related`). HID usage is the USB HID keyboard/keypad usage (page `0x07`),
the same keying the wireless transport uses, so one per-key request can
target either transport. Indexes are sparse: 80 LEDs in slots 0–89, gaps
at 6, 23, 29, 41, 47, 65, 71, 75, 76, 84. Right Alt and Menu have no LED in
this map. Gap 84 is a gap in the *LED* map only: matrix index 84 is the
knob/wheel entry (`07 00 00 1d`, `confirmed` on the dongle;
[oem/device-data.md](oem/device-data.md)) — it is not "no physical
control", and it has no LED slot here. Indices 75/76 likewise carry
factory ISO defaults in the matrix (normal layer) despite having no
LED-map entry.

| Key | HID usage | LED |
|---|---|---|
| Esc | 0x29 | 0 |
| F1 | 0x3A | 12 |
| F2 | 0x3B | 18 |
| F3 | 0x3C | 24 |
| F4 | 0x3D | 30 |
| F5 | 0x3E | 36 |
| F6 | 0x3F | 42 |
| F7 | 0x40 | 48 |
| F8 | 0x41 | 54 |
| F9 | 0x42 | 60 |
| F10 | 0x43 | 66 |
| F11 | 0x44 | 72 |
| F12 | 0x45 | 78 |
| Backtick | 0x35 | 1 |
| 1 | 0x1E | 7 |
| 2 | 0x1F | 13 |
| 3 | 0x20 | 19 |
| 4 | 0x21 | 25 |
| 5 | 0x22 | 31 |
| 6 | 0x23 | 37 |
| 7 | 0x24 | 43 |
| 8 | 0x25 | 49 |
| 9 | 0x26 | 55 |
| 0 | 0x27 | 61 |
| Minus | 0x2D | 67 |
| Equals | 0x2E | 73 |
| Backspace | 0x2A | 79 |
| Delete | 0x4C | 85 |
| Tab | 0x2B | 2 |
| Q | 0x14 | 8 |
| W | 0x1A | 14 |
| E | 0x08 | 20 |
| R | 0x15 | 26 |
| T | 0x17 | 32 |
| Y | 0x1C | 38 |
| U | 0x18 | 44 |
| I | 0x0C | 50 |
| O | 0x12 | 56 |
| P | 0x13 | 62 |
| Left Bracket | 0x2F | 68 |
| Right Bracket | 0x30 | 74 |
| Backslash | 0x31 | 80 |
| Page Up | 0x4B | 86 |
| Caps Lock | 0x39 | 3 |
| A | 0x04 | 9 |
| S | 0x16 | 15 |
| D | 0x07 | 21 |
| F | 0x09 | 27 |
| G | 0x0A | 33 |
| H | 0x0B | 39 |
| J | 0x0D | 45 |
| K | 0x0E | 51 |
| L | 0x0F | 57 |
| Semicolon | 0x33 | 63 |
| Quote | 0x34 | 69 |
| Enter | 0x28 | 81 |
| Page Down | 0x4E | 87 |
| Left Shift | 0xE1 | 4 |
| Z | 0x1D | 10 |
| X | 0x1B | 16 |
| C | 0x06 | 22 |
| V | 0x19 | 28 |
| B | 0x05 | 34 |
| N | 0x11 | 40 |
| M | 0x10 | 46 |
| Comma | 0x36 | 52 |
| Period | 0x37 | 58 |
| Slash | 0x38 | 64 |
| Right Shift | 0xE5 | 70 |
| Up Arrow | 0x52 | 82 |
| End | 0x4D | 88 |
| Left Ctrl | 0xE0 | 5 |
| Left Win | 0xE3 | 11 |
| Left Alt | 0xE2 | 17 |
| Space | 0x2C | 35 |
| Fn | none | 53 |
| Right Ctrl | 0xE4 | 59 |
| Left Arrow | 0x50 | 77 |
| Down Arrow | 0x51 | 83 |
| Right Arrow | 0x4F | 89 |

## Open questions

- Confirm `0x82` (Psd at reply bytes 8–13, model at byte 13) and `0x08`
  on a wired F75, and capture the exact reply bytes for a test fixture.
  Every `decompiled` row above still needs that wired confirmation.
- Whether a direct-mode enable sequence (small reports on other report
  IDs, claimed by the F87-derived reference) is needed on the F75, or
  plain `0x08` frames suffice as in OpenRGB and SignalRGB.
- The config region on a real wired F75: whether the `decompiled`
  128-byte block (slots at `0x3a`) matches the wire there, its
  effect numbering, and whether writes persist across power cycles.
- The colour/palette tables on a real wired F75, and which
  effect-select value displays the per-key colours.
- The matrix on the F75 wired path: 504- vs 512-byte reply, locked
  F-row slots, and whether the OEM footer (bytes 508–511) is stored.
- Macros over wired USB: format is `decompiled`, unobserved on a device;
  knob entry 84 behaviour, polling rate (no OEM F75 setting exists),
  and the sleep timer (wired row falls back to parser default lists)
  all still need a wired capture/read-back.
- The `0x11` reset payload byte value — documented only so it is never
  sent; do not probe it.
- The other collections on interface 1, and the `0xFF04` report `0x06`
  noted in [wireless.md](wireless.md) (that one belongs to the dongle).

## Sources

Facts only; all code in this repo is written from scratch.

- OpenRGB merge request !3062, `SinowealthKeyboard10cController` (detect,
  direct frame, F75/F99 device tables). GPL-2.0-or-later.
- OpenRGB `Controllers/SinowealthController` sibling controllers
  (`SinowealthKeyboardController`, `SinowealthKeyboard16Controller`,
  `SinowealthController` mouse, `SinowealthKeyboard90Controller`).
  GPL-2.0-or-later.
- SignalRGB `signal-plugins`, `Plugins/Sinowealth/Sinowealth_Keyboard_Controller.js`
  (same `0x82`/`0x08` frames, F75 LED layout). No license file in that
  repo; treated as facts only.
- `cloudglides/aula-f75-linux-drivers`, `docs/PROTOCOL.md` (config
  region, color table, keybind blob leads). MIT.
- OEM decompilation notes: [oem/handshake.md](oem/handshake.md),
  [oem/keymap.md](oem/keymap.md), [oem/macros.md](oem/macros.md),
  [oem/settings.md](oem/settings.md),
  [oem/status-and-knob.md](oem/status-and-knob.md),
  [oem/lighting.md](oem/lighting.md),
  [oem/device-data.md](oem/device-data.md). Function addresses
  there refer to the current tri-mode `OemDrv.exe`.
