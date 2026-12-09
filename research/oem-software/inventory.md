# OEM F75 configurator inventory

Static inspection only: no OEM binary was executed (no Wine). Unpacked and
decompiled artifacts live outside the repo under `$WORK/oem/` (`downloads/`,
`unpacked/{current,epomaker-v2,wired-1.0.3.4}/`, `decompiled/`). Reproduce
with `tools/fetch-oem.sh <work-dir>`. Python was run with `-I`.

Two different Windows programs ship under the F75 name. Do not mix them:

- **Tri-mode F75** (wired + 2.4G dongle `3554:fa09` + Bluetooth): the
  `BYCOMBO4`/`OemDrv.exe` program in §1–§4. This is the one that drives
  the keyboard this repo targets.
- **Wired-only F75** ("有线单色光", single-colour wired model, USB
  `1a2c:9407`): the `DeviceDriver.exe` program in §5. Different vendor
  stack, different product. Listed so later workers do not chase it by
  mistake; it is **not** the tri-mode board.

## 1. Downloads

| Build | Source | File | Size | SHA-256 |
|---|---|---|---|---|
| Tri-mode, current listing | <https://www.aulastar.com/drive> (F75, aid 548) | `AULA F75 driver.exe` | 2,465,632 | `f9938e1e365114101f5963ef7826fbb554ab8fcc4ea4ce792a96458c456ad886` |
| Tri-mode, older (Epomaker mirror) | <https://epomaker.com/blogs/software/epomaker-x-aula-f75-driver> → `orders.epomaker.com/software/AULA_F75_Setup_v2.zip` | zip 2,279,971 containing `AULA F75 Setup v2.0 20240509.exe` 2,454,654 | zip `3c429185215f60e668a96f06693ab1c4e4aa471ee575a8c3d34e3861c9dc97f2`; inner exe `83c8bad03add55ef583668dd7e84890135cdfa707f3a5ffc7ee399c1ef6e05a3` |
| Wired-only, current listing | <https://www.aulastar.com/drive/list_28_8/> (aid 772) | `AULA F75 Wired Version1.0.3.4.exe` (installer filename) | 8,440,168 | `ad4078295aa2f4800cbfb8d2ec4ebec0f325b0d3f1170301d25f58b94e089f03` |

Notes:

- The aulastar.com download links carry a `field=` token; the ones in
  `tools/fetch-oem.sh` worked in Dec 2026. If they expire, re-copy them
  from the listing pages above.
- The vendor FAQ (`aulastar.com/faq/496.html`) says drivers were linked
  from Google Drive; the current drive pages serve the `.exe` directly.
  No Google Drive/Mega link was found live.
- There is also a browser configurator (AULA HUB, `aulastar.com/aula-hub/`,
  and Epomaker's `aulaiso.aulastar.com/`). It was not unpacked; the task
  here is the Windows software. It is a candidate later source for the
  WebHID command set.
- "Current" tri-mode build: version resources are blank/`1.0.0.0`, but
  the payload files inside are timestamped 2024-05-09 (`KB.ini` etc.),
  and `Cfg.ini` says `Ver=0x200`, `Title=AULA F75`. The Epomaker zip is
  the same 2024-05-09 payload (`Dev/`, `Text/`, `Cfg.ini` byte-identical)
  in a separately linked `OemDrv.exe` (2,633,216 bytes,
  SHA-256 `7c41a8af17b8d1577ac5660b8f0ce1be61da50fd33a5238158c62e6097292783`
  vs current 2,633,728 bytes,
  `169d827903e9bc29acf3d10adebb35c79d98bd93128a711790baf3fa8e45e34e`).
  **All addresses in §4 are for the current listing's `OemDrv.exe` only.**
- No firmware image ships with the tri-mode build (no `.bin`/`.hex`/`.fw`
  anywhere in the unpack). The only firmware-update surface is in-app
  (`tc_update*` strings, `FwVerNeedToUpdate` in `KB.ini`, commented out).
  Never use firmware-update commands against a real keyboard.

## 2. Tri-mode installer layout

Inno Setup 5.3.3 (unicode), 166 files unpacked:

```
app/OemDrv.exe            2,633,728  main program (see §3)
app/InitSetup.dll            56,320  installer helper
app/uninstall.dll           152,576  uninstall helper
app/Cfg.ini                   UTF-16LE global config (below)
app/Text/{en,sc,Korean}/text.xml   UI strings, UTF-16LE XML
app/Dev/kb/{1,wired,F75KR}/
    KB.ini                  device + keymap data (below)
    keyimg.png              keyboard photo/diagram for the UI
    Cartoon/*.txt           per-key preview-animation units (ANSI/GBK)
    ET/*.txt                "effect theatre" preview units (ANSI/GBK)
app/skins/...               129 PNGs: buttons, navi50x50, fun55x55 icon
                            sets (adv_*, media_*, ms_*), sliders,
                            colorwheel.png, welcome.png, mak.skn (binary
                            skin pack), appico.ico
localappdata/BYCOMBO4/lang.ini   default language marker
```

## 3. Stack per binary (tri-mode)

| Binary | Stack | Evidence |
|---|---|---|
| installer `.exe` | Inno Setup 5.3.3 stub, PE32 x86 | `innoextract --list` |
| `app/OemDrv.exe` | Native **C++ / MFC** (statically linked MFC + ATL), x86, image base `0x400000`, 14,524 procedures. Not .NET (`managed: false` in REA), not Electron/Qt/Delphi. MSVC RTTI class names survive: `COemDrvApp`, `COemDrvDlg`, `CHidDev`, device classes below, dialogs `CLedDlg`, `CKBColorDlg`, `CKeyDlg`, `CMacroDlg`, `CSettingKBDlg`, `CMusicDlg`, `CShareDlg`, … REA notes an RSDS reference to `OemDrv.pdb` (not shipped). | REA `analyze`, RTTI strings |
| `app/InitSetup.dll` | Native VC++ x86 helper, exports `SetupInit`; removes/creates the `%LOCALAPPDATA%/BYCOMBO4` folder. Version 1.0.0.2. | strings, REA (310 procedures) |
| `app/uninstall.dll` | Native VC90 x86 helper (icondll), 52 procedures | strings, REA |

No `.NET` assemblies, no `app.asar`, no Qt: `ilspycmd` and `asar` do not
apply to the tri-mode build. Decompile with REA/Ghidra (`rea decompile
<path> 0x<addr>`); extracted string tables from this inventory pass are in
`$WORK/oem/decompiled/strings-OemDrv.exe.txt`.

Three sibling device classes share the binary (other OEM keyboards on the
same platform; the F75 uses only the first two):

- `CDevG5KB` — F75 **wired** transport (`Fw=24`).
- `CDev3632` — F75 **2.4G/BT wireless** transport via dongle (20-byte
  packets); also a complete keyboard class in its own right.
- `CDev916KB`, `CDevComboFilm`, `CDevG5MS` (mouse, type `0x8805`),
  `CDev3632` mouse/keyboard siblings — not F75 keyboards. `CDev916KB`
  handles 1032- and 382-byte report devices at `0x487680`.

## 4. Where the F75 protocol code lives (`OemDrv.exe`, current build)

All addresses are VA with image base `0x400000`. Function names below are
the log-string prefixes the binary itself prints; Ghidra names are
`FUN_<addr>`.

Corrections folded in from the later `docs/protocol/oem/` notes (which
win over the first-pass readings below where they conflict): the
`0x490xxx` functions are `CDevG5MS` (mouse) methods on 520-byte
report-`0x09` feature reports, not F75 dongle accessors
([oem/handshake.md](../../docs/protocol/oem/handshake.md),
[oem/status-and-knob.md](../../docs/protocol/oem/status-and-knob.md));
`FUN_0048c550` is the inlined wired Psd-read body, not a delegating
wrapper; `[KEY]` is parsed by `FUN_00412390`, not `FUN_00412720`
([oem/keymap.md](../../docs/protocol/oem/keymap.md)); and wired
`0x0048b750` / cmd `0x83` is GetMatrix. Cmd `0x88` is resolved in §8.

### 4.1 Device data loading

- `FUN_004107b0` — parses a `KB.ini` `[OPT]` header into the device
  struct (0x2d8 bytes): `VID`, `PID`, `VID_Wireless`, `PID_Wireless`,
  `Fw` (stored at struct `+0x14`), `Psd` (6 bytes, via `FUN_00460a70`).
- `FUN_00410a70` — parses the rest of `[OPT]`: `LedOpt%d`/`SideLedOpt%d`,
  `Light`/`LightHW`, `Speed`/`SpeedHW`, `SleepUI`/`SleepHW`,
  `MacroBufferSize` (default `0x1000`), `MaxLoopCnt`, `MaxDelay`,
  `MaxAction`, `ShowPower`, `ShowDebounce`, `KnobIndex`, `WheelMode`, …
  UI-list/hardware-value pairs must have equal length or it warns
  (`SleepUI!=SleepHW`, `LightUI!=LightHW`).
- `FUN_00412390` — parses `[KEY]` (up to 144 lines): one 0x10-byte
  record per key `K1..K144`:
  `x1,y1,x2,y2, type, code, extra, led_index`. For `K81` (Wheel) type is
  `0x09`, extra is `0x0700001d`. (`decompiled` correction: `[KEY]` is
  this function, not `FUN_00412720`.)
- `FUN_00412720` — parses `[FN1]`/`[FN2]`/`[TAP]` only (sparse hex-token
  overrides over the same record shape). `FUN_004107b0`+`FUN_00412390`+
  `FUN_00412720` are the callers of `"%s\KB.ini"`.

`Dev/kb/1/KB.ini` is the tri-mode F75; `Dev/kb/wired/KB.ini` is the same
layout with `VID_Wireless=PID_Wireless=0`, `Psd=3,0,0,0,0,e1`,
`Name=AULA F75 Wired` and no sleep lists; `Dev/kb/F75KR/KB.ini` differs
in `Psd=3,0,0,0,1,91` and two key codes. Key fields in `[OPT]`:

```ini
VID=0x258a  PID=0x010C  VID_Wireless=0x3554  PID_Wireless=0xfa09
Fw=24  Psd=3,0,0,0,0,cd  CRC=1  MatrixLen=128  ChannelMask=3
Light=0..9  LightHW=0..9  Speed=0..4  SpeedHW=0..4
SleepUI=60,90,120,180,240,300,600,900,1200  SleepHW=2,3,4,6,8,10,20,30,40
LedMask=0x22120  DefLedIndex=10
LedOpt1=1,1,0,1,0,1,1   ... LedOpt19=21,0,0,0,0,0,0  LedOpt20=0,0,0,0,0,0,0
```

`LedOptN` (20 entries) is the effect table; the UI names
(`Text/en/text.xml`, `tc_kb_led1..20`) are: 1 Fixed_on, 2 Respire,
3 Rainbow, 4 Flash_away, 5 Raindrops, 6 Rainbow_wheel, 7 Ripples_shining,
8 Stars_twinkle, 9 Shadow_disappear, 10 Retro_snake, 11 Neon_stream,
12 Reaction, 13 Sine_wave, 14 Retinue scanning, 15 Rotating windmill,
16 Colorful waterfall, 17 Blossoming, 18 Rotating storm, 19 Self-define,
20 OFF. Columns per `LedOpt` row are not yet decoded (the loader turns
them into a struct; see `FUN_00410a70`).

### 4.2 Enumeration and handshake

- `CDevG5KB::FindHIDDevice` = `FUN_0048b120`. Matches a device row when
  VID/PID match and `Fw==0x18` (24): wired interface = usage page
  `0xFF00`, usage 1, input report length `0x208` (520) → `CreateFileW`
  with access `0x12019f`, then reads the 6-byte `Psd` and compares with
  the row (log `Psd unmatch: gVar.nPsd=…, nDevPsd=…`). It also flags
  (without opening) the dongle: usage page `0xFF02`, usage 2, in/out
  report lengths `0x14` (20), report `0x13` (`bFindWireless`), and the
  consumer interface `0x000C`/1, length field 3 (`bFindMedida`).
  Corrections (`decompiled`, [oem/handshake.md](../../docs/protocol/oem/handshake.md)):
  there is an `Fw==0x1a` (26) wired branch (usage page `0xFF02`, usage 2,
  length fields `0x208` and `8`); the Psd read is skipped entirely when
  row `Psd[0]`, `Psd[4]` and `Psd[5]` are all zero; and the dongle flag
  is logged but not acted on inside `FindHIDDevice` — the separate
  dongle watcher thread opens the dongle.
- `FUN_0048c550` — wired read of the 6-byte Psd, cmd byte `0x82` (see
  §4.3 packet layout), `HidD_SetFeature` then `HidD_GetFeature`, packet
  count 1, 6 payload bytes at offset 8. Correction: it is the inlined
  `AccessData` read body with cmd `0x82` hard-coded, not a wrapper that
  delegates, and `CDevG5KB` has no GetPassword vtable slot;
  `FindHIDDevice` calls it directly with the just-opened handle.
- `FUN_0040c530` (`OnNewDongle`) — wireless attach path. Looks the
  device up by VID/PID+Psd (`FUN_0046cb90`), then constructs the
  wireless object by type word: `0x3632` → `FUN_00486040` (`CDev3632`
  vftable, 1000-byte receive buffer + event) for keyboards, `0x8805` →
  `FUN_0048eda0` (`CDevG5MS` vftable) for mice. Ignores the dongle if a
  `CHidDev` is already initialised. The 3632 watcher thread string
  (`Watcher_Thread_3632 start`) is referenced at `0x40bcc0`.
- Bridge: every `CDevG5KB` accessor checks `*(this+0x23c)`; when a
  wireless object exists it delegates through its vtable (+0x54, +0x5c,
  +0x64, +0x6c, +0x70, +0x74, …) instead of touching the wired handle.
  I.e. one command layer, two transports.

### 4.3 Wired transport (`CDevG5KB`, 520-byte feature reports)

Core: `CDevG5KB::AccessData` = `FUN_0048b4d0`
(`oper`: 1=write, 2=read; chunks of `0x200`=512 payload bytes).

Packet (buffer `0x208` bytes), decompiled layout:

| Offset | Meaning |
|---|---|
| 0 | Report ID: `((Fw != 0x18) - 1 & 0xfd) + 9` → `0x06` for Fw=24, `0x09` otherwise |
| 1 | Command byte |
| 2 | Sub-command / param |
| 3 | 0 in the wrappers seen |
| 4 | Packet count `ceil(len/512)` |
| 5 | Packet index |
| 6..7 | Chunk size, little-endian |
| 8.. | Payload (512 max) |

No checksum is computed in this path (`CRC=1` in `KB.ini` is presumably
for the firmware side). Send: `HidD_SetFeature(handle, buf, 0x208)`,
3 retries, 0x46 ms between; read: `HidD_GetFeature` into the same buffer.

Read wrappers (SetFeature request + GetFeature reply, same layout;
each delegates to the wireless object when present):

| VA | Cmd | Log name |
|---|---|---|
| `0x0048c550` | `0x82` | Psd read body, cmd hard-coded (no vtable slot; §4.2 correction) |
| `0x0048b750` | `0x83` | GetMatrix (sub = layer; delegates vtable+0x54) |
| `0x0048bc00` | `0x84` | GetLED |
| `0x0048b9b0` | `0x85` | GetMacro |
| `0x0048be70` | `0x86` | GetGame |
| `0x0048c080` | `0x88` | GetRealData (no wireless delegate seen) |
| `0x0048c2b0` | `0x8a` | GetLedRgbTab |

The matching write wrappers are the same cmd bytes via
`FUN_0048b4d0` with `oper=1`. The wired method table (slots 19–32,
`decompiled` in [oem/handshake.md](../../docs/protocol/oem/handshake.md)):
SetMatrix `0x03`, SetMacro `0x05`, SetLED `0x04`, SetGame `0x06`,
SetLedRgbTab `0x0a`, SetRealData `0x08` (realtime write), and
ResetDevice `0x11` — **DANGER, never send**. Wired `0x88` (GetRealData
above) is a *read*; dongle `0x88` is the realtime *write*. Do not merge
them. `CDevG5KB::ApplySetting` (`FUN_0048dbc0`)
is the caller that assembles LED/matrix/macro/config payloads (flags
`&0x10`, `&0x20`, `&0x40` select sub-writes; it also loads/saves the
onboard config blob with a `0x5a 0xa5` header check, and calls
`AccessData_Page` = `FUN_0048e6c0` for paged writes: same header,
`0x200` chunks, report byte by the same Fw formula).

### 4.4 Wireless transport (`CDev3632`, 20-byte HID writes)

Builders (both produce exactly the packet in `docs/protocol/wireless.md`):

- `CDev3632::AccessData` = `FUN_004862f0` — write-many-packets:
  14-byte chunks, header `[0]=0x13 [1]=cmd [2]=count [3]=index
  [4]=(submode<<4)|chunk_len`, payload `[5..19)`, checksum byte 19 =
  sum of bytes 0..18 (computed in four accumulators). Skips the reply
  wait for cmd `0x06` and cmds with bit 7 set. Cmd `0x06` here is
  ResetDevice (slot 32, 1 payload byte) — **DANGER, never send**
  (`decompiled`, [oem/handshake.md](../../docs/protocol/oem/handshake.md)).
- `SendCMD` = `FUN_004865d0` — single-packet-count read builder:
  sends one packet, then collects replies until count/index complete
  (`FUN_00485fa0` filters by cmd byte, rejects index-0x80/CRC-flagged
  and repeats). `SendCMD_3632` = `FUN_00487070` is the NT-style variant
  (1000 ms timeouts, CRC-flag `0x80` on cmd byte).
- Helpers: `FUN_00486f40` = overlapped `WriteFile(...,0x14,...)` with
  timeout/retry (logs `SendData_3632 …`); `FUN_00486dd0` = overlapped
  `ReadFile(...,0x14,...)`; `FUN_00485fa0` = reply matcher;
  `FUN_00486d80` = checksum (sum bytes 0..18, four-way unrolled).

Correction — the `0x490xxx` functions are **not** wireless-side
accessors for the dongle. They are `CDevG5MS` (mouse, type `0x8805`)
methods on 520-byte report-`0x09` feature reports (byte 1 = checksum,
byte 2 = cmd; the F75 classes have stubs in these slots). Cmd
*numbering* is shared across classes; the framing is not. The list,
kept for the mouse class only: generic `FUN_0048f540`, then
`0x0048f870` cmd `0x41`, `0x0048fb80` cmd `0x43` (GetMacro — the F75
dongle macro read is `FUN_00486980` → `FUN_004865d0`, same cmd byte
`0x43` in the 20-byte frame; `decompiled`,
[oem/macros.md](../../docs/protocol/oem/macros.md)),
`0x0048fe60` cmd `0x44` (GetLED), `0x00490170` cmd `0x4a` (GetOnBoard),
`0x004903e0` cmd `0x88` (GetRealData), `0x00490680` cmd `0x05`
(GetPassword/identity — cf. model-ID `0x05` in `docs/protocol/wireless.md`),
`0x004908c0` cmd `0x09` (GetPower — slot 8 of `CDevG5MS` only; on the
F75 dongle cmd `0x09` is the palette-table *set*, and there is no
GetPower slot: status is slot 31, cmd `0x4a`),
`0x00490b00` cmd `0x07` (GetOnline — cf. the first cmd `0x07` in the
wireless doc). Reply matching there waits on an event and checks byte
2 (cmd) and a CRC accumulator at `this+0x293`, with 3 retries. The
F75-relevant dongle equivalents are the `CDev3632` methods
(`FUN_00487070`, `FUN_004865d0`, `FUN_00486c10`, …) in the 20-byte
frame above.

## 5. Wired-only variant (separate program, for completeness)

Installer: Inno Setup 6.1.0. Payload under `app/` (135 files):

- `DeviceDriver.exe` (1,551,224 bytes,
  SHA-256 `2a4350b062937f3d7cbcb0253791e6538f177f8d49ac1fa7f27151f0961b58fb`):
  native MFC (ships `mfc140u.dll`/`msvcp140.dll`/`vcruntime140.dll`),
  statically linked SQLite, REA: 5,404 procedures, `managed: false`.
  HID open path uses `HidD_GetAttributes/GetPreparsedData/GetFeature/
  SetFeature`, `CreateFileW`, writes to `\\.\vhidflt`.
- `XYUI.dll` (973,824 bytes, UI toolkit) + `XYUI.lib`, `DeviceDriver.lib`.
- `config.xml` — device line: `name="AULA F75 有线单色光" layout_file="KB-K102"
  type="101" vid="1A2C" pid="9407"`, software version `1.0.3.4`.
- `layouts/KB-K102.xml` — 105 `<key>` rows (`code`, `key_index`,
  `light_index`, `rect`, `row_col`), `<light>` block: modes 1–22
  (names 501–521, 100), `brightness_max=5`, `speed_max=5`,
  `default_mode=5`, `show_sleeptime=0`.
- `db/lightlayer_v1.data` (16 KiB binary, unknown format).
- `language/{1033,2052}.lan` — UTF-16LE INI-like string tables.
- `driver/{x86,x64}/` — `vhidflt.sys` filter driver + `DPInst`/`devcon`
  installers, `WdfCoinstaller01009.dll`. Kernel driver; list only,
  never install.
- `firmware/700N(0X3B4F)defineV9_20230316.exe` (4,143,544 bytes,
  SHA-256 `728f97e5914c0ab5c7fe426329150999d43b71d637639406a707a7b331fdedd2`)
  — firmware updater referenced by `KB-K102.xml`. **List only; never
  run, never use to flash.**
- `font/OpenSans-*.ttf`, `skins/theme1/**` PNGs.

Its protocol, if ever needed, starts at the `HidD_SetFeature` xref in
`DeviceDriver.exe` (REA-analyse that build separately; addresses above
are tri-mode only). It does not describe the `258a:010c` / `3554:fa09`
devices.

## 6. Data files worth a later worker's time (tri-mode)

| File | What it is |
|---|---|
| `app/Dev/kb/1/KB.ini` | The device database entry: VID/PID (both transports), `Fw`, `Psd`, effect/speed/light/sleep tables, `MatrixLen=128`, 81 key records + `[FN1]` layer. |
| `app/Cfg.ini` | App-level config: title, `Ver=0x200`, app dir `BYCOMBO4`, `MacLayout=1`, UI colours, language list. |
| `app/Text/{en,sc,Korean}/text.xml` | 287 UI strings each (UTF-16LE). Feature vocabulary: `tc_kb_led*` effect names, `tc_msg22/23` Brightness/Speed, `tc_msg34/49` wireless sleep, `tc_msg54` Debounce, `tc_ms13` Polling Rate, `tc_msg5` Battery, `tc_music_mode1..11`. |
| `app/Dev/kb/*/Cartoon/*.txt`, `ET/*.txt` | ANSI/GBK per-key **preview animation** definitions: rows of key names (`esc,~,tab,…`) with optional `:R,G,B` anchors. These define movement groups for effects (breath, fixon, wheel, flower, stream, audiobar, happy, rotate), not wire bytes. |
| `app/Dev/kb/*/keyimg.png` | Keyboard image the UI draws key rects over (rects come from `KB.ini`). |
| `app/skins/mak.skn` | Binary skin pack (520 bytes) for the skinned dialog toolkit. |
| `app/skins/fun55x55/*.png` | Assignable-function icons: media keys, mouse buttons, and `adv_*` commands (lock, sleep, task manager, zoom, …) — the candidate function list for key remapping. |
| `localappdata/BYCOMBO4/lang.ini` | Written at install; language selection. |

## 7. Prioritised decompilation sub-tasks

Each sub-task: static REA/Ghidra only, no execution, no device writes.
Target binary unless stated otherwise:
`$WORK/oem/unpacked/current/app/OemDrv.exe`
(SHA-256 `169d8279…45e34e`, base `0x400000`). Deliverable per task: a
`docs/protocol/` addition with evidence label `decompiled`, plus the
exact byte layout. Addresses below were verified in this pass.

Status: tasks 1, 3, 4, 5, 6 and 7 are done — see
`docs/protocol/oem/{handshake,keymap,macros,settings,status-and-knob}.md`;
where a start pointer below conflicts with those notes (the `0x490xxx`
functions in tasks 1/4/6 are mouse-class, `[KEY]` in task 3 is
`FUN_00412390`), the `oem/` notes and the §4 corrections above win.

1. **Device detection and handshake.** Start: `FUN_0048b120`
   (`CDevG5KB::FindHIDDevice`), `FUN_0048c550` (cmd `0x82` Psd read),
   `FUN_0040c530` (`OnNewDongle`), `FUN_0046cb90` (device lookup),
   watcher at `0x40bcc0`. Answer: enumeration filters (usage page/report
   lengths per Fw), Psd comparison, what `0x05`/`0x07`/`0x09` return on
   the wireless side (`0x00490680`, `0x00490b00`, `0x004908c0`), and
   whether cmd `0x07` must precede colour writes. Cross-check
   `docs/protocol/wireless.md` (model ID `0x05`, byte 10 = `0xcd`).
2. **LED effects, brightness, speed, colour.** Start:
   `FUN_0048dbc0` (`CDevG5KB::ApplySetting`, flags `0x10/0x20/0x40`),
   `FUN_0048e6c0` (`AccessData_Page`), wrappers §4.3 (`0x84` GetLED,
   `0x88` GetRealData, `0x8a` GetLedRgbTab), `FUN_004862f0`/
   `FUN_004865d0` (wireless builder), `KB.ini` `LedOpt1..20`,
   `Light/LightHW`, `Speed/SpeedHW`, `DefLedIndex`, `LedMask`, and the
   `tc_kb_led1..20` names. Answer: effect-id mapping (UI index →
   `LedOpt` hardware byte → wire), brightness/speed hardware values,
   colour/direction fields, `0x88` sub-modes 1/2 payload assembly.
3. **Keymap (remap + FN layers).** Start: `FUN_00412720` (`[KEY]`/
   `[FN1]` parser, 0x10-byte records), `FUN_0048bc00`/`0x0048b9b0`
   wrappers (cmd `0x84`/`0x85` are LED/macro; find the matrix accessor
   among `FUN_0048b4d0` callers from `ApplySetting`), `FUN_00410a70`
   (`MatrixLen`, `FnNotToSet`, key-type constants), `Text/en/text.xml`
   `tc_msg18/31/32` and `skins/fun55x55/adv_*`,`media_*` function list,
   `K81` wheel record. Answer: matrix record wire format, layer
   encoding, function-code table (keyboard/mouse/media/cmd).
4. **Macros.** Start: `FUN_0048b9b0` (cmd `0x85`), `FUN_0048fb80` (cmd
   `0x43`), `FUN_0048dbc0` macro branch (stride `0x15` records seen in
   decompile), `FUN_00410a70` (`MacroBufferSize` default `0x1000`,
   `MaxLoopCnt/MaxDelay/MaxAction`), strings `InitByMacro`,
   `keyinfo_to_hardware_code`, `StMacro_To_HdMacro`,
   `tc_macro_msg1..24` (cycle times/until-release/until-key, X/Y move,
   delay, holding time). Answer: macro record format, buffer layout,
   loop/delay encoding, per-key macro-id assignment.
5. **Settings: polling rate, sleep, debounce.** Start: `FUN_00410a70`
   (`SleepUI/SleepHW` lists, `ShowDebounce=0x04000101`,
   `ShowSleep`/`ShowPower` gates), `FUN_0048dbc0` config save/load
   (`0x5a 0xa5` header), `tc_msg34` (wireless sleep), `tc_ms13`
   (Polling Rate), `tc_msg54`/`tc_ms23` (Debounce). Answer: config
   blob layout (the `Cfg(Load)/Cfg(Save)` 0x80-byte struct),
   sleep-timer UI→hardware mapping, polling/debounce fields.
   `ShowPower=0` in the F75 rows: verify whether battery is read at
   all on this device.
6. **Battery/status reads.** Start: `0x004908c0` (cmd `0x09`,
   "GetPower failed"), `0x00490680` (cmd `0x05`), `tc_msg5` (Battery),
   `tc_msg3` (Firmware version). Answer: reply layout for power/
   firmware/status, and whether the F75 (`ShowPower=0`) populates it.
7. **Knob / wheel.** Start: `K81` record in all three `KB.ini` files
   (type `0x09`, extra `0x0700001d`, led index 84), `KnobIndex` and
   `WheelMode` keys in `FUN_00410a70`, `nWheelMode` log string,
   `Wheel` naming in `[KEY]`. Answer: whether the knob is a matrix
   position, a separate report, or unimplemented in this build.
8. **Wired-only variant (separate, low priority).** Target:
   `$WORK/oem/unpacked/wired-1.0.3.4/app/DeviceDriver.exe`.
   Start: `config.xml` (`1a2c:9407`, type 101), `layouts/KB-K102.xml`
   (modes 1–22, brightness/speed max 5), `HidD_SetFeature` xrefs.
   Only relevant if the wired-only board is ever in scope; do not
   conflate its VID/PID or packet sizes with the tri-mode devices.

## 8. Caveats

- Ghidra function boundaries above are a decompiler's; a few are
  split or merged (e.g. the nine report-`0x09` accessors share one
  inlined body pattern and should be read as one template with
  different cmd bytes).
- The `0x23c` wireless-delegate vtable offsets (+0x54…+0x74) are from
  the wired wrappers; the corresponding `CDev3632` methods
  (`GetLED`, `SetMatrix`, … log strings in §3) are the other ends of
  those slots. Reconciling the two vtable halves is part of sub-task 1/2.
- `Cmd 0x88` — resolved (`decompiled`,
  [oem/handshake.md](../../docs/protocol/oem/handshake.md)): wired
  `0x88` is a *read* request (GetRealData, `FUN_0048c080`); dongle
  `0x88` is the realtime *write* (slot 14). Same byte, opposite
  direction, different framing. Wired realtime write is cmd `0x08`.
