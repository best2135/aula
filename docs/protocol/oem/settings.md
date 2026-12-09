# OEM device settings: the 128-byte LED/config block

Evidence labels: `decompiled` (read from `OemDrv.exe`, function address
cited), `data` (read from `KB.ini` / `Cfg.ini` / `text.xml`), `confirmed`
(real F75 readback in `research/f75-readback.md`), `related` (read in
another project, see `research/related-protocols.md`). No command was
sent to a keyboard for this page.

## How the block is saved and loaded

- Save path `decompiled`: `CDevG5KB::ApplySetting` at `0x0048dbc0`,
  flag bit `0x02`. It reads the block first (vtable slot `+0x64`), then
  checks bytes `0x7e`/`0x7f` for `5a a5`, retrying up to 5 times with
  100 ms pauses ("Get wrong led profile data"). It then rebuilds the
  block in place with the builder at `0x0048d810`, logs `Cfg(Save)`,
  and writes it back (vtable slot `+0x60`, length `0x80`).
- The builder overwrites only the fields named below. Every other byte
  is preserved from the block that was read. The app is therefore a
  read-modify-write client for this block `decompiled`.
- When a wireless object is present, the wired accessors delegate to
  it (`this+0x23c`, vtable slots from `+0x54` on) `decompiled` (see
  `research/oem-software/inventory.md` §4.2). The wireless object has
  its own builder at `0x00488fa0` for a different device family; its
  offsets do not match this block and are not used here.
- Transport: dongle write `0x04` / read `0x44`, wired write `0x04` /
  read `0x84`, 128 bytes `related`; the same block layout is read back
  from a real F75 over the dongle `confirmed`.

## Byte map

Offsets are decimal-hex pairs. "Real" is the block read from the F75
in `research/f75-readback.md` over the dongle `confirmed`.

| Offset | Real | Builder (`0x0048d810`) | Meaning |
|---|---|---|---|
| `0x00` | `00` | preserved | Not named by the builder. |
| `0x01` | `03` | preserved | `related` claims polling rate here (code 3 = 1000 Hz in a sibling BY model). No write found in the OEM builder; see §Polling. |
| `0x02` | `03` | preserved | Not named by the builder. A sibling claims a latency/top-speed switch here `related`; unverified for the F75. |
| `0x03` | `02` | written if `ShowDebounce != 0` | Debounce value byte, from the settings object field at `+0x3340` (§Debounce) `decompiled`. |
| `0x04`–`0x05` | `00 00` | preserved | Not named. |
| `0x06`–`0x07` | `04 04` | preserved | Not named. |
| `0x08` | `07` | preserved | Not named. |
| `0x09` | `00` | written | Custom flag: 1 when the current effect equals the device's self-define effect, else 0 `decompiled`. |
| `0x0a` | `0f` | written | Effect number, looked up in the device effect table (`var+0x301e`, stride 40 bytes per entry) by the current effect index `decompiled`. Effect numbering itself is covered in `wireless.md`. |
| `0x0b` | `20` | written | `StartGp` KB.ini value (default 32) plus the settings byte after the effect index `decompiled`. Neither F75 row sets `StartGp` `data`, so the saved value is the default 32 plus that byte. |
| `0x0c` | `01` | preserved | Not named. |
| `0x0d` | `00` | preserved | Not named. |
| `0x0e` | `01` | preserved | Not named. |
| `0x0f` | `00` | preserved | `related` claims Windows-key lock here. The OEM builder does not write it; see §Win lock and OS mode. |
| `0x10`–`0x11` | `00 00` | preserved | Not named. |
| `0x12` | `01` | written only under the side-LED gate | Side-light field 1 of 4 (see below) `decompiled`. |
| `0x13` | `00` | written only under the side-LED gate | Side-light colour slot `decompiled`. |
| `0x14` | `02` | written only under the side-LED gate | Side-light brightness byte `decompiled`. |
| `0x15` | `01` | written only under the side-LED gate | Side-light speed byte `decompiled`. |
| `0x16` | `00` | written | Value byte of the check+combo settings pair (settings fields `+0x3334`/`+0x3338`): the field value if the enable flag is 0, else 0 `decompiled`. Its UI label was not resolved from disassembly (§Which settings are shown). |
| `0x17` | `ff` | written only if `ShowAutoDetect == 1` | Inverted checkbox byte (settings field `+0x3342`): 1 when that field's low byte is 0, else 0 `decompiled`. The F75 rows do not set `ShowAutoDetect`, so the byte is preserved; `ff` reads as "unset" `inferred`. |
| `0x18` | `02` | written | Sleep timer hardware value (§Sleep) `decompiled`. |
| `0x19` | `00` | preserved | Not named. |
| `0x1a` | `01` | written only if `WheelMode != 0` | Wheel/knob mode byte (§Knob) `decompiled`. F75 rows do not set `WheelMode`; the byte is preserved. |
| `0x1b` | `00` | preserved, except by `CfgVal` | `related` claims OS mode here (0 Win, 1 Android, 2 Mac). The builder writes this offset only through the one-byte `CfgVal` poke (§CfgVal), which is commented out in all F75 rows `data`. |
| `0x1c` | `01` | preserved | Not named. |
| `0x1d` | `00` | preserved | Not named. |
| `0x1e` | `03` | preserved | Not named. |
| `0x1f` | `01` | preserved | Not named. |
| `0x20`–`0x31` | all `00` | preserved | Not named by this builder. |
| `0x32` | `00` | written only under the side-LED gate (first branch) | Second side-light block, field 1 `decompiled`. |
| `0x33` | `00` | written only under the side-LED gate (first branch) | Second side-light block, field 2 `decompiled`. |
| `0x34` | `00` | written only under the side-LED gate (first branch) | Second side-light block, field 3 `decompiled`. |
| `0x35` | `00` | written only under the side-LED gate (first branch) | Second side-light block, field 4 `decompiled`. |
| `0x36`–`0x37` | `00 00` | preserved | Not named. |
| `0x38`–`0x39` | `ff ff` | written | Constant `ff ff` separator written immediately before the effect slots `decompiled`. |
| `0x3a`–`0x73` | slot pairs, table below | written for the first `count` pairs | Effect slots, 2 bytes per visible effect (§Effect slots) `decompiled`. |
| `0x74`–`0x7d` | `04 09` then `04` ×8 | preserved | Pairs past the written count keep their read-back values. In the real block the pair at `0x74` is `04 09` and `0x76`–`0x7d` are all `04`. |
| `0x7e`–`0x7f` | `5a a5` | checked on load, not written by the builder | Footer magic. A block without it is rejected and re-read `decompiled`. |

The side-LED gate is the device flag `ShowSideLED` (byte, default 0)
`decompiled` (builder `0x0048d9a9`). No F75 row sets it `data`, so
`0x12`–`0x15` and `0x32`–`0x35` are preserved for the F75. When the
gate is on, the builder writes one block or the other depending on a
side-light mode value, and logs `SideLED: mode=%d, nLight=%d,
nSpeed=%d, nColor=%d` `decompiled` (`0x0048db29`).

### Effect slots

Slots start at `0x3a`, two bytes per entry, brightness first:
byte 0 is the brightness hardware value, byte 1 packs
`(speed hardware << 4) | colour index`. Colour index is masked to
the low nibble; when the effect entry's random-colour flag is set,
the colour nibble comes from the `RandomVal` device field (KB.ini
default 7) instead of the entry `decompiled` (`0x0048d880` loop).
Brightness and speed go through the `LightHW`/`SpeedHW` tables, so
the stored bytes are hardware values, not UI slider positions
`decompiled`.

Written count: the builder writes one pair per entry in the runtime
effect list (device byte at `var+0x2fdd`, counted when the LED dialog
is built from the entries not masked out by `LedMask`) `decompiled`.
For the F75 (`LedMask=0x22120`) `data` that count was not pinned down
from disassembly; pairs past it are preserved, which is how the real
block keeps pairs beyond the 19 named slots in `wireless.md`.

Real slot pairs (`confirmed`):

| Slot | Offsets | Bytes | Brightness | Speed | Colour |
|---|---|---|---|---|---|
| 0 | `0x3a` | `09 35` | 9 | 3 | 5 |
| 1 | `0x3c` | `04 37` | 4 | 3 | 7 |
| 2 | `0x3e` | `05 37` | 5 | 3 | 7 |
| 3 | `0x40` | `08 37` | 8 | 3 | 7 |
| 4 | `0x42` | `09 37` | 9 | 3 | 7 |
| 5 | `0x44` | `00 37` | 0 | 3 | 7 |
| 6 | `0x46` | `08 37` | 8 | 3 | 7 |
| 7 | `0x48` | `09 37` | 9 | 3 | 7 |
| 8 | `0x4a` | `09 37` | 9 | 3 | 7 |
| 9 | `0x4c` | `09 37` | 9 | 3 | 7 |
| 10 | `0x4e` | `08 35` | 8 | 3 | 5 |
| 11 | `0x50` | `06 37` | 6 | 3 | 7 |
| 12 | `0x52` | `09 37` | 9 | 3 | 7 |
| 13 | `0x54` | `09 37` | 9 | 3 | 7 |
| 14 | `0x56` | `02 37` | 2 | 3 | 7 |
| 15 | `0x58` | `02 37` | 2 | 3 | 7 |
| 16 | `0x5a` | `04 37` | 4 | 3 | 7 |
| 17 | `0x5c` | `09 37` | 9 | 3 | 7 |
| 18 | `0x5e` | `09 37` | 9 | 3 | 7 |
| 19 | `0x60` | `09 37` | 9 | 3 | 7 |
| 20–21 | `0x62` | `07 47` ×2 | 7 | 4 | 7 |
| 22–28 | `0x66` | `07 44` ×7 | 7 | 4 | 4 |

Slot 14 is the active effect (mode 15): brightness 2, speed 3,
colour 7 `confirmed`, matching `wireless.md`.

## Sleep

- UI strings: `tc_msg49` "Sleep", `tc_msg34` "In wireless mode,
  keyboard will go into sleep after idle for a specified time"
  `data`.
- Parser `decompiled` (`0x00410a70`): `SleepUI`/`SleepHW` are parsed
  as parallel integer lists into the device struct (count, then the
  two arrays). Unequal lengths produce the warning
  `SleepUI!=SleepHW` and the hardware list is ignored for pairing.
- F75 rows (`1` and `F75KR`) `data`:
  `SleepUI=60,90,120,180,240,300,600,900,1200`,
  `SleepHW=2,3,4,6,8,10,20,30,40`. So hardware value = seconds/30
  for every offered F75 entry.
- The wired row has no sleep lists `data`. The parser then installs
  defaults: UI `30,60,90,120,180,240,300,600,900,1200` with hardware
  values computed as UI/30 (`1,2,3,4,6,8,10,20,30,40`) `decompiled`
  (`0x00410dde`).
- Save `decompiled` (builder `0x0048d90f`): if the settings off-flag
  word (`+0x333c`) is non-zero, byte `0x18` is 0. Otherwise byte
  `0x18` is `SleepHW[index]`, index from settings word `+0x333e`.
  So hardware 0 means sleep off. The dialog shows the off state as
  an unchecked box (`+0x333c == 0` is checked) `decompiled`
  (`0x0045e599`).
- The dialog label for each entry is `SleepUI[index]` seconds,
  displayed as minutes and seconds `decompiled` (`0x0045e617`:
  minutes = seconds/60, remainder = seconds%60). All F75 entries
  are whole minutes, so the display is "1:00" … "20:00" style text
  `inferred` from that formatting path.
- `SleepTime` (300 in all F75 rows `data`, parser default 120
  `decompiled`) is parsed into the device struct but no use of it
  was found in the builder or the settings dialog code searched.
- Real block: byte `0x18` = `02`, i.e. 60 s selected, sleep on
  `confirmed`.

| UI seconds | 60 | 90 | 120 | 180 | 240 | 300 | 600 | 900 | 1200 |
|---|---|---|---|---|---|---|---|---|---|
| Hardware | 2 | 3 | 4 | 6 | 8 | 10 | 20 | 30 | 40 |

Off is not an entry in either list; off is hardware 0 via the
checkbox. Hardware 1 (30 s) exists only in the parser default list
used when a device row has no sleep lists.

## Debounce

- UI strings: keyboard `tc_msg54` "Debounce" and `tc_msg55` "Stage";
  mouse `tc_ms23` "Debounce" is a different string set `data`.
- Gate: `ShowDebounce` KB.ini key, parsed as a full dword (default
  0) `decompiled` (`0x00411418`, stored at `0x00411430`). All three
  F75 rows set `0x04000101` `data`. The builder and the row builder
  only test it for zero (`0x0048d8d1`, `0x004043db`); no bit inside
  the value is tested in the code searched, so the byte breakdown
  of `0x04000101` is not decoded by this app version.
- Save `decompiled` (builder `0x0048d8da`): if the gate is non-zero,
  byte `0x03` gets the low byte of settings field `+0x3340`. There
  is no hardware-value table lookup for this byte in the builder.
- Dialog `decompiled` (`0x0045e6a0` refresh, `0x0045e80d` collect):
  a combo whose items come from a word array on the control; the
  collected value is stored as a word at `+0x3340`. The refresh
  displays `value + 1` with a unit string (`%d %s` format), so the
  stored byte is a zero-based stage index and the UI shows stage+1
  (the unit global at `0x657c00` was not resolved to a `tc_msg38`
  "ms" string from disassembly alone).
- `Debounce`/`DebounceUI`/`DebounceHW` KB.ini keys exist only in
  the mouse parser (`0x0040f5a9`–`0x0040f64d`, `[DR]` section,
  device struct for mice), gated by a `Debounce` count > 0 there.
  No F75 keyboard row contains them `data`. So for the F75 there is
  no UI/HW list: debounce is an index the firmware interprets.
- Real block: byte `0x03` = `02`, displayed stage 3 by the rule
  above `inferred` from the refresh code.

## Polling rate

- UI strings `tc_ms13` "Polling Rate" and `tc_ms6` "Switch Polling
  Rate" belong to the mouse string set (`tc_ms*`) `data`.
- The keyboard parser (`0x00410a70`) has no polling list, count or
  gate key, and the settings row builder (`0x004041d0`) adds no
  polling row for keyboards `decompiled` (rows are listed in
  §Which settings are shown).
- The mouse parser's `RATE` list (`0x0040f456`, defaults
  293/592/1280/4096) sits next to DPI settings and is a mouse
  device list, not an F75 keyboard setting `decompiled`.
- The builder does not write byte `0x01`. The `related` claim that
  byte 1 is a polling-rate code (from a sibling BY model, code
  3 = 1000 Hz) is therefore unconfirmed for the F75. Real byte
  `0x01` = `03` is preserved from firmware `confirmed` value,
  `related` meaning.
- Conclusion: polling rate does not exist as an F75 setting in the
  OEM app. Do not write byte 1 to change it.

## Win lock, OS mode, Mac layout

- Win lock: `tc_cmd11` "Lock Win" is an assignable key function,
  with icon `adv_lockwin.png` `data`. That is a keymap command, not
  a config byte. No write to byte `0x0f` exists in the builder
  `decompiled`; the `related` Win-lock@15 claim stays unverified
  for the F75. Real byte `0x0f` = `00`.
- OS mode: `tc_tap_tips` tells the user to press FN+W to switch the
  keyboard to Windows mode `data`, which points at a keyboard-side
  mode switch rather than a host-written config byte. The builder
  does not write byte `0x1b` except through `CfgVal` (below). The
  `related` OS@27 values (0 Win, 1 Android, 2 Mac) are not
  confirmed by the OEM code searched.
- `MacLayout=1` in `Cfg.ini` `data` is parsed by the app-config
  loader (`0x0040e51d`) into the global at `0x644138` `decompiled`.
  That global is tested in UI/keymap code (for example `0x0041fb47`,
  `0x0043b3fe`, `0x0045567e`), not in the config builder. It changes
  how the app presents keys; it is not written to the keyboard
  block by any code path found.

## Knob / wheel mode

- Parser `decompiled` (`0x00410a70`): `WheelMode` is an integer
  (default 0); `KnobIndex` is a byte list of up to 4 entries
  (`0x0041163c`). No F75 row sets either key `data`.
- Builder `decompiled` (`0x0048d92e`–`0x0048d9a6`): only when
  `WheelMode != 0`, byte `0x1a` is written. The value is
  `WheelMode` when a `KnobIndex` entry matches a key record of
  type 2 in the settings object, else 0; the result is logged as
  `nWheelMode=%d`. The F75 therefore preserves byte `0x1a`.
- Real byte `0x1a` = `01` `confirmed`. The `related` reading
  (0 = media, 1 = lighting) fits this offset but the value table
  itself was not read from the OEM app.
- The wheel key itself is key record `K81` (type `0x09`) in
  `KB.ini` `data`; how the knob reports turns is a keymap/input
  question, not a settings byte.

## CfgVal: the one-byte poke

- Parser: `CfgVal` KB.ini key parsed as a dword, default 0
  `decompiled` (`0x00411316`, stored at `0x00411335`).
- Builder `decompiled` (`0x0048db41`): when `CfgVal != 0`, the
  builder writes one config byte: index = low byte of `CfgVal`,
  value = second byte, logged as `Cfg[%d] = 0x%x`. Only one byte
  is written; there is no loop.
- All three F75 rows comment the key out: `;CfgVal=0x001b` `data`.
  If enabled as written, it would poke byte `0x1b` (the `related`
  OS-mode offset) to 0 on every save. As shipped, it does nothing.

## Which settings are shown, per device

The settings page rows are built by `0x004041d0` `decompiled`.
Each row is (id, label global, height); ids 9 and 10 are identified
by their gates and by the layout cases at `0x0045d30b` (case 9:
sleep controls at dialog `+0x36d0`) and `0x0045d3e6` (case 10:
debounce control at dialog `+0x4f00`).

| Row id | Gate (`decompiled`) | F75 tri-mode / KR | F75 wired row |
|---|---|---|---|
| 1 | unconditional | shown | shown |
| a second-device row ("id 2" slot) | global word `0x644ac0 != 0` | device dependent | device dependent |
| 3 | unconditional | shown | shown |
| 4 | unconditional | shown | shown |
| 7 | device type word == 1 and `LayerMask` bit 3 clear | LayerMask absent = 0, so shown if type is 1 | same data default |
| 9 (Sleep) | device words at `+4` and `+6` non-zero, and `ShowSleep != 0` | `ShowSleep` absent, parser default 1 `decompiled`, so shown when the device words are set | same default; lists fall back to parser defaults (§Sleep) |
| 10 (Debounce) | `ShowDebounce` dword != 0 | `0x04000101`, shown `data` | same value, shown `data` |
| 11 (checkbox → byte `0x17`) | `ShowAutoDetect` byte != 0 | absent = 0, hidden `data` | absent = 0, hidden `data` |
| 12 | inside the row-11 block, device type word == 0 | hidden with row 11 | hidden with row 11 |
| 5 | unconditional | shown | shown |
| 6 | globals `0x644140` / `0x6441e0` non-zero | app-global dependent | app-global dependent |

Layout cases in `0x0045cd31` also gate the battery display (case 2)
on device type word == 2 and `ShowPower != 0`. `ShowPower=0` in all
F75 rows `data`, so the battery row is never drawn for the F75,
even though the dongle status read returns a level. Whether the
battery value is read at all on this device is sub-task 6's
question; the settings UI does not show it.

Row 7 is the check+combo pair whose value lands in byte `0x16`
(layout case 7 at `0x0045d226`, collect at `0x0045e7b2`). Its label
global (`0x657cb0`) was not resolved to a `tc_msg*` key from
disassembly, and no polling label exists in the keyboard string
set, so row 7 is documented by its gate and its byte, not by a
name. Candidates in the text table (Profile/Stage, `tc_msg26` /
`tc_msg55`) are guesses and are not asserted here.

Defaults that matter for the F75 (`decompiled`, parser `0x00410a70`):
`ShowSleep` 1, `ShowPower` 0, `ShowDebounce` 0 (overridden by the
rows), `ShowAutoDetect` 0, `ShowSideLED` 0, `WheelMode` 0,
`CfgVal` 0, `SleepTime` 120 (overridden by the rows' 300), layer
mask 0. `ShowEffect` defaults to `0xffffff` (shown).

## DANGER factory reset

**DANGER — describe only. Never send either command below.**

UI: `tc_msg21` "Restore the device to the factory settings",
`tc_msg50`/`tc_restore` "Reset" `data`. The confirm-and-reset flow
itself was not traced to a button handler in this pass.

- Wireless (dongle), `decompiled`: `CDev3632` reset at
  `0x00486bd0` calls the wireless AccessData (`0x004862f0`) with
  command `0x06`, sub 0, a 1-byte payload taken from the caller's
  argument slot, length 1. AccessData skips the reply wait for
  command `0x06` (inventory §4.4), so there is no acknowledgement.
  The payload byte value comes from the caller through vtable
  slot `+0x80`; no caller passing a fixed value was found in the
  app code searched, so the byte is documented as caller-supplied,
  length 1. Failure logs "ResetDevice failed" (`0x00486be9`).
- Wired, `decompiled`: `CDevG5KB` reset at `0x0048c4b0`. If a
  wireless object is present it tail-calls wireless slot `+0x80`
  (command `0x06` above). Otherwise it calls the wired AccessData
  (`0x0048b4d0`) with command `0x11`, sub 0, the same 1-byte
  caller-supplied payload, length 1. Failure logs the same
  "ResetDevice failed" (`0x0048c4e5`).
- This matches the `related` table (dongle `0x06`, wired `0x11`,
  no ack) in `research/related-protocols.md`.

## Contradictions with existing docs

- `docs/protocol/wireless.md` lists bytes `0x00`–`0x08` as an
  unnamed preserved header. The builder writes byte `0x03`
  (debounce) when `ShowDebounce != 0` `decompiled`; the rest of
  that range is still preserved.
- `wireless.md` lists `0x0b`–`0x17` as unknown preserved bytes.
  The builder writes `0x0b` (StartGp poke, §Byte map), `0x16`
  always, `0x17` under the `ShowAutoDetect` gate, and
  `0x12`–`0x15` under the side-LED gate `decompiled`.
- `wireless.md` lists `0x19`–`0x39` as unknown preserved bytes
  (apart from sleep at `0x18`). The builder writes `0x1a` under
  the `WheelMode` gate and `0x32`–`0x35` under the side-LED gate
  `decompiled`. Bytes `0x19`, `0x1b`–`0x1f` and `0x20`–`0x31`
  remain preserved-only in the code searched.
- `wireless.md` lists `0x60`–`0x7d` as an unknown tail that merely
  looks like slot pairs. The builder writes slot pairs from
  `0x3a` for a runtime count and preserves the rest, so pairs at
  `0x60` and beyond in the real block are a mix of written slots
  (if the count reaches them) and preserved firmware values; the
  count for the F75 was not pinned down (§Effect slots).
- `wireless.md` says whether sleep raw 0 or 1 means off is not
  established. The builder writes 0 for off `decompiled`
  (`0x0048d90f`), and the parser default list (devices without
  sleep lists) uses raw 1 for 30 s `decompiled` (`0x00410dde`).
- `research/related-protocols.md` tier-1 row 1 names Win-lock at
  15, knob at 26, OS at 27 and (in §10, for a sibling) polling at
  1 as block offsets. The OEM builder confirms only the knob
  offset (`0x1a`, gated by `WheelMode`). It writes none of
  `0x01`, `0x0f` or `0x1b` for the F75 rows; `0x1b` is reachable
  only through the commented-out `CfgVal` poke. Those three
  `related` offsets should be treated as unconfirmed for the F75
  until a capture shows the OEM app writing them.
- No contradiction: `wireless.md` mode/custom/sleep/slot layouts
  at `0x09`, `0x0a`, `0x18` and `0x3a` all match the builder
  `decompiled`.
