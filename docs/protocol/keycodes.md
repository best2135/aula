# Keymap and keycodes
The keymap matrix commands (`0x01`/`0x41`) carry one 4-byte entry per LED index. A real F75 reads back 126 entries (504 bytes) per layer (`confirmed`); the OEM app uses 128-entry (512-byte) layer buffers including a `00 00 5a a5` footer when `CRC=1` (`decompiled` — both facts kept, see [wireless.md](wireless.md) and [oem/keymap.md](oem/keymap.md)). Sub-mode 0 is the normal layer, sub-mode 1 is the Fn layer; the OEM also handles sub-modes 2 (FN2) and 3 (TAP), which the F75 defines no data for (`decompiled`). See [wireless.md](wireless.md) for framing, and [wired.md](wired.md) for the wired matrix commands `0x03`/`0x83`.
Evidence: `third-party` (public WebHID configurator for the F75, https://github.com/TrueIG/AULA-F75-configurator; facts only) except where marked `confirmed` from a real F75 readback (`research/f75-readback.md`), or `decompiled` from the OEM software (see [oem/keymap.md](oem/keymap.md), [oem/macros.md](oem/macros.md), [oem/status-and-knob.md](oem/status-and-knob.md), [oem/device-data.md](oem/device-data.md) and [oem/lighting.md](oem/lighting.md)).
## Entry encoding
| Bytes | Meaning |
|---|---|
| `00 mod first second` | Keyboard: `mod` is a modifier bitmask, `first`/`second` are HID keyboard usages (page `0x07`) |
| `01 .. .. ..` | Mouse action; full 4-byte values in the mouse table |
| `02 00 hi lo` | Media (consumer page) usage, 16-bit big-endian in bytes 2–3 |
| `03 mode count index` | Macro binding (`decompiled`): mode and count from the loop setting (below), index = macro buffer ID − 1. The third-party source displays a macro entry but cannot create one; that limitation is the source's, not the device's or the OEM app's |
| `07/08 .. .. ..` | Special firmware function; values in the special table |
| `0d 00 00 00` / `0d 01 00 00` | The Fn / Fn2 key itself (`FN_TYPE`, `decompiled`). The third-party source refuses to edit a type-`0x0d` entry, but the OEM allows remapping the Fn position on the F75 (`FnNotToSet=0`, `data` + `decompiled`) |
| `05 .. .. ..`, `06 00 00 07`, `10 00 00 02/04` | Internal-only converter outputs for unresolved internal codes (`decompiled`); meanings unresolved — do not treat as assignable functions |
| `00 00 00 00` | Disabled key |

Encoding rules used by the source's editor (`third-party`):
- A single key with modifiers is `00 mod 00 usage`: the usage goes in byte 3, byte 2 stays 0.
- A modifier on its own is `00 mod 00 00`.
- Media is `02 00 usage>>8 usage&0xff`.
- Preset keyboard combos (command table below) put the first usage in byte 2 and 0 in byte 3, e.g. Alt+F4 is `00 04 3d 00`. Both forms occur on a real F75 (see below); decoders must accept usages in either byte.
- Exact 4-byte matches are decoded before generic types: command presets, then mouse, then special. Type `0x00` is then read generically, then media by usage value.
- Macro entries (`decompiled`, [oem/macros.md](oem/macros.md)): byte 1 is the wire loop mode (1 = cycle N times with byte 2 = N; 2 and 4 write byte 2 = 1), byte 3 is the 1-based hardware buffer ID minus 1, assigned in layer-then-key order. The text assignment for modes 2/4 (until released / until any key pressed) is `inferred` from dialog string order — confirm by capture. Only macros bound to a key enter the device buffer.
- Keyboard byte order (`decompiled`): the OEM converter puts vk2 in byte 2 and vk1 in byte 3, which is why both `00 mod 00 usage` and preset combos like `00 04 3d 00` occur. Special conversions: VK `0xfa`/`0xfb` become `0d 00 00 00` / `0d 01 00 00` (Fn/Fn2), VK `0x40` is hard-coded to Space `00 00 00 2c`, and some VKs (`0x88`–`0x8f`, `0x99`–`0x9b`) become media entries instead.

`aula-proto` models this as `KeyAction` (`crates/aula-proto/src/keymap.rs`): typed variants for keyboard (modifiers + both usage bytes), mouse button/scroll, media usage, macro (mode, count, buffer ID − 1), system code (type `0x07`), lighting (type `0x08` group/sub/code), Fn and Fn2, plus `Unknown([u8; 4])` for bytes that fit no typed form; parsing and re-encoding round-trips every entry. `Keymap::set_packets` frames a whole layer as the `0x01` sequence (36 packets over the 504-byte block; the OEM's 512-byte buffer and footer are in [oem/keymap.md](oem/keymap.md)). `ASSIGNABLE_ACTIONS` lists the actions the OEM dialog offers, with display names (`KeyAction::display_name`).

A real F75's factory normal layer matches this encoding at every physical index (`confirmed`): plain keys are `00 00 00 usage`, modifiers alone are `00 mod 00 00`, and index 53 (Fn) is `0d 00 00 00` in both layers.
## Modifiers

Modifier bits in byte 1 of a type-`0x00` entry. `third-party`; agrees with the OEM parser/converter (`decompiled`, [oem/keymap.md](oem/keymap.md)).
| Bit | Modifier |
|---|---|
| `0x01` | Ctrl |
| `0x02` | Shift |
| `0x04` | Alt |
| `0x08` | Win |
| `0x10` | Right Ctrl |
| `0x20` | Right Shift |
| `0x40` | Right Alt |
| `0x80` | Right Win |

## HID keyboard usages

Page `0x07`. Names are short labels. `third-party`.
| Usage | Key | Usage | Key |
|---|---|---|---|
| `0x04` | A | `0x05` | B |
| `0x06` | C | `0x07` | D |
| `0x08` | E | `0x09` | F |
| `0x0a` | G | `0x0b` | H |
| `0x0c` | I | `0x0d` | J |
| `0x0e` | K | `0x0f` | L |
| `0x10` | M | `0x11` | N |
| `0x12` | O | `0x13` | P |
| `0x14` | Q | `0x15` | R |
| `0x16` | S | `0x17` | T |
| `0x18` | U | `0x19` | V |
| `0x1a` | W | `0x1b` | X |
| `0x1c` | Y | `0x1d` | Z |
| `0x1e` | 1 | `0x1f` | 2 |
| `0x20` | 3 | `0x21` | 4 |
| `0x22` | 5 | `0x23` | 6 |
| `0x24` | 7 | `0x25` | 8 |
| `0x26` | 9 | `0x27` | 0 |
| `0x28` | Enter | `0x29` | Esc |
| `0x2a` | Backspace | `0x2b` | Tab |
| `0x2c` | Space | `0x2d` | - |
| `0x2e` | = | `0x2f` | [ |
| `0x30` | ] | `0x31` | \\ |
| `0x32` | # (ISO) | `0x33` | ; |
| `0x34` | ' | `0x35` | ` |
| `0x36` | , | `0x37` | . |
| `0x38` | / | `0x39` | CapsLock |
| `0x3a` | F1 | `0x3b` | F2 |
| `0x3c` | F3 | `0x3d` | F4 |
| `0x3e` | F5 | `0x3f` | F6 |
| `0x40` | F7 | `0x41` | F8 |
| `0x42` | F9 | `0x43` | F10 |
| `0x44` | F11 | `0x45` | F12 |
| `0x46` | PrintScreen | `0x47` | ScrollLock |
| `0x48` | Pause | `0x49` | Insert |
| `0x4a` | Home | `0x4b` | PgUp |
| `0x4c` | Delete | `0x4d` | End |
| `0x4e` | PgDn | `0x4f` | → |
| `0x50` | ← | `0x51` | ↓ |
| `0x52` | ↑ | `0x53` | NumLock |
| `0x54` | Num / | `0x55` | Num * |
| `0x56` | Num - | `0x57` | Num + |
| `0x58` | Num Enter | `0x59` | Num 1 |
| `0x5a` | Num 2 | `0x5b` | Num 3 |
| `0x5c` | Num 4 | `0x5d` | Num 5 |
| `0x5e` | Num 6 | `0x5f` | Num 7 |
| `0x60` | Num 8 | `0x61` | Num 9 |
| `0x62` | Num 0 | `0x63` | Num . |
| `0x64` | \\ (ISO) | `0x65` | Menu |
| `0x68` | F13 | `0x69` | F14 |
| `0x6a` | F15 | `0x6b` | F16 |
| `0x6c` | F17 | `0x6d` | F18 |
| `0x6e` | F19 | `0x6f` | F20 |
| `0x70` | F21 | `0x71` | F22 |
| `0x72` | F23 | `0x73` | F24 |
| `0x87` | /? (ABNT2) | | |

## Media usages

Consumer page, 16-bit, big-endian in bytes 2–3 of a type-`0x02` entry. `third-party`.
| Usage | Action |
|---|---|
| `0x0cd` | Play/Pause |
| `0x0b7` | Stop |
| `0x0b6` | Previous track |
| `0x0b5` | Next track |
| `0x0e9` | Volume up |
| `0x0ea` | Volume down |
| `0x0e2` | Mute |
| `0x06f` | Screen brightness up |
| `0x070` | Screen brightness down |
| `0x183` | Media player |
| `0x18a` | Email |
| `0x192` | Calculator |
| `0x194` | My computer |
| `0x221` | Search |
| `0x223` | Browser home |
| `0x224` | Browser back |
| `0x225` | Browser forward |
| `0x226` | Browser stop |
| `0x227` | Browser refresh |
| `0x22a` | Favorites |

The OEM converter emits every usage above (`decompiled`,
[oem/keymap.md](oem/keymap.md)), but its dialog builder offers only 14
of them: it does not offer media player (`0x183`), search (`0x221`), or
browser back/forward/stop/refresh (`0x224`–`0x227`). A `media_task`
display icon exists while the converter returns −1 for its code, so
that function cannot be produced by this build. The builder and display
icon vocabularies also differ (e.g. `media_play` vs `media_pause`,
`media_volinc` vs `media_volup`); the shipped skin files use the
builder names.

## Mouse actions (type 0x01)

`third-party`.
| Bytes | Action |
|---|---|
| `01 01 01 00` | Left click |
| `01 02 01 00` | Right click |
| `01 03 01 00` | Middle click |
| `01 04 01 00` | Forward (mouse) |
| `01 05 01 00` | Back (mouse) |
| `01 01 02 00` | Double click |
| `01 08 00 00` | Scroll up |
| `01 09 00 00` | Scroll down |
| `01 01 03 32` | Unresolved (`decompiled` converter output, no icon) |
| `01 07 ff 32` | Unresolved (`decompiled` converter output, no icon) |
| `01 06 ff 32` | Unresolved (`decompiled` converter output, no icon) |

`decompiled` ([oem/keymap.md](oem/keymap.md)): double-click and scroll
entries are producible by the converter and listed above, but the OEM
dialog builder offers only the five button functions (left, middle,
right, forward, back). The `ms_rdbclick` display icon exists while the
converter returns −1 for its code, so it cannot be produced. One
converter conditional swaps forward/backward when a dialog parameter
is set; that parameter's identity is unresolved.

## Command presets (type 0x00 combos)

`third-party`; all nine agree with the OEM converter (`decompiled`,
[oem/keymap.md](oem/keymap.md)). Disable is `00 00 00 00` (also the
empty-entry encoding). The OEM build offers no sleep/wakeup key
function: `adv_sleep.png`, `adv_wakeup.png` and `adv_aswd.png` ship in
the skin pack (`data`) but no code path in the builder, display switch
or converter references them (`decompiled`, bounded search).
| Bytes | Action |
|---|---|
| `00 04 3d 00` | Close window (Alt+F4) |
| `00 08 0f 00` | Lock computer (Win+L) |
| `00 08 15 00` | Run (Win+R) |
| `00 08 07 00` | Show desktop (Win+D) |
| `00 05 4c 00` | Task manager (Ctrl+Alt+Del) |
| `00 01 2e 00` | Zoom in (Ctrl+=) |
| `00 01 2d 00` | Zoom out (Ctrl+-) |
| `00 01 1d 00` | Undo (Ctrl+Z) |
| `00 01 16 00` | Save (Ctrl+S) |

## Special functions (type 0x07/0x08)

`third-party`.
| Bytes | Action |
|---|---|
| `07 00 00 01` | Lock Win key |
| `07 00 00 02` | Lock keyboard |
| `07 00 00 04` | Factory reset (hold) — a firmware function bound to a key, **not** the host reset commands; the host factory-reset commands (dongle `0x06`, wired `0x11`) are DANGER / never-send |
| `07 00 00 05` | Unresolved (factory FN1 at LED 7) |
| `07 00 00 06` | Unresolved (factory FN1 at LED 13) |
| `07 00 00 07` | Unresolved (factory FN1 at LED 19) |
| `07 00 00 08` | Unresolved (factory FN1 at LED 1) |
| `07 00 00 0a` | Unresolved (factory FN1 at LED 33) |
| `07 00 00 11` | Unresolved (factory FN1 at LED 34) |
| `07 00 00 18` | Windows mode (factory FN1 at LED 14; named in OEM strings) |
| `07 00 00 19` | Unresolved (factory FN1 at LED 8) |
| `07 00 00 1a` | Unresolved (factory FN1 at LED 20) |
| `07 00 00 1d` | Unresolved here (knob/wheel entry 84, normal layer — see below) |
| `08 00 00 00` | Next light effect |
| `08 00 00 01` | Unresolved (factory FN1 at LED 4; previous effect by symmetry is `inferred` from the third-party name only) |
| `08 02 00 00` | Unresolved (factory FN1 at LED 2) |
| `08 03 01 00` | LED brightness up |
| `08 03 02 00` | LED brightness down |
| `08 04 01 00` | Effect speed up |
| `08 04 02 00` | Effect speed down |

`decompiled` + `data` + `confirmed` ([oem/keymap.md](oem/keymap.md)):
only `07 00 00 01/02/04` and `08 00 00 00` are produced by the OEM UI /
converter; every other code above arrives only as a verbatim factory
`[FN1]` entry (internal type 9), with no converter case and no UI icon.
Except `0x18` (Windows mode, named in the OEM strings), the unresolved
codes are named nowhere in the OEM build. The key-assignment dialog
offers no type-`0x08` function at all.

## LED index order

Entry index in the matrix (and in the per-key colors block, and as the key byte in realtime color groups) is the LED index. The F75 ANSI board has 80 physical keys at the indices below (the knob at 84 is separate, below). `third-party` for the assignment; every assignment below was checked against a real F75's factory matrix, where the normal-layer usage at each index is that key's HID usage (`confirmed`). Realtime group key bytes are these LED indices, not HID usages (`decompiled`, [oem/lighting.md](oem/lighting.md)): Space is LED 35, U is LED 44 (`0x2c`) — a `0x2c` key byte in a realtime group is U, not Space.
| LED index | Key | LED index | Key |
|---|---|---|---|
| 0 | Esc | 1 | ` |
| 2 | Tab | 3 | CapsLock |
| 4 | LShift | 5 | LCtrl |
| 7 | 1 | 8 | Q |
| 9 | A | 10 | Z |
| 11 | LWin | 12 | F1 |
| 13 | 2 | 14 | W |
| 15 | S | 16 | X |
| 17 | LAlt | 18 | F2 |
| 19 | 3 | 20 | E |
| 21 | D | 22 | C |
| 24 | F3 | 25 | 4 |
| 26 | R | 27 | F |
| 28 | V | 30 | F4 |
| 31 | 5 | 32 | T |
| 33 | G | 34 | B |
| 35 | Space | 36 | F5 |
| 37 | 6 | 38 | Y |
| 39 | H | 40 | N |
| 42 | F6 | 43 | 7 |
| 44 | U | 45 | J |
| 46 | M | 48 | F7 |
| 49 | 8 | 50 | I |
| 51 | K | 52 | , |
| 53 | FN | 54 | F8 |
| 55 | 9 | 56 | O |
| 57 | L | 58 | . |
| 59 | RCtrl | 60 | F9 |
| 61 | 0 | 62 | P |
| 63 | ; | 64 | / |
| 66 | F10 | 67 | - |
| 68 | [ | 69 | ' |
| 70 | RShift | 72 | F11 |
| 73 | = | 74 | ] |
| 77 | Left | 78 | F12 |
| 79 | Backspace | 80 | \\ |
| 81 | Enter | 82 | Up |
| 83 | Down | 85 | Delete |
| 86 | PgUp | 87 | PgDn |
| 88 | End | 89 | Right |

Indices with no physical key on this board: 6, 23, 29, 41, 47, 65, 71 read back as disabled (`00000000`) in both layers on a real F75 (`confirmed`). Two more indices have no key on the ANSI board but carry factory defaults:
- 75: `00 00 00 32` on the normal layer (the ISO `#` usage), disabled on the Fn layer.
- 76: `00 00 00 64` on the normal layer (the ISO backslash usage), disabled on the Fn layer.

Index 84 is **not** a no-key gap — it is the knob (wheel), outside the 80-key ANSI set:
- 84: `07 00 00 1d` on the normal layer; disabled on the Fn layer. `data` + `confirmed` ([oem/device-data.md](oem/device-data.md)): `KB.ini` record K81 (`Wheel`) assigns LED index 84 to the wheel, and the readback confirms the factory entry there; "no key" holds only for the 80-key ANSI set, not for the knob. `decompiled` ([oem/status-and-knob.md](oem/status-and-knob.md)): internal type 9 (`K81`, zero rect, code 1, extra `0x0700001d`) stored byte-swapped, **not** an adv/type-6 function, and `0x1d` appears in no OEM adv transform table. Its rect is `0,0,0,0`, so no OEM hit-test can select it and the OEM UI never writes entry 84 except as part of the whole factory matrix; the separate `WheelMode`/`KnobIndex` machinery is absent on the F75 (`data`). What firmware does with `07 00 00 1d` at 84 (rotate vs press, scroll vs volume) is not determined by the decompile, and non-factory entry-84 writes were never observed — do not send entry-84 changes to a real keyboard until capture establishes them.

Indices 90–125 are disabled in both layers in the readback (`confirmed`). The matrix order is a scanning grid, not reading order: it runs down the first column (Esc, backtick, Tab, Caps Lock, Left Shift, Left Ctrl at 0–5), then across in steps of six, with the spacebar at 35 and the Fn key at 53.

Layers and editability (`decompiled`, [oem/keymap.md](oem/keymap.md)): the OEM allocates four layers (normal, FN1, FN2, TAP) and FillMatrix/ApplySetting handle all four, gated by `LayerMask` and per-layer dirty bits; the F75 `KB.ini` defines only `[FN1]`, with no `[FN2]`/`[TAP]` sections and no `LayerMask` line (`data`), so it writes layers 0 and 1 in practice. `FnNotToSet` defaults to 1 when absent but is `0` on every F75 row, so the Fn position **can** be remapped by the OEM UI (a new Fn assignment propagates to layers 0–2); the third-party source's refusal to edit type `0x0d` is that source's limitation. `KeyNotToSet` is commented out in all F75 rows. Per-key reset restores the factory internal record app-side and sends nothing until Save writes the whole layer (`inferred` from the copy pattern and ApplySetting flow).

Index bound (`decompiled`): FillMatrix accepts matrix indices up to `0x8f` (144) while the F75 layer buffer holds `MatrixLen` = 128 entries, so indices 128–143 would overwrite the next layer's buffer. Inert on the F75 (max index 89, plus the wheel at 84). Relatedly, `MatrixLen=128` is the OEM internal capacity (loader default `0x80`); the wire matrix block is 126 entries / 504 bytes (`confirmed`, [oem/device-data.md](oem/device-data.md)). No LED index in the F75 data exceeds 89.
