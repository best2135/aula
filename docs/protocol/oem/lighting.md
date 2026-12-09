# OEM lighting: effects, slots, realtime and music

How the tri-mode OEM app (`OemDrv.exe`, current build) drives F75 lighting.
Binary, `KB.ini` and `text.xml` are under `$WORK/oem/` (see
`research/oem-software/inventory.md`). Evidence labels: `decompiled`
(function address in `OemDrv.exe`), `data` (`KB.ini` / `text.xml`),
`confirmed` (real F75 readback in `research/f75-readback.md`).

## Effect table

`LedOpt1..20` in `Dev/kb/1/KB.ini` (`data`) is parsed by `FUN_00410a70`
into 24 entries of `0x28` bytes at device-data `+0x3034` (stride `0x28`,
index = 0-based UI index). The INI comment names the columns:
`hw effect speed light direct random color`. Loader mapping
(`decompiled`, `FUN_00410a70`, LedOpt loop): entry `+2` = column 1 (hw
mode byte), `+1` = column 2 (preview type), `+3` = column 3 (speed),
`+4` = column 4 (light/brightness), `+5` = column 5 (direct), `+6` =
column 6 (random), `+7` = column 7 (color), `+8..` = up to 8 palette
color dwords (`0x00RRGGBB`) if the row has more than 7 values (F75 rows
have exactly 7, so the loader's built-in defaults survive; `decompiled`).

Column 2 is not sent to the device. It selects the on-screen preview
animation in `FUN_00430260` (a switch over values 0..0x24 calling the
`FUN_00477xxx` preview renderers, some loading `Cartoon/*.txt` units via
`FUN_00430ba0`/`FUN_00430ea0`). The keyboard preview is screen-only; no
realtime packet is sent for normal effect preview (`decompiled`, there
is no `SetRealData` call in `FUN_00430260`).

Capabilities are the column 3/4/5/6/7 flags as used for control
visibility in `FUN_0042f560` (`decompiled`): column 4 shows/hides the
brightness controls, column 3 the speed controls, column 6 the
colorful (random) control, column 7 the color controls. If the device
`RGB` flag (`KB.ini` `RGB`, default 1) is 0, color and colorful are
forced hidden for every effect. For the `GaoshouIndex` effect (see
below) the visibility function forces speed/brightness/colorful off
and color on, whatever the row says.

`LedMask=0x22120` (`data`) hides UI effects: `FUN_0042d900` (CLedDlg
init) and `FUN_0042ec10` skip tree item `i` when `LedMask & (1<<i)`.
Bits 5, 9, 13, 17 are set, so UI 6, 9, 14 and 18 are not offered
(`decompiled`).

| UI (`LedOptN`) | English name (`tc_kb_ledN`) | HW byte (col 1) | Slot (entry, block offset) | Brightness (col 4) | Speed (col 3) | Direction (col 5) | Color (col 7) | Colorful (col 6) | In UI list | OEM writes slot | Preview type (col 2) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | Fixed_on | 1 | 0 (`0x3a`) | Y | - | - | Y | Y | shown | yes | 1 |
| 2 | Respire | 2 | 1 (`0x3c`) | Y | Y | - | Y | Y | shown | yes | 3 |
| 3 | Rainbow | 3 | 2 (`0x3e`) | Y | Y | - | - | - | shown | yes | 2 |
| 4 | Flash_away | 4 | 3 (`0x40`) | Y | Y | - | Y | Y | shown | yes | 19 |
| 5 | Raindrops | 5 | 4 (`0x42`) | Y | Y | - | Y | Y | shown | yes | 15 |
| 6 | Rainbow_wheel | 6 | 5 (`0x44`) | Y | Y | - | Y | Y | masked | yes | 13 |
| 7 | Ripples_shining | 7 | 6 (`0x46`) | Y | Y | - | Y | Y | shown | yes | 20 |
| 8 | Stars_twinkle | 8 | 7 (`0x48`) | Y | Y | - | Y | Y | shown | yes | 16 |
| 9 | Shadow_disappear | 9 | 8 (`0x4a`) | Y | Y | - | Y | Y | masked | yes | 18 |
| 10 | Retro_snake | 10 | 9 (`0x4c`) | Y | Y | - | Y | Y | shown | yes | 5 |
| 11 | Neon_stream | 11 | 10 (`0x4e`) | Y | Y | - | Y | Y | shown | yes | 7 |
| 12 | Reaction | 12 | 11 (`0x50`) | Y | Y | - | Y | Y | shown | yes | 17 |
| 13 | Sine_wave | 13 | 12 (`0x52`) | Y | Y | - | Y | Y | shown | yes | 12 |
| 14 | Retinue scanning | 14 | 13 (`0x54`) | Y | Y | - | Y | Y | masked | yes | 8 |
| 15 | Rotating windmill | 15 | 14 (`0x56`) | Y | Y | - | - | - | shown | yes | 28 |
| 16 | Colorful waterfall | 16 | 15 (`0x58`) | Y | Y | - | - | - | shown | yes | 30 |
| 17 | Blossoming | 17 | 16 (`0x5a`) | Y | Y | - | - | - | shown | no | 14 |
| 18 | Rotating storm | 18 | 17 (`0x5c`) | Y | Y | - | Y | Y | masked | no | 29 |
| 19 | Self-define | 21 | 18 (`0x5e`) | - | - | - | - | - | shown | no | 0 |
| 20 | OFF | 0 | 19 (`0x60`) | - | - | - | - | - | shown | no | 0 |

Notes:

- Direction (col 5) is 0 for every F75 row, so no F75 effect offers a
  direction control (`data`). The G5KB block writer (`FUN_0048d810`)
  never reads col 5. A sibling converter for another device class
  (`FUN_00488fa0`, used by `CDev916KB::ApplySetting`
  `FUN_00489080`) does use it: when col 5 is non-zero it ORs `0x80`
  into the slot color byte when the color index is 2 (`decompiled`).
  That does not transfer to the F75 path.
- UI 19 (Self-define) is the `GaoshouIndex` effect (`KB.ini`
  `GaoshouIndex=18`, 0-based; `data`): visibility is forced to
  color-only, and its per-key colors are the Gaoshou color groups
  (below), not a firmware palette effect.
- "OEM writes slot" is entry index < slot count (next section). The
  slot byte offset in the block is `0x3a + 2*entry` regardless; the
  names above match `docs/protocol/wireless.md` mode numbers because
  for UI 1..18 the HW byte equals the UI number, and Self-define's HW
  byte is 21 = `MODE_CUSTOM` there.

`DefLedIndex=10` (`data`) is the fresh-profile current effect: profile
init (`FUN_0046d9a0`) stores it at profile `+0x243c`, i.e. 0-based UI
index 10 (Neon_stream) (`decompiled`).

## Profile entries, brightness and speed

The app-side profile holds one LED entry per UI index (24 entries,
stride `0x24`, at profile `+0x2f88` in the keyboard profile;
`decompiled`, `FUN_0046d9a0` init and `FUN_0048d810` use). Entry layout
as read by the block writer (`FUN_0048d810`):

| Entry offset | Meaning |
|---|---|
| 0 | Speed index into `SpeedHW` |
| 1 | Brightness (light) index into `LightHW` |
| 2 | Colorful flag (non-zero = random/multicolor) |
| 3 | Color index (0..6 palette color) |
| 4..31 | 7 palette colors, dwords `0x00RRGGBB` |
| 32..35 | Unused by the paths read |

Profile fields around the entries (`decompiled`): `+0x243c` current
effect UI index (dword), `+0x2440` Gaoshou color-group index,
`+0x2444` Gaoshou dirty bits (one bit per group).

Fresh-profile entry defaults (`FUN_0046d9a0`, from the `LedParam`
default array generated in `FUN_00410a70` when `[OPT] LedParam` is
absent): brightness index = `nLight-1`, speed index = `nSpeed-1`,
colorful = 1, color index = 0 (`decompiled`).

`Light`/`LightHW` and `Speed`/`SpeedHW` (`KB.ini`, `data`) are paired
UI-list/hardware-value byte lists, parsed side by side in
`FUN_00410a70` (it warns if the lengths differ). The profile entry
stores an index; the block writer maps index -> hardware byte through
the HW list (`decompiled`, `FUN_0048d810`):

| UI index | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|---|---|
| Brightness HW (`LightHW`) | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |

| UI index | 0 | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|
| Speed HW (`SpeedHW`) | 0 | 1 | 2 | 3 | 4 |

For the F75 both lists are the identity (`data`: `Light=0..9`,
`LightHW=0..9`, `Speed=0..4`, `SpeedHW=0..4`), so UI index, UI value
and hardware byte coincide; the index semantics are only visible in
the converter's byte-array indexing.

Slot encoding (`decompiled`, `FUN_0048d810`): slot byte 0 =
`LightHW[entry.brightness]`. Slot byte 1 = `(SpeedHW[entry.speed] << 4)
| color_code`, where `color_code` is `entry.colorful != 0 ?
RandomVal : entry.color & 0x0f`. `RandomVal` is device-data `+0x3002`
(`KB.ini` `RandomVal`, default 7; F75 does not set it), so colorful
writes color code 7 (multicolor). The dialog commits slider/color
state into the current entry in `FUN_0042ff70` (`decompiled`).

## How many slots the OEM writes

The block writer loops over the first `count` profile entries, where
`count` is the byte at device-data `+0x2ff5` (`decompiled`,
`FUN_0048d810`). That byte is not in `KB.ini`. CLedDlg init
(`FUN_0042d900`) sets it as a side effect: it walks the loaded
`tc_kb_led1..22` name strings, stops at the first empty name (en:
`tc_kb_led21` is empty, `data`), skips `LedMask`-hidden entries, and
increments the byte for each inserted tree item (`decompiled`).
For the F75 that is 20 non-empty names minus 4 masked = **16**. So
the OEM writes slots for entries 0..15 (UI 1..16) only; slots for
Blossoming (16), Rotating storm (17), Self-define (18) and OFF (19)
keep whatever bytes the preceding `GetLED` read returned. The same
count bounds the palette write (below). If CLedDlg was never
initialised the byte is its memset 0 and no slots/palettes are
written at all (`inferred` from the memset in `FUN_00410a70` plus the
init-side-effect assignment).

## The 128-byte LED block as written by the OEM

The writer is `FUN_0048d810` (profile -> block patch; called by
`CDevG5KB::ApplySetting` `FUN_0048dbc0` only from the flag-`0x02`
branch). It patches a buffer previously filled by `GetLED`; bytes it
does not touch are preserved verbatim. Offsets below are block
offsets. "Preserved" means the read-back device bytes survive.

| Offset | Size | OEM write (`decompiled`, `FUN_0048d810`) | F75 readback (`confirmed`) |
|---|---|---|---|
| `0x00..0x02` | 3 | Preserved | `00 03 03` |
| `0x03` | 1 | `profile+0x3340` debounce byte, only if device `ShowDebounce != 0` (F75: `0x04000101`, so written) | `02` |
| `0x04..0x08` | 5 | Preserved | `00 00 04 04 07` |
| `0x09` | 1 | Custom flag: 1 iff selected UI index == `GaoshouIndex` (18), else 0 | `00` |
| `0x0a` | 1 | HW mode byte: `LedOpt[ui].col1` | `0x0f` (15, Rotating windmill) |
| `0x0b` | 1 | `StartGp + GaoshouGroupIndex` (char addition); `StartGp` default `0x20` (`KB.ini` does not set it), group index is profile `+0x2440` | `0x20` |
| `0x0c..0x11` | 6 | Preserved (side-LED bytes `0x12..0x15` only when `ShowSideLED`, F75: 0) | `01 00 01 00 00 00` |
| `0x16` | 1 | Config byte: profile `+0x3338` low byte if profile `+0x3334 == 0`, else 0 | `00` |
| `0x17` | 1 | Only if `ShowAutoDetect == 1`: `(profile+0x3342 == 0)`; F75: preserved | `01` |
| `0x18` | 1 | Sleep raw: `SleepHW[profile sleep UI index]` if the sleep-enable word (profile `+0x333c`, short) is 0, else 0 | `02` |
| `0x19` | 1 | Preserved | `00` |
| `0x1a` | 1 | Only if `WheelMode != 0` (F75: 0): computed wheel mode (`WheelMode` value or 0); else preserved | `01` |
| `0x1b..0x37` | 29 | Preserved (except side-LED `0x32..0x35` when `ShowSideLED`) | zeros |
| `0x38` | 1 | `0xff` (always) | `ff` |
| `0x39` | 1 | `0xff` (always) | `ff` |
| `0x3a..` | 2 each | Slots for the first `count` entries (16 on F75): byte 0 brightness HW, byte 1 `(speed HW << 4) \| color code` | slot 14 (`0x56`): `02 37` |
| `0x60..0x7d` | 30 | Preserved apart from written slots (slot 19 at `0x60` is beyond count 16) | slot-like pairs to `0x73`, then `04 09 04 04...` |
| `0x7e..0x7f` | 2 | Preserved; caller checks `5a a5` after `GetLED` and retries 5 times | `5a a5` |

Notes:

- There is no direction field in the F75 block writer. Byte `0x0b`
  is the Gaoshou group base (`StartGp` + group index), not a
  direction. It is written as a char sum, so group 0 gives `0x20`.
- The custom flag compares the *UI index* to `GaoshouIndex`, not the
  mode byte to 21. Same result on the F75 (UI 19 -> col1 21), different
  mechanism.
- Readback mode 15 with slot 14 = brightness 2, speed 3, color 7
  (`confirmed`) is a factory-written block: the OEM fresh-profile
  default for entry 14 would be brightness index 9 / speed index 4.
  The OEM only patches the buffer it read, so unwritten slots and
  header bytes are firmware defaults, not OEM defaults.

## Writing the block: whole block, both transports

`CDevG5KB::ApplySetting` flag `0x02` (`FUN_0048dbc0`, `decompiled`):
`GetLED` into a 128-byte stack buffer (retry loop, footer `5a a5`
check, 100 ms between tries), patch with `FUN_0048d810`, sleep 60 ms,
`SetLED(buffer, 128)`. No partial writes exist for the LED block: the
whole 128 bytes are sent every time. If the flag `0x40` is also set
and the current effect is not the Gaoshou/Self-define effect, the
palette table is written afterwards (below).

Wireless (`CDev3632`, `decompiled`): `GetLED` = `FUN_004865d0` send
cmd `0x44` sub 0 (`FUN_004869f0`); `SetLED` = `FUN_004862f0` cmd
`0x04` sub 0 (`FUN_004869a0`), 14-byte packets (10 packets for 128
bytes), busy-wait 15 ms before each packet (`FUN_00405100(15)`),
per-packet ack wait with up to 5 tries (`FUN_00485fa0`).

Wired (`CDevG5KB`, `decompiled`): `GetLED` = `FUN_0048bc00` cmd byte
`0x84` sub 0 (delegates to the wireless object when present);
`SetLED` = `FUN_0048bbb0` -> `FUN_0048b4d0` oper=1 cmd 4 sub 0, one
520-byte feature report for 128 bytes, 20 ms delay before the chunk,
`HidD_SetFeature` retry x3 with 70 ms spacing.

Palette table (`decompiled`, `FUN_0048dbc0` flag `0x02`+`0x40`
branch): builds one 21-byte palette per profile entry (7 colors,
channel order permuted by `RGBIndex`, F75 `0,1,2`), entry 0 at buffer
offset 0. Length sent is `(count+1)*21` (357 on F75), except when the
device `CRC` flag is non-zero (F75 `CRC=1`): then the buffer is
512 bytes, payload copied in, `5a a5` written at offset 506, rest
zero, and 512 bytes are sent. Wireless cmd `0x09` sub 0
(`FUN_00486b30`, 15 ms/packet, acked); wired cmd 10 via
`FUN_0048c260` -> `FUN_0048b4d0`, delegates wireless when present.
This does not match the third-party device addressing in
`docs/protocol/wireless.md` (palette for slot `s` at `(s+1)*21`):
either the firmware shifts by one palette, or the OEM buffer's
palette 0 is the device's unused palette 0. Unresolved; see
Contradictions.

Gaoshou / Self-define colors (`decompiled`, `FUN_0048dbc0` flag
`0x10`, taken only when the current UI index is `GaoshouIndex`):
for each dirty group (profile `+0x2444` bits, group count
`GaoshouGroupNum`=1 on F75), builds a planar per-key color buffer
(channel planes permuted by `GameRGBIndex`, F75 `0,1,2`; plane stride
126) and calls `SetGame(group, buffer, MatrixLen*3)` — wireless cmd
`0x02` sub = group index (`FUN_00486ad0`, 15 ms/packet, acked),
wired cmd 6 sub = group (`FUN_0048be00`). Length is 384
(`MatrixLen=128` x3), of which 378 bytes are key data.

`FUN_0048e6c0` (`AccessData_Page`) is not used for LED: it is the
cmd `0x0c` paged writer behind vtable `+0x44` (`FUN_0048ea00`),
byte 3 = page index (`decompiled`).

## Realtime (`0x88`) as built by the OEM

Wireless sender: `CDev3632::SetRealData` `FUN_00487330` ->
`FUN_004862f0(cmd=0x88, sub=param, buf, len, retry=0, delay=10)`.
`FUN_004862f0` busy-waits 10 ms before every 14-byte packet, computes
the sum checksum, and does not wait for an ack because cmd `0x88` has
bit 7 set (`decompiled`). If the device pause flag (`this+0x1c`) is
set it returns success without sending (`decompiled`).

Wired sender: `FUN_0048c6e0` -> `FUN_0048b4d0` cmd **8**, sub **0
always** (the caller's sub argument is dropped; the push sequence
hardcodes 0), 7 ms delay per 512-byte chunk (`decompiled`, disasm of
`FUN_0048c6e0`). Wired `GetRealData` `FUN_0048c080` is cmd `0x88`
sub 0 with **no** wireless delegate, unlike the other getters
(`decompiled`).

Payload assembly for the F75 wireless path is in the music renderer
`FUN_0047f250` (below) and the sibling renderer `FUN_00481810`:

| Sub | Payload (built by `FUN_0047f250`, `decompiled`) |
|---|---|
| 2 | 3 bytes `R G B` (channel-permuted by `RGBIndex`): one color for every key. Used for music mode value 3 (first key's color), and as a 3-bytes-of-zero keepalive/clear when a frame builds no groups. |
| 1 | Groups `R G B count key*count` repeated. Key bytes are **LED indices** (the `led_index` column of the key record, byte at record `+12`), not HID usage IDs and not key-record ordinals. |
| 0 | Planar whole-frame: all red bytes, then green, then blue (`RGBIndex` planes), 378 bytes (`0x17a`), sent as one `SetRealData(buf, 378, 0)`. Taken only when the device-impl flag at `+0x234` equals 1 (a sibling device class branch; the shared base constructor `FUN_00485c50` clears `+0x234` and the F75 subclass constructors do not set it). |

Group ordering (`decompiled`, `FUN_0047f250`):

- Colorful path: keys are scanned in key-record order (81 records on
  F75); each distinct non-black color opens a group (temp table of
  64 groups, stride `0x22`); key bytes append in scan order. Groups
  are then emitted in first-appearance order, each `R G B count
  keys...`.
- Single-color path: one group with the music color; key bytes are
  the LED indices of records whose rendered color is non-zero, in
  key-record order; count byte = number appended.
- Total payload is capped at 200 bytes: if the built length exceeds
  200 it is truncated to 200 (this can cut a group short)
  (`decompiled`).
- One special internal mode (value `0x10` in the renderer's mode
  dispatch) builds a single sub-1 group with count = key count,
  keylist zeroed except position `k` set to `k`, `k` advancing per
  tick (`decompiled`, `FUN_0047f250` mode-`0x10` arm).

Frame pacing: the music thread (`FUN_00481b50`) ticks every 20 ms,
but each 14-byte packet carries its own 10 ms busy-wait, so a
200-byte frame takes ~150 ms of packet gaps alone (`decompiled`).

Leaving realtime back to the firmware effect:

1. `CDev3632::ApplySetting` (`FUN_004873d0`) sets the pause flag
   `this+0x1c = 1`, sleeps 200 ms, runs the G5KB `ApplySetting`
   (which re-reads the LED block, patches, rewrites it whole), sleeps
   50 ms, clears the flag (`decompiled`). While paused, `SetRealData`
   is a no-op success.
2. The CLedDlg save path (`FUN_0042fa30`) stops music first
   (`FUN_0044b270(0)` + 100 ms), then posts flag `0x42` (or `0x52`
   for the Gaoshou effect) to the ApplySetting semaphore
   (`decompiled`).
3. Music stop alone (`CMusicDlg::StartMusic(0)`, `FUN_0044b270`)
   only clears thread flags and the screen preview; it does not
   rewrite the LED block. The music thread exit (`FUN_00481b50`)
   likewise just frees its ET unit buffer (`decompiled`).

## Music modes: app-driven, not firmware modes

`tc_music_mode1..11` (`data`, `Text/en/text.xml`) are UI names for
app-side animation styles, not `LedOpt` entries: no mode byte, slot
or palette is involved. CMusicDlg's string loader (`FUN_00449050`)
loads modes 1..10 (`decompiled`); mode 11 ("Paoma") is defined in
`text.xml` but not loaded by that function.

The renderer (`FUN_0047f250`, thread body `FUN_00481b50`) loads
movement-group units from `Dev/kb/<dev>/ET/*.txt` — `flower.txt` for
one mode value, `stream_h.txt` as the default second unit, plus
`audiobar.txt` or `happy.txt` for others (`decompiled`) — maps audio
band levels onto key groups, renders per-key colors, and streams
them with `SetRealData` (vtable `+0x38` on both F75 classes;
`decompiled` from the vtables at `0x60dd6c`/`0x6100b4`). The thread
only runs for devices with `ShowMusic` bits set (F75: `ShowMusic`
defaults to 1 in the loader; bit 0 selects `FUN_0047f250`, bit 1
`FUN_0047d750`) (`decompiled`, `FUN_00481b50`).

So: music modes are app-driven `0x88` streams. The only firmware
modes are the `LedOpt` HW bytes.

## Contradictions with `docs/protocol/wireless.md`

Explicit disagreements between the decompile above and the existing
doc (which is based on a third-party source plus F99 captures):

1. **Slot count.** wireless.md describes 19 slots at `0x3a`
   (38 bytes to `0x60`), Custom at slot 18. OEM writes only the first
   16 entries on the F75 (count is a CLedDlg-init side effect, not
   19). Slots 16..19 and palettes for entries >= 16 are preserved
   from the device, never written by this app on the F75.
2. **Palette addressing.** wireless.md: palette for slot `s` at
   `(s+1)*21`, palette 0 unused. OEM builds entry 0's palette at
   buffer offset 0 and sends `(count+1)` palettes (357 bytes) or a
   512-byte CRC-framed buffer with footer at 506 for a 490-byte
   table. Either the firmware discards/shifts palette 0, or the
   third-party addressing describes the device's internal layout,
   not the OEM wire buffer. Unresolved.
3. **Byte `0x0b`.** wireless.md: unknown, "no direction field".
   OEM: `StartGp (0x20) + GaoshouGroupIndex`. The "no direction"
   conclusion still holds for the F75 path, but the byte is not
   preserved-verbatim; it is computed.
4. **Bytes `0x38..0x39`.** wireless.md lumps `0x19..0x39` as unknown
   preserved. OEM always writes `ff ff` there.
5. **Bytes `0x03`, `0x16`, `0x17`, `0x1a`.** wireless.md: unknown
   preserved. OEM writes/computes them conditionally (debounce,
   config, auto-detect, wheel). wireless.md's "unknown header/middle
   bytes" open question is partly answered by `FUN_0048d810`.
6. **Rainbow_wheel (mode 6).** wireless.md (third-party) offers it
   with slot 5. The OEM app masks UI 6 out of its own effect list
   (`LedMask` bit 5), though it still writes slot 5 from the profile
   entry default.
7. **Custom flag mechanism.** wireless.md: flag = (mode == 21). OEM:
   flag = (selected UI index == `GaoshouIndex`); mode 21 comes from
   `LedOpt19` col 1. Same bytes on the F75, different rule.
8. **Per-key colors write length.** wireless.md: 378-byte block via
   cmd `0x02`. OEM writes 384 bytes (128*3) cmd `0x02` sub=group
   (the Gaoshou path is the only `SetGame` caller in
   `FUN_0048dbc0`).
9. **Realtime key bytes.** The merged F99-capture section in
   wireless.md reads key byte `0x2c` as HID usage (Space). OEM F75
   code sends the key record's LED index; on the F75, Space is LED
   35 and U is LED 44 = `0x2c`, which fits the capture's name.
10. **OEM streaming for plain effects.** wireless.md's capture
    section says the OEM streams `0x88` while effects like breathing
    run. In the F75 (`CDevG5KB`/`CDev3632`) code read here there is
    no such sender: effect preview is screen-only (`FUN_00430260`)
    and selection writes the firmware block via ApplySetting. The
    only `SetRealData` caller on this path is the music renderer.
    The F99 captures may come from a different device class in the
    same binary (e.g. `CDev916KB`) — unresolved.
11. **Wired realtime framing.** wireless.md treats `0x88` sub-modes
    as the realtime framing generally. Wired OEM `SetRealData` uses
    cmd 8 sub 0 always (sub dropped), 7 ms/chunk; wired
    `GetRealData` is cmd `0x88` sub 0. The sub-mode nibble is a
    wireless-transport feature in this binary.

## References

- `FUN_00410a70` device-data loader (`LedOpt`, `Light/Speed` lists,
  `LedMask`, `DefLedIndex`, Gaoshou fields).
- `FUN_0048d810` profile -> LED block patch; `FUN_0048dbc0`
  `CDevG5KB::ApplySetting` flags `0x02`/`0x10`/`0x40`.
- `FUN_0048bc00` wired GetLED `0x84`; `FUN_0048bbb0` wired SetLED
  cmd 4; `FUN_0048c080` wired GetRealData `0x88`; `FUN_0048c6e0`
  wired SetRealData cmd 8; `FUN_0048c260`/`FUN_0048c2b0` wired
  LedRgbTab cmd 10/`0x8a`; `FUN_0048be00` wired SetGame cmd 6.
- `FUN_004862f0` wireless write-many; `FUN_004865d0` wireless read;
  `FUN_004869a0`/`FUN_004869f0` SetLED/GetLED; `FUN_00486ad0`
  SetGame cmd `0x02`; `FUN_00486b30` SetLedRgbTab cmd `0x09`;
  `FUN_00487330` SetRealData cmd `0x88`; `FUN_004873d0`
  `CDev3632::ApplySetting` (pause flag).
- `FUN_0042d900` CLedDlg init (LedMask filtering, slot count byte);
  `FUN_0042f560` capability visibility; `FUN_0042ee20` effect
  selection; `FUN_00430260` screen preview by col 2.
- `FUN_00481b50` music thread; `FUN_0047f250` music renderer and
  realtime assembly; `FUN_0044b270` `CMusicDlg::StartMusic`;
  `FUN_00449050` music mode name loader.
- `FUN_0048e6c0` `AccessData_Page` (cmd `0x0c`, not LED).

