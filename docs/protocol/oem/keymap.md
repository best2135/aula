# OEM keymap: matrix format, key types, function codes, layers

How the OEM Windows configurator (`OemDrv.exe`, current build) stores,
converts and writes the F75 keymap matrix. Static decompilation only;
nothing was sent to a keyboard.

Evidence labels: `decompiled` (read from `OemDrv.exe`, function address
cited), `data` (read from `KB.ini` / `text.xml` / skin filenames),
`confirmed` (real F75 readback in `research/f75-readback.md`). Existing
docs are [keycodes.md](../keycodes.md) and [wireless.md](../wireless.md);
agreements and disagreements are collected at the end.

## Entry point map

| Address | Role |
|---|---|
| `0x00412390` | Parses `[KEY]` from `KB.ini` |
| `0x00412720` | Parses `[FN1]`, `[FN2]`, `[TAP]` from `KB.ini` |
| `0x00410a70` | Parses `[OPT]`: `MatrixLen`, `FnNotToSet`, `KeyNotToSet`, `LayerMask`, `CRC`, `MaxFnNum` |
| `0x0048c820` | `keyinfo_to_hardware_code` for `CDevG5KB` (vtable slot 33): internal key record → 4 wire bytes |
| `0x0048d2d0` | FillMatrix: converts all layers' internal records into wire buffers |
| `0x0048dbc0` | `CDevG5KB::ApplySetting`: writes dirty layers with `SetMatrix` |
| `0x0048b710` / `0x0048b750` | `CDevG5KB::SetMatrix` / `GetMatrix` (vtable slots 20/21); delegate to the wireless object when present |
| `0x00486830` / `0x00486870` | `CDev3632::SetMatrix` / `GetMatrix` (wireless vtable slots 20/21) |
| `0x004862f0` / `0x004865d0` | `CDev3632::AccessData` (write) / `SendCMD` (read) |
| `0x004265d0` | Internal record → icon name (display path) |
| `0x0041e4d0` | `CKeyDlg` setup: builds the assignable-function lists |
| `0x00425d40` | `CKeyDlg::OnButtonSet`: applies a chosen function to a key |
| `0x004198e0` | Can this key be set? (`FnNotToSet` / `KeyNotToSet`) |
| `0x00486bd0` / `0x0048c4b0` | `ResetDevice` (wireless / wired, vtable slot 32) |

`decompiled`

## Internal record (StKey, 0x10 bytes)

The app does not store wire bytes. It stores one 0x10-byte record per
key per layer. `decompiled`:

| Offset | Field | Meaning |
|---|---|---|
| 0 | dword | Low 24 bits: `Minor` (function code). Byte 3: `Major` (category) |
| 4 | byte | Combo modifier bitmask |
| 5 | byte | Combo `vk1` (Windows virtual-key code) |
| 6 | byte | Combo `vk2` (Windows virtual-key code) |
| 7 | byte | Canonical VK for modifier keys (duplicate of the modifier VK) |
| 8 | dword | `Parameter` (verbatim payload for Major 9 and combo presets) |
| 12 | byte | Matrix (LED) index |
| 13 | byte | Second index copy, written from the last-but-one parsed token |

Major values (`decompiled`, from `0x0048c820` and `0x004265d0`):

| Major | Meaning |
|---|---|
| 0 | Empty (dword 0; skipped by FillMatrix, wire entry stays `00 00 00 00`) |
| 1 | Mouse |
| 2 | Keyboard (single key or combination) |
| 3 | Media codes (converted exactly like Major 4) |
| 4 | Media / consumer |
| 5 | Macro |
| 6 | Command presets and system functions (`adv_*`) |
| 8 | Internal entries: disable, mouse move, light-effect codes |
| 9 | Verbatim `Parameter` dword (factory `KB.ini` FN entries) |

## Wire entry format (4 bytes per matrix index)

`decompiled` (`0x0048c820` returns a dword whose little-endian bytes are
the wire entry), cross-checked entry-for-entry against the factory
readback (`confirmed`).

| Byte 0 (type) | Byte 1 | Byte 2 | Byte 3 | Meaning |
|---|---|---|---|---|
| `0x00` | Modifier bitmask | HID(vk2) | HID(vk1) | Keyboard key or combination |
| `0x01` | Mouse sub-code | — | — | Mouse button / wheel / move (table below) |
| `0x02` | `0x00` | Usage high | Usage low | Media (consumer page, big-endian) |
| `0x03` | Macro mode | Macro count | Buffer ID − 1 | Macro (patched by FillMatrix) |
| `0x05` | See table | — | — | Internal only (Major 6/8 leftovers) |
| `0x06` | `0x00` | `0x00` | `0x07` | Internal only |
| `0x07` | `0x00` | `0x00` | Function code | System function (table below) |
| `0x08` | Group | Sub-code | Direction/code | Lighting function (table below) |
| `0x0d` | `0x00` (Fn) / `0x01` (Fn2) | `0x00` | `0x00` | The Fn key itself |
| `0x10` | `0x00` | `0x00` | `0x02` / `0x04` | Internal only, meaning unresolved |

Modifier bits (byte 1 of type `0x00`): `0x01` Ctrl, `0x02` Shift,
`0x04` Alt, `0x08` Win, `0x10` Right Ctrl, `0x20` Right Shift,
`0x40` Right Alt, `0x80` Right Win. `decompiled` (parser at `0x00412720`
maps VK `0x10/0xa0`→`0x02`, `0x11/0xa2`→`0x01`, `0x12/0xa4`→`0x04`,
`0x5b`→`0x08`, `0x5c`→`0x80`, `0xa1`→`0x20`, `0xa3`→`0x10`,
`0xa5`→`0x40`; converter re-derives the same bits). Agrees with
[keycodes.md](../keycodes.md).

Keyboard byte order: the converter converts vk2 into byte 2 and vk1
into byte 3 (`0x0048c820` calls the VK→HID lookup `0x00475330` first
with the byte at record+6, then with the byte at record+5; verified in
disassembly). So a plain single key is `00 mod 00 usage`, and a preset
combination such as Alt+F4 is `00 04 3d 00`. `decompiled`. Both forms
occur in the factory matrix, as [keycodes.md](../keycodes.md) says.

The VK→HID lookup is a 115-entry pair table at `0x00607290`
(`decompiled`, `0x00475330`). It covers the HID keyboard page plus
entries the existing doc does not list, e.g. VK `0xe2`→HID `0x64` (first
entry), VK `0xc1`→`0x87`, `0xc2`→`0x85`, `0xc3`→`0x89`, `0xd7`→`0x88`,
`0xd8`→`0x32`, `0xda`→`0x8a`, `0xeb`→`0x8b`, `0xc4`→`0x90`,
`0xc5`→`0x91`.

Special keyboard conversions (`decompiled`, `0x0048c820` Major 2):

| Internal | Wire | Meaning |
|---|---|---|
| vk1 = `0xfa`, mods 0 | `0d 00 00 00` | Fn key |
| vk1 = `0xfb`, mods 0 | `0d 01 00 00` | Fn2 key |
| vk1 = `0x40` | `00 00 00 2c` | Space (hardcoded; VK 0x40 is not in the lookup table) |
| vk1 = `0x88`–`0x8f`, `0x99`, `0x9a`, `0x9b` | media entries | 0x88 player, 0x89 play/pause, 0x8a stop, 0x8b prev, 0x8c next, 0x8d vol up, 0x8e vol down, 0x8f mute, 0x99 calculator, 0x9a my computer, 0x9b browser home |
| vk1 = 1..5 | `Parameter` verbatim | Combination preset path (dialog-built) |
| vk1 = 0 (modifier alone) | `00 mod 00 00` | e.g. LShift `00 02 00 00` |

## Mouse entries (type 0x01)

Internal Major 1, Minor code → wire (`decompiled`, `0x0048c820`).
The UI builder (`0x0041e4d0`) offers only the first five.

| Minor | Icon name | Wire | Offered in UI |
|---|---|---|---|
| `0x11` | `ms_left` | `01 01 01 00` | yes |
| `0x12` | `ms_mid` | `01 03 01 00` | yes |
| `0x13` | `ms_right` | `01 02 01 00` | yes |
| `0x14` | `ms_forward` | `01 04 01 00` | yes |
| `0x15` | `ms_backward` | `01 05 01 00` | yes |
| `0x16` | `ms_dbclick` | `01 01 02 00` | no (double click) |
| `0x17` | (empty icon) | `01 01 03 32` | no, meaning unresolved |
| `0x18` | `ms_rdbclick` | — converter returns −1 | icon only; cannot be emitted |
| `0x19` | `ms_su` | `01 08 00 00` | no (scroll up) |
| `0x1a` | `ms_sd` | `01 09 00 00` | no (scroll down) |
| `0x1b` | (none) | `01 07 ff 32` | no, meaning unresolved |
| `0x1c` | (none) | `01 06 ff 32` | no, meaning unresolved |

One behaviour: when a dialog parameter (`param2+0x10 == 1`) is set, the
converter swaps forward/backward (`0x14`↔`0x15`). `decompiled`. The
parameter's identity (layout flag) is unresolved.

Mouse move: internal Major 8 code `0xa4` emits `01 <n> <x> <y>` where
`n` is 1..5 selected by a sub-value `0xf0`..`0xf4` stored at record+10,
and bytes 2–3 are the low 16 bits of `Parameter`. `decompiled`. No icon
exists for it in `0x004265d0`; it is a macro-editor internal entry.

## Media entries (type 0x02)

Internal Major 4 (or 3), Minor code → consumer usage (`decompiled`,
`0x0048c820`). The UI builder offers the 14 marked yes. Wire bytes 2–3
are the usage, big-endian. Agrees with the media table in
[keycodes.md](../keycodes.md).

| Minor | Builder icon | Display icon | Usage | Wire | Offered |
|---|---|---|---|---|---|
| `0x21` | — | `media_player` | `0x183` | `02 00 01 83` | no |
| `0x22` | `media_play` | `media_pause` | `0x0cd` | `02 00 00 cd` | yes |
| `0x23` | `media_stop` | `media_stop` | `0x0b7` | `02 00 00 b7` | yes |
| `0x24` | `media_prev` | `media_prev` | `0x0b6` | `02 00 00 b6` | yes |
| `0x25` | `media_next` | `media_next` | `0x0b5` | `02 00 00 b5` | yes |
| `0x26` | `media_volinc` | `media_volup` | `0x0e9` | `02 00 00 e9` | yes |
| `0x27` | `media_voldec` | `media_voldn` | `0x0ea` | `02 00 00 ea` | yes |
| `0x28` | `media_mute` | `media_mute` | `0x0e2` | `02 00 00 e2` | yes |
| `0x29` | `media_briup` | `media_briup` | `0x06f` | `02 00 00 6f` | yes |
| `0x2a` | `media_bridn` | `media_bridn` | `0x070` | `02 00 00 70` | yes |
| `0x30` | `media_email` | `media_email` | `0x18a` | `02 00 01 8a` | yes |
| `0x31` | `media_cal` | `media_cal` | `0x192` | `02 00 01 92` | yes |
| `0x32` | `media_computer` | `media_explorer` | `0x194` | `02 00 01 94` | yes |
| `0x33` | — | (empty) | `0x221` | `02 00 02 21` | no (search) |
| `0x34` | `media_home` | `media_home` | `0x223` | `02 00 02 23` | yes |
| `0x35` | — | (empty) | `0x224` | `02 00 02 24` | no (browser back) |
| `0x36` | — | (empty) | `0x225` | `02 00 02 25` | no (browser forward) |
| `0x37` | — | (empty) | `0x226` | `02 00 02 26` | no (browser stop) |
| `0x38` | — | (empty) | `0x227` | `02 00 02 27` | no (browser refresh) |
| `0x39` | `media_favor` | `media_favor` | `0x22a` | `02 00 02 2a` | yes |
| `0x5a` | — | `media_task` | — | converter returns −1 | display icon only |

The two icon vocabularies differ: the builder loads
`skins/fun55x55/media_play.png`, `media_volinc.png` etc. (the files
that ship), while the display function `0x004265d0` returns
`media_pause`, `media_volup`, `media_explorer`, `media_task` names
that have no PNG in this skin pack. `decompiled` + `data`.

## Command presets (internal Major 6)

`decompiled` (`0x0048c820`). The UI builder offers the 13 marked yes;
labels are from `Text/en/text.xml` `tc_cmd1..13` (`data`).

| Minor | Builder icon | Label | Wire | Offered |
|---|---|---|---|---|
| `0x43` | `adv_undo` | Undo (Ctrl+Z) | `00 01 1d 00` | yes |
| `0x48` | `adv_save` | Save (Ctrl+S) | `00 01 16 00` | yes |
| `0x51` | `adv_closewindow` | Close window (Alt+F4) | `00 04 3d 00` | yes |
| `0x52` | `adv_lock` | Lock computer (Win+L) | `00 08 0f 00` | yes |
| `0x54` | `adv_run` | Run (Win+R) | `00 08 15 00` | yes |
| `0x55` | `adv_desktop` | Show desktop (Win+D) | `00 08 07 00` | yes |
| `0x56` | `adv_zoomin` | Zoom in (Ctrl+=) | `00 01 2e 00` | yes |
| `0x57` | `adv_zoomout` | Zoom out (Ctrl+−) | `00 01 2d 00` | yes |
| `0x5a` | `adv_task` | Task manager (Ctrl+Alt+Del) | `00 05 4c 00` | yes |
| `0xa2` | `adv_disable` | Disable | `00 00 00 00` | yes |
| `0x61` | `adv_lockwin` | Lock Win | `07 00 00 01` | yes |
| `0x62` | `adv_lockall` | Lock Keyboard | `07 00 00 02` | yes |
| `0x63` | `adv_reset` | Reset | `07 00 00 04` | yes |
| `0x60` | — | — | `07 00 00 00` | no, unresolved |
| `0x64` | — | — | `10 00 00 02` | no, unresolved |
| `0x65` | — | — | `10 00 00 04` | no, unresolved |
| `0x66` | — | — | `05 00 00 07` | no, unresolved |
| `0x67` | — | — | `06 00 00 07` | no, unresolved |
| `0x68` | — | — | `07 00 00 07` | no, unresolved |
| `0x69` | — | — | `08 00 00 07` | no, unresolved |
| `0x6a` | — | — | `09 00 00 07` | no, unresolved |

All nine preset combinations agree with the command-preset table in
[keycodes.md](../keycodes.md). Note the zoom-out label above: the wire
bytes are `00 01 2d 00` (Ctrl+−); the label text reads "Zoom out".

`adv_sleep.png`, `adv_wakeup.png` and `adv_aswd.png` ship in the skin
pack (`data`), but no reference to those names exists in the binary:
not in the builder, not in the display switch, not in the converter.
So this build offers no sleep/wakeup key function. `decompiled`
(bounded search of the three code paths above).

## System functions (type 0x07) and lighting (type 0x08)

Produced by the UI/converter: `07 00 00 01` Lock Win, `07 00 00 02`
Lock Keyboard, `07 00 00 04` Reset (internal codes `0x61`–`0x63`
above). `decompiled`.

The factory F75 matrix additionally uses these type-0x07 codes. They
arrive only as verbatim `Parameter` values from `KB.ini` `[FN1]`
(Major 9); no converter case and no UI icon produces them.
`data` + `confirmed` (each code below was verified in the readback at
the stated LED index):

| Wire | FN1 position (LED index) | Meaning |
|---|---|---|
| `07 00 00 05` | `1` (7) | unresolved |
| `07 00 00 06` | `2` (13) | unresolved |
| `07 00 00 07` | `3` (19) | unresolved |
| `07 00 00 08` | `` ` `` (1) | unresolved |
| `07 00 00 0a` | `G` (33) | unresolved |
| `07 00 00 11` | `B` (34) | unresolved |
| `07 00 00 18` | `W` (14) | Windows mode (`tc_tap_tips`: "press FN+W to switch the keyboard to Windows mode") |
| `07 00 00 19` | `Q` (8) | unresolved |
| `07 00 00 1a` | `E` (20) | unresolved |
| `07 00 00 1d` | wheel position (84, normal layer) | unresolved here; see the knob sub-task |

Type 0x08 (lighting): `08 00 00 00` is produced by internal Major 8
code `0xae` (`decompiled`); [keycodes.md](../keycodes.md) names it
"Next light effect". Factory FN1 entries (verified against the
readback):

| Wire | FN1 position (LED index) | Meaning |
|---|---|---|
| `08 00 00 00` | `\` (80) | Next light effect (third-party name) |
| `08 00 00 01` | LShift (4) | unresolved; previous effect by symmetry with the above is inferred only |
| `08 02 00 00` | Tab (2) | unresolved |
| `08 03 01 00` | Up (82), F6 (42) | LED brightness up (third-party) |
| `08 03 02 00` | Down (83), F5 (36) | LED brightness down (third-party) |
| `08 04 01 00` | Right (89) | Effect speed up (third-party) |
| `08 04 02 00` | Left (77) | Effect speed down (third-party) |

The key-assignment dialog builder offers no type-0x08 function; these
codes exist only as factory entries and the one converter case above.
`decompiled`.

Internal Major 8 leftovers (`decompiled`, `0x0048c820`): code `0xa6`
emits type `0x05` with byte 3 = `Parameter−1`; `0xa8`→`05 01 00 00`,
`0xa9`→`05 02 00 00`, `0xaa`→`05 04 00 00`, `0xab`→`0e 00 00 00`,
`0xad`→`Parameter` verbatim, `0xa2`/`0xa7`→disabled. No UI icon maps
any of these except `0xa2` ("disable"). Meanings unresolved.

## Macro entries (type 0x03), keymap side only

Internal Major 5 converts to `03 <mode> <count> 00`, then FillMatrix
patches byte 3 with (macro buffer ID − 1). `decompiled` (`0x0048c820`,
`0x0048d2d0`). Mode comes from the macro record: stored value 0→1,
1→2, 2→4; count is the macro's loop count for mode 1, else 1. The full
macro format is the macros sub-task's subject.

## Layers

The parser allocates four 0x900-byte record arrays (144 records each):
normal, FN1, FN2, TAP. `decompiled` (`0x00410a70` calls `0x00412720`
three times with section names `FN1`, `FN2`, `TAP` at device offsets
`0x900`, `0x1200`, `0x1b00`; UI labels `tc_kb6` FN1, `tc_kb7` FN2,
`tc_kb8` Tap in `data`).

Layer selection on the wire is the layer index as sub-mode:
wireless byte 4 high nibble (`0x004862f0` shifts the layer left 4),
wired byte 2 (`0x0048b710`/`0x0048b750`). `decompiled`. So layer 0 is
normal, 1 is FN1, 2 is FN2, 3 would be TAP.

FillMatrix (`0x0048d2d0`) converts layers 0..3, skipping any layer
whose bit is set in the device `LayerMask` (OPT key, default 0).
ApplySetting (`0x0048dbc0`) writes a layer only if its dirty bit is
set and its `LayerMask` bit is clear. `decompiled`.

For the F75, `KB.ini` defines only `[FN1]`; there are no `[FN2]` or
`[TAP]` sections and no `LayerMask` line (`data`). Those arrays stay
zeroed. Whether the F75 UI shows FN2/Tap tabs is not established from
the decompile; the labels exist in the string table. In practice the
F75 writes layers 0 and 1.

## How the app writes the matrix

Whole layers, never single entries. `decompiled`:

1. `CKeyDlg::OnButtonSet` (`0x00425d40`) writes the new internal record
   into the working array for the current layer and sets that layer's
   dirty bit. Assigning a function whose internal form is the Fn key
   (VK `0xfa`/`0xfb`) writes it into layers 0, 1 and 2 and sets dirty
   bits 0–2 (`7`). Assigning over a key that currently is Fn first
   restores that position from the factory records in layers 0–2.
2. Save calls `CDevG5KB::ApplySetting` (`0x0048dbc0`), which runs
   FillMatrix (`0x0048d2d0`): for each of the 144 records per layer it
   calls the converter (vtable slot 33) and stores the dword at
   `buffer[matrix_index]`. A record with dword 0 is skipped (buffer is
   zeroed first, so it reads back disabled). A converter result of −1
   or a matrix index above `0x8f` aborts the whole save with the
   "Invaild keycode" log. After conversion, macro entries get their
   buffer-ID patch.
3. For each dirty, unmasked layer it calls `SetMatrix(layer, buffer,
   MatrixLen*4)` (vtable slot 20) and sleeps 50 ms. `MatrixLen` is
   `128` in the F75 `KB.ini` (`data`), so each layer buffer is 512
   bytes. If the device `CRC` flag is set (F75: `CRC=1`), FillMatrix
   writes dword `0xa55a0000` at the last entry (bytes 508–511:
   `00 00 5a a5`). `decompiled` + `data`.

Wireless transport (`CDev3632::SetMatrix` `0x00486830` →
`CDev3632::AccessData` `0x004862f0`): command `0x01`, sub-mode = layer,
payload cut into 14-byte packets (37 packets for 512 bytes; the last
carries 8). Each packet is acknowledged (reply matched on command and
packet index, up to 5 tries per packet). `decompiled`. GetMatrix is
command `0x41`, sub-mode = layer (`0x00486870` → `0x004865d0`: one
request packet, then collect reply packets until the advertised total
is complete).

Wired transport (`CDevG5KB::SetMatrix` `0x0048b710`, `GetMatrix`
`0x0048b750`): command `0x03` write / `0x83` read in the 520-byte
feature report (byte 1), layer in byte 2, 512-byte payload chunks,
3 retries. When a wireless object is attached, both delegate to it
instead. `decompiled`.

## FnNotToSet and KeyNotToSet

`decompiled` (`0x00410a70` parses both; `0x004198e0` is the gate):

- `FnNotToSet` (OPT integer, default 1 when absent). When non-zero,
  `CanSet` refuses any key whose stored VK is `0xfa` (Fn) or `0xfb`
  (Fn2). The F75 rows set `FnNotToSet=0`, so on the F75 the Fn key
  position **can** be remapped by the OEM UI. `data` + `decompiled`.
- `KeyNotToSet` (OPT list, up to 20 bytes; commented out in all three
  F75 rows). When present, `CanSet` refuses keys whose sequential
  index (the dialog's per-key array index, copied from the `[KEY]`
  parse in `0x004674f0`) appears in the list. First entry −1 (0xff)
  means no restriction. `decompiled`.

## Restore default

Two different operations:

1. Per-key reset (UI strings `tc_kb13` "Reset Key", `tc_kb5`/`tc_kb9`
   "Default", `data`): the factory internal records parsed from
   `KB.ini` stay in the device struct; assigning over an Fn key copies
   the factory record for that position back into the working arrays
   (`0x00425d40`). The reset button itself was not isolated in the
   decompile; that it copies the factory record and sets the layer
   dirty bit, with nothing sent until Save writes the whole layer, is
   inferred from the copy pattern and the ApplySetting flow.
   `inferred`.
2. Whole-device factory settings (UI strings `tc_msg21` "Restore the
   device to the factory settings", confirmation `tc_msg17`, `data`):
   `ResetDevice` (vtable slot 32). Wireless: command `0x06`, sub-mode
   0, one payload byte, and the reply wait is skipped for this command
   (`0x00486bd0`; the skip is in `0x004862f0`). Wired: command `0x11`,
   one byte (`0x0048c4b0`). The payload byte's value is supplied by the
   caller through the vtable; it was not resolved. `decompiled`.

The assignable "Reset" function (`07 00 00 04`, above) is separate:
it is a firmware-side function bound to a key, not this host command.

## Worked examples

Factory `KB.ini` → internal record → wire entry. All checked against
the real readback (`confirmed`).

| Source | Internal | Wire | Verified at |
|---|---|---|---|
| `[KEY]` K1 Esc: VK `0x1b` | Major 2, vk1 `0x1b` | `00 00 00 29` | LED 0, normal layer |
| `[KEY]` K58 LShift: VK `0xa0` | Major 2, mods `0x02` | `00 02 00 00` | LED 4, normal layer |
| `[KEY]` K76 Fn: VK `0xfa` | Major 2, vk1 `0xfa` | `0d 00 00 00` | LED 53, both layers |
| `[KEY]` K81 Wheel: `09,01,0700001d` | Major 9, Parameter `0x0700001d` | `07 00 00 1d` | LED 84, normal layer |
| `[FN1]` K2 (F1): `09,01,02000223` | Major 9 verbatim, byte-swapped | `02 00 02 23` browser home | LED 12, FN layer |
| `[FN1]` K14 (End): `02,24,00` | Major 2, VK_HOME | `00 00 00 4a` | LED 88, FN layer |
| `[FN1]` K72 (LWin): `09,01,07000001` | Major 9 verbatim | `07 00 00 01` Lock Win | LED 11, FN layer |
| `[FN1]` K78 (Down): `09,01,08030200` | Major 9 verbatim | `08 03 02 00` brightness down | LED 83, FN layer |

All 35 `[FN1]` entries in `Dev/kb/1/KB.ini` reproduce the readback FN
layer exactly: the 30 Major-9 entries byte-for-byte, and the 5
Major-2 VK entries (K14 Home, K29 Insert, K37 PrintScreen, K38
ScrollLock, K39 Pause) through the VK→HID table. `data` + `confirmed`.

## KB.ini parsing summary

`decompiled`:

- `[KEY]` (`0x00412390`): up to 144 lines `K1..K144`, each
  `x1,y1,x2,y2, type, code, extra, led_index` (first four decimal, rest
  hex). Coords go to a separate array (device +0x2400). Type `0x02`
  takes the modifier/VK path; any other type stores
  `type<<24 | code` and, for type `0x09`, the extra dword verbatim.
  Entries whose led_index (or the following byte) is ≥ `0x90` are
  rejected with a warning.
- `[FN1]`/`[FN2]`/`[TAP]` (`0x00412720`): up to 3 hex tokens per line.
  Token 1 = `0x02`: VK form (token 2 = VK, token 3 = extra/modifier
  slot), with the modifier canonicalisation table above. Any other
  token 1: dword0 = `token1<<24 | token2`; token 3 is stored at
  record+8 only when token 1 = `0x09`. F75 FN1 lines are therefore
  either `02,<VK>,00` or `09,01,<wire dword>`.
- `[OPT]` (`0x00410a70`): `MatrixLen` (default `0x80`, byte),
  `MaxFnNum` (default `0x30`), `LayerMask` (default 0), `CRC`
  (default 1), `FnNotToSet` (default 1), `KeyNotToSet` (up to 20
  values, −1-filled), `WheelMode`, `KnobIndex`.

Correction to the inventory: [inventory.md](../../../research/oem-software/inventory.md)
§4.1 attributes the `[KEY]` parse to `0x00412720`. `[KEY]` is parsed
by `0x00412390`; `0x00412720` handles only `FN1`/`FN2`/`TAP`.

## Contradictions with existing docs

1. **Matrix size.** [keycodes.md](../keycodes.md) and
   [wireless.md](../wireless.md) say 126 entries / 504 bytes per layer.
   The OEM uses `MatrixLen=128` → 512-byte buffers, and with `CRC=1`
   writes a `00 00 5a a5` footer at bytes 508–511 (would be 37
   wireless packets, last carrying 8 bytes). The readback get returned
   504 bytes (36 packets). Entries 126–127 are therefore outside the
   observed device reply; whether the device stores or ignores the
   OEM's extra 8 bytes is unresolved. `decompiled` vs `confirmed`.
2. **Fn key editability.** [wireless.md](../wireless.md) says the
   source refuses to edit the Fn entry. That is the third-party
   source. The OEM F75 row sets `FnNotToSet=0`, and the OEM gate
   (`0x004198e0`) then allows remapping the Fn position; a new Fn
   assignment propagates to layers 0–2 (`0x00425d40`). `data` +
   `decompiled` vs `third-party`.
3. **Layers beyond FN1.** [wireless.md](../wireless.md) documents
   sub-modes 0 and 1 and says other blocks use sub-mode 0. The OEM
   parser, FillMatrix and ApplySetting all handle layers 0..3
   (FN2, TAP), gated by `LayerMask` and dirty bits. The F75 defines
   no FN2/TAP data. `decompiled`.
4. **Type 0x07 codes.** [keycodes.md](../keycodes.md) lists only
   `01`, `02`, `04`, `18`. The factory FN layer also uses `05`, `06`,
   `07`, `08`, `0a`, `11`, `19`, `1a`, `1d` (table above). Only `18`
   (Windows mode) is named anywhere in the OEM strings; the rest have
   no converter case or icon. `data` + `confirmed`.
5. **Type 0x08 codes.** [keycodes.md](../keycodes.md) lists groups
   `00`, `03`, `04`. The factory layer also uses `08 00 00 01` and
   `08 02 00 00`, neither named in the OEM converter or UI builder.
   `data` + `confirmed`.
6. **Mouse double-click and scroll.** Present in the converter
   (`0x16`, `0x19`, `0x1a`) and in [keycodes.md](../keycodes.md), but
   the OEM dialog builder offers only the five button functions. The
   `ms_rdbclick` icon exists in the display switch while the converter
   returns −1 for its code `0x18`, so it cannot be produced.
   `decompiled`.
7. **Media coverage.** The converter emits player (`0x21`), search
   (`0x33`) and browser back/forward/stop/refresh (`0x35`–`0x38`)
   usages that [keycodes.md](../keycodes.md) lists, but the dialog
   builder offers none of them; its 14 media functions are the marked
   rows above. `decompiled`.
8. **Sleep/wakeup functions.** `adv_sleep.png`, `adv_wakeup.png`,
   `adv_aswd.png` ship in the skin pack, but this build has no code
   path offering them as key functions. `data` + `decompiled`
   (bounded search).
9. **Wired matrix commands.** Not in [wireless.md](../wireless.md)
   (dongle side only): wired SetMatrix is command `0x03`, GetMatrix
   is `0x83` (the unnamed `0x83` wrapper in the inventory §4.3 is
   GetMatrix, `0x0048b750`). `decompiled`.
10. **Reset command.** Wireless command `0x06` does not appear in
    [wireless.md](../wireless.md); the OEM uses it for `ResetDevice`
    with a 1-byte payload and no reply wait. Wired equivalent is
    command `0x11`. `decompiled`.
11. **Inventory §4.1** attributes the `[KEY]` parse to `0x00412720`;
    it is `0x00412390`. `decompiled`.
12. **Index bound.** FillMatrix accepts matrix indices up to `0x8f`
    (144) while the F75 layer buffer holds `MatrixLen` = 128 entries.
    Indices 128–143 would overwrite the next layer's buffer. Inert on
    the F75 (max index 89 plus the wheel at 84). `decompiled`.

## Unresolved

- Meanings of type-0x07 factory codes `05`, `06`, `07`, `08`, `0a`,
  `11`, `19`, `1a`, `1d`; type-0x08 `08 02 00 00`; internal codes
  Major 6 `0x60`, `0x64`–`0x6a`; Major 8 `0xa4` sub-values, `0xa6`,
  `0xa8`–`0xab`; mouse minors `0x17`, `0x1b`, `0x1c`.
- Whether the device stores the OEM's 512th-byte footer (see
  Contradiction 1) and what entries 126/127 do on the device.
- The `ResetDevice` payload byte value, and the forward/backward swap
  parameter in the mouse converter.
- Whether the F75 UI exposes FN2/TAP layer tabs.
- The other converter instance (`0x00488370`, vtable `0x60e804`, a
  different device class with stub matrix slots) emits a different
  hardware encoding (media type `0x04`, mouse type `0x07`, keyboard
  type `0x00` with modifiers in byte 2). It is not the F75 path:
  `CDevG5KB` slot 33 is `0x0048c820`. Recorded here only so the two
  converters are not confused.
