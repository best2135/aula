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
no checksum.

| Byte | Meaning |
|---|---|
| 0 | Report ID `0x06` |
| 1 | Command |
| 2..6 | Address `A0 A1 A2 A3` (`inferred` layout, see Commands) |
| 6..8 | Payload length, little-endian (`inferred`) |
| 8..520 | Payload, zero-padded |

For the direct command (`0x08`) the header is constant across the `010c`
family: `06 08 00 00 01 00 7a 01`, then one `R G B` triplet per LED slot
from offset 8, in LED-index order (`related`). Slots are sparse: the F75
uses LED indexes 0–89 with gaps, and the length word `0x017A` (378 = 126
slots × 3) is a family constant, larger than the F75's 80 LEDs.

For detection (`0x82`) the request is `06 82 01 00 01 00 06` padded with
zeros to 520 bytes: address `01 00 01 00`, length 6 (`related`).

## Commands

Byte 1 is the command. Read commands are sent as a feature report, then the
reply is read back with a feature GET on report `0x06`; a bare GET returns
no config data (`inferred`, from the F87-derived reference below).

| Byte 1 | Name | Direction | Evidence |
|---|---|---|---|
| `0x82` | Product signature / model ID read | host to keyboard, then GET | `related` |
| `0x08` | Direct per-LED RGB stream | host to keyboard | `related` |
| `0x84` | Read config region (128 bytes) | host to keyboard, then GET | `inferred` |
| `0x04` | Write config region | host to keyboard | `inferred` |
| `0x8A` | Read per-key color table (512 bytes) | host to keyboard, then GET | `inferred` |
| `0x0A` | Write per-key color table | host to keyboard | `inferred` |
| `0x03` | Keybind blob write | host to keyboard | `inferred` |

Only `0x82` and `0x08` are encoded in `aula-proto` (`wired.rs`). The rest
are specified here as leads, not encoders: per this repo's protocol rules a
write encoder lands only with a capture or a read-back behind it.

### `0x82` model ID

Send the 520-byte request above, then read the 520-byte feature report.
Byte 13 of the reply is the model ID: `0xCD` is the F75, `0xA4` is the F99
(`related`, OpenRGB MR !3062 and SignalRGB use exactly this offset; the
SignalRGB plugin keys its whole device table on it).

### `0x08` direct RGB

```
06 08 00 00 01 00 7a 01  R G B  R G B  ..
```

`colors[i]` goes to LED slot `i`. The board leaves direct mode if frames
stop arriving: the OpenRGB driver resends the last frame whenever more
than one second has passed since the previous send, and SignalRGB simply
re-renders continuously (`related`). A one-shot frame does not persist.

### Config region (`0x84` / `0x04`) — inferred

Address `00 00 01 00`, length `0x0080`. Layout of the 128-byte region, per
an F87-derived reference (`inferred`, unconfirmed on the F75):

| Offset in region | Meaning |
|---|---|
| 10 | Current effect select |
| 64 + 2n | Effect n brightness (`0x09` full … `0x01` dim) |
| 65 + 2n | Effect n speed/color, `(speed << 4) \| colorful` |
| 126..128 | Trailer `5A A5` |

Writes are claimed to apply live, with no save command. The hardware
effect numbering may run one ahead of the OEM app's (`inferred`).

### Color table (`0x8A` / `0x0A`) — inferred

Same address, length `0x0200`: `R G B 00` per slot × 128 (`inferred`).
The F87-derived reference reports byte-exact read-back (persistence), but
could not make the board display the table by pointing the effect select
at the expected self-define slot. Unresolved.

### Keybind blob (`0x03`) — inferred

F87 factory blobs: byte 2 is the layer (`0x00` base, `0x01` FN1), bytes
6..8 are `00 FF`, then one 4-byte slot per key from offset 8:
`page 00 00 usage`, where page `0x00` is HID usage page `0x07` and page
`0x02` is usage page `0x0C`; trailer `5A A5` at bytes 518..520
(`inferred`). No macro command is documented for the F75.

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
this map.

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

- Confirm `0x82` (model at reply byte 13) and `0x08` on a wired F75, and
  capture the exact reply bytes for a test fixture.
- Whether a direct-mode enable sequence (small reports on other report
  IDs, claimed by the F87-derived reference) is needed on the F75, or
  plain `0x08` frames suffice as in OpenRGB and SignalRGB.
- The config region: effect-select offset and numbering, brightness and
  speed/color packing, and whether writes persist across power cycles.
- The color table: which effect-select value displays it.
- Keybind blob on the F75: layer bytes, locked F-row slots, and whether
  the `5A A5` trailer and slot layout match the F87 factory blobs.
- Macros, knob, polling rate and sleep timer over wired USB.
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
