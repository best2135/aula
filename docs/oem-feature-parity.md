# OEM feature parity inventory (F75 tri-mode)

The complete list of features the Linux app must match to reach parity with
the OEM Windows app (`OemDrv.exe`, MFC, base `0x400000`). This is a
checklist for the app team, not a protocol spec: byte layouts live in
`docs/protocol/`.

Sources, all read statically:

- `Text/en/text.xml` (UTF-16LE): 287 entries, 277 unique IDs `data`.
  `tc_yun1`..`tc_yun10` are defined twice with different values `data`.
  Empty values: `tc_web`, `tc_cmd10`, `tc_ms24`, `tc_kb_led21`,
  `tc_kb_led22`, `tc_music10`, `tc_yun48` `data`.
- `Cfg.ini` (app-global `[OPT]`) and `Dev/kb/{1,wired,F75KR}/KB.ini`
  (per-device `[OPT]`, `[KEY]`, `[FN1]`) `data`.
- `skins/fun55x55/*.png`, `skins/navi50x50/*.png`, `skins/icon18x18/*.png`
  icon names `data`.
- `OemDrv.exe` decompiled functions, cited by address `decompiled`.
- Existing docs: `docs/protocol/wireless.md`, `docs/protocol/wired.md`,
  `docs/protocol/keycodes.md`, `research/oem-software/inventory.md`,
  `research/captures/openrgb-f99/README.md`.

Labels: `data` (data files), `decompiled` (function address cited),
`documented` (already in `docs/protocol/`), `being decompiled` (parallel
work areas: handshake, lighting, keymap, macros, settings, status/knob,
device data), `unknown`.

F75 here means the tri-mode board: `Dev/kb/1` (`Psd=3,0,0,0,0,cd`,
wireless `3554:fa09`, wired `258a:010c`, `Fw=24`). The `wired` and
`F75KR` KB.ini entries differ only where noted.

## Parity table

| Feature | OEM screen (strings / dialog) | F75 supported | Protocol command | Doc status |
|---|---|---|---|---|
| Handshake / model ID | Main window on connect; no string | Yes. Wired: usage page `0xFF00`, report `0x06`, 520 B, `Psd` match `decompiled` `FUN_0048b120`, `FUN_0048c550`. Wireless: dongle watcher, `OnNewDongle` `FUN_0040c530` `decompiled` | Wired `0x82` (Psd `data`/`related`); wireless `0x05` model `0xcd` (`confirmed`), `0x07` hello, `0x0a` event (`capture`) | documented `wireless.md`; being decompiled: handshake |
| Device info (model, firmware version, software version) | Settings dialog `tc_msg2`, `tc_msg3`, `tc_msg4`, `tc_msg45`; `CSettingKBDlg` log at `0x4660d6` `decompiled` | Yes, read-only text | Model via `0x05`/`0x82` above; firmware version field unknown | documented (model); being decompiled: status/knob |
| Battery level | Settings dialog `tc_msg5` | **No (UI)**. `ShowPower=0` in all three KB.ini `data`, parser default 0 `decompiled` `FUN_00410a70`. The device does answer battery (`confirmed` in `wireless.md`), the OEM screen just hides it | Wireless `0x4a` get status (battery %); wired-side cmd `0x09` GetPower `decompiled` `FUN_004908c0` | documented `wireless.md`; being decompiled: status/knob |
| Lighting effects, 20 modes | LED dialog `tc_kb_led1`..`tc_kb_led20` (Fixed_on … Self-define, OFF); loader `FUN_0042d630` references `tc_kb_led%d` `decompiled`; hardware table `LedOpt1`..`LedOpt20` in KB.ini `data` | Yes. `ShowLED` default 1, absent in KB.ini `decompiled`; `ShowEffect` default `0xffffff` (all-bits mask), `;ShowEffect=0` commented out `data` | Wireless set LED settings `0x04`, get `0x44`; wired write config / read config (inventory §4.3 `0x84` GetLED, write side via `FUN_0048dbc0` flags) | documented `wireless.md` (128 B block, slots at `0x3a`); being decompiled: lighting (UI index → `LedOpt` hw byte → wire) |
| Brightness / speed / colour / multicolour per effect | LED dialog `tc_msg22` Brightness, `tc_msg23` Speed, `tc_msg24` Color, `tc_msg25` Colourful; lists `Light`/`LightHW` 0–9, `Speed`/`SpeedHW` 0–4 in KB.ini `data` | Yes | Same `0x04`/`0x44` block: slot byte 0 brightness, byte 1 high nibble speed, low nibble colour index 0–6 / 7 = multicolour (`third-party`, layout `confirmed`) | documented `wireless.md`; being decompiled: lighting |
| Custom per-key colour ("Self-define", mode 21) | LED dialog + colour dialog `tc_kb_led19`, `tc_msg14` Custom color, `tc_kb3` Color group, `CKBColorDlg`; hex field gated by `ShowColorHEX` default 1 in Cfg.ini `decompiled` `FUN_0040e2d0` | Yes. `LedOpt19=21,...` `data`; custom flag byte `0x09` in LED block (`confirmed` layout) | Per-key colours get `0x42` / set `0x02` (378 B planar RGB); wired read colour table `0x8a`, write `0x0a` (`inferred` in `wired.md`) | documented `wireless.md`; being decompiled: lighting |
| RGB palette table (colours effects cycle through) | Colour picker in LED dialog; no dedicated string | Yes | Get `0x49` / set `0x09`, 490 B = 23 palettes × 7 colours + 7 B trailer (`confirmed` size/trailer) | documented `wireless.md`; being decompiled: lighting (palettes 20–22) |
| Realtime / preview streaming (host-generated frames) | LED dialog preview; `ReactionEffect=0` in Cfg.ini `data` | Yes | Wireless `0x88` realtime, sub-modes 1 (per-LED groups) / 2 (solid), fire-and-forget, ~990 ms resend of last frame (`capture`). Wired direct stream `0x08` (`related`) | documented `wireless.md`, `wired.md`; being decompiled: lighting (which preview paths stream vs. stay on screen) |
| Key remap, normal layer | Key dialog `tc_msg18` Key assignment, `tc_msg28` Commands, `tc_msg29` Keyboard, `tc_msg32` Key combination, `tc_msg33`; `CKeyDlg` | Yes | Wireless matrix get `0x41` / set `0x01`, sub-mode 0 (504 B, 126 × 4 B entries); wired keybind blob `0x03` (`inferred` only) | documented `wireless.md` + `keycodes.md`; being decompiled: keymap |
| Fn layer (FN1) | Key dialog layer tabs `tc_kb6` FN1; `[FN1]` sparse overrides in KB.ini `data` (e.g. Fn+W = `07 00 00 18` Windows mode) | Yes | Matrix sub-mode 1 (`confirmed` echo) | documented; being decompiled: keymap |
| FN2 layer | Key dialog `tc_kb7` FN2 | **No**. String exists, parser can read `[FN2]` `decompiled` `FUN_00412720`, but no F75 KB.ini ships an `[FN2]` section `data` | Would be matrix sub-mode 2+ if present; not on F75 | being decompiled: device data |
| Assignable functions per key: keyboard combo, media, mouse buttons, system commands, disable | Key dialog pickers: `tc_PL`…`tc_kbmedia_*` (media), `tc_click`…`tc_dclick` (mouse), `tc_cmd1`..`tc_cmd13` (Close window … Reset), `tc_key_off` Disable; icons `skins/fun55x55/{media_*,ms_*,adv_*}.png` `data` (adv: lock, lockwin, sleep, task, desktop, run, undo, save, zoom, reset, disable, wakeup) | Yes | Matrix entry types: `0x00` keyboard (mod + usages), `0x01` mouse, `0x02` media, `0x07`/`0x08` special, `0x00…` disabled. Full value tables in `keycodes.md` (`third-party`, factory layer `confirmed`) | documented `keycodes.md`; being decompiled: keymap |
| Reset single key to default | Key dialog `tc_kb13` Reset Key, `tc_kb9` Default | Yes (app-side: restores KB.ini/`[FN1]` factory entry for that key) | None (value carried by next matrix write `0x01`) | documented (encoding); being decompiled: keymap |
| Macros: record, edit, cycle modes, delay, X/Y move | Macro dialog `tc_macro_msg1`..`tc_macro_msg24` (`decompiled`: `tc_macro_msgN` literals referenced from `FUN_00450730`), `CMacroDlg` | Yes. `ShowMacro` default 1, absent in Cfg.ini `decompiled` `FUN_0040e2d0`; macro buffer default `0x1000`, `MaxLoopCnt`/`MaxDelay`/`MaxAction` parsed `decompiled` `FUN_00410a70` (inventory §4.1/§7.4) | Wired GetMacro cmd `0x85` `decompiled` `FUN_0048b9b0`; wireless-side cmd `0x43` `decompiled` `FUN_0048fb80`; matrix entry type `0x03` references macro by id. Record wire format not yet decoded | being decompiled: macros |
| Macro import / export files | Macro dialog import/export icons `icon18x18/{import,export}_*.png`, `tc_msg40`, `tc_msg41` `data` | Yes | None (file format below; applied via macro write above) | decompiled here: `FUN_0043e5a0` export, `FUN_0043e7a0` import |
| Profiles in app (create, copy, rename, delete, switch) | Main/profile bar `tc_msg26`, `tc_msg27` Profile, `tc_msg39` Rename, `tc_msg42` Copy; icons `icon18x18/{new,copy,rename,del,save}_*.png` `data` | Yes (app-side list; device holds one active profile at a time, see behaviours) | None directly; applying a profile writes LED/matrix/colour/macro blocks | decompiled here (`profile.dct` below) |
| Profile import / export files | Profile bar `tc_msg40` Import, `tc_msg41` Export `data` | Yes | None (`.bcf` format below) | decompiled here: `FUN_00423940` import, `FUN_00423f20` export (keyboard); near-identical pair `FUN_0042ab30`/`FUN_0042b100` for mouse devices |
| Restore factory settings (whole device) | Settings dialog `tc_msg21`, confirm `tc_msg17`, button `tc_restore` (referenced in `FUN_00450730`) `decompiled` | Yes (user-triggered only) | Wireless cmd `0x06` (1 payload byte, no reply waited) `decompiled` `FUN_004862f0` via `FUN_00486bd0`; wired cmd `0x11` `decompiled` `FUN_0048c4b0`. Also Fn+Esc factory entry `07 00 00 04` in `[FN1]` `data` | decompiled here (command bytes); being decompiled: settings |
| Sleep timer (wireless idle sleep) | Settings dialog `tc_msg34`, `tc_msg49` Sleep, unit `tc_msg36`/`tc_msg37` | Yes (tri-mode). `ShowSleep` default 1 `decompiled`; `SleepUI`/`SleepHW` lists present in `Dev/kb/1` and `F75KR`, **absent in `wired`** `data`, so the wired KB entry has no timer list | LED settings block offset `0x18`, raw = seconds/30 (`confirmed` value 2 = 60 s) | documented `wireless.md`; being decompiled: settings |
| Debounce | Settings dialog `tc_msg54` Debounce; tip `tc_debounce_tips` in binary `decompiled` | Yes. `ShowDebounce=0x04000101` in all three KB.ini `data` (packed value; bit meanings being decoded by settings worker) | In the 128 B config blob (`0x5a 0xa5` header check in `FUN_0048dbc0`, inventory §7.5); exact offset unknown | being decompiled: settings |
| Polling rate | `tc_ms13` Polling Rate | **No**. Mouse-only string (`tc_ms*` block, mouse dialogs); no polling key in KB.ini or in the KB parser `decompiled` `FUN_00410a70` | — | decompiled here (absence) |
| Music / audio-reactive lighting | Music dialog `tc_music1`..`tc_music9`, modes `tc_music_mode1`..`tc_music_mode11`; `CMusicDlg::StartMusic` `decompiled`; mode names loaded by `FUN_00449050` (`tc_music_mode%d`, loop of 10) `decompiled` | Yes, ambiguous gate: `ShowMusic` default 1, absent in KB.ini `decompiled`, but `MusicUI` and `MusicMask` also default 0/absent, and `LightBarMusicCmd` default 0 — which of these actually enables the screen on F75 is unconfirmed (see Contradictions) | Unknown. Streamed frames presumably `0x88` (F99 sound-wave capture shows OEM streaming per-key colours to music, `capture`); `SendMusicData`/`Set music real data failed` strings exist `decompiled` | unknown; being decompiled: lighting |
| Knob / wheel | No knob screen; `[KEY] K81` Wheel record (zero rect, type `0x09`, extra `0x0700001d`, LED index 84) `data` | Partially. Knob is matrix index 84 (`07 00 00 1d` factory, `confirmed` readback). `KnobIndex` absent in KB.ini (parser default empty) and `WheelMode` default 0 `decompiled`, so no configurable knob UI on F75 | Matrix entry at index 84; any separate knob report unknown | documented (factory entry); being decompiled: status/knob |
| Game highlight keys ("Gaoshou") | No dedicated string; `tc_game1`..`tc_game5` are `FN+1`..`FN+5` `data` | Yes (data-driven). `GaoshouIndex=18`, `GaoshouGroupNum=1`, `GaoshouKey1`=Esc,W,A,S,D,Up,Down,Left,Right (VK codes), `clrGaoshou=255,0,0` in KB.ini `data`; applied during profile conversion `FUN_0046d9a0` (`Error Value: GaoshouKey...`) `decompiled` | Per-key colours / LED settings via profile write | decompiled here (data); being decompiled: lighting |
| Cartoon preview groups | LED dialog preview (no string) | Yes (host-side only, see behaviours) | None | decompiled here |
| ET (effect theatre) groups | Music/preview routines (no string) | Yes (host-side only, see behaviours) | None (frames it helps compute go out as `0x88`) | decompiled here (loader); mode mapping unknown |
| Cloud sharing centre (profiles online) | Share dialog `tc_yun1`..`tc_yun48`, login/register `tc_yun12`..`tc_yun32`; `CShareDlg`, `CLogOnDlg` | **No**. `EnableYun=0` in Cfg.ini `data`, parser default 0 `decompiled` `FUN_0040e2d0` | HTTPS to a hard-coded host (`queryprofile.php`/`submitprofile.php` strings `decompiled` `FUN_00417a50`); no HID | decompiled here (gate + endpoints as facts) |
| Firmware / driver update prompt | Settings `tc_update1`..`tc_update8`, `tc_msg51` Upgrade; `FwVerNeedToUpdate` commented out in KB.ini (`;FwVerNeedToUpdate=0x10ff`) `data` | **No** for this KB entry (gate commented out, parser default absent). Repo rule: never implement flashing | Firmware update commands must never be sent (AGENTS.md) | data (gate); do not implement |
| Language selection | Settings/global `tc_msg10`, `tc_msg46` Language; Cfg.ini `Lang1..3` (English, 简体中文, 한국어); `lang.ini` under `BYCOMBO4` `data` | Yes (app-side, 3 languages shipped) | — | data |
| Close-to-tray / autorun / exit-on-plug-out | Settings/global `tc_msg6`..`tc_msg11`, `tc_msg20` auto-check updates, `tc_msg47` Startup | Yes (app-side). Cfg.ini keys absent, so parser defaults apply: `TrayIcon` default 2, `ExitOnPlugOut` default 1, `GoWithNoDev=0`, `ApplyNow=0` in Cfg.ini `data`/`decompiled` | — | data/decompiled (defaults); field use being decompiled: settings |
| "Press FN+W for Windows mode" tip | `tc_tap_tips`; also `tc_debounce_tips` | **No (tip)**. `ShowTapTip` default 0, absent in KB.ini `decompiled`. The FN+W Windows-mode entry itself exists in `[FN1]` (above) | — | decompiled here (gate) |
| Side-LED strip dialog | `tc_kb_side%d`, `tc_kb_side_led%d` formats; `CLedKBSideDlg` | **No**. `ShowSideLED` default 0, absent in KB.ini `decompiled`; keys `LedOpt%d`/`SideLedOpt%d` parsed by `FUN_00410a70` (inventory §4.1) | — | decompiled here (gate) |

## App behaviours

### Profiles: where they live, how many

- Profiles are **app-side files**, not device slots `decompiled`.
  On save (`FUN_0046e250`) the app writes the profile list to
  `profile.dct` in a per-device sub-directory of its app-data folder:
  a 4-byte word (current profile id; written from profile `+4`),
  then each profile as a fixed `0x33fc` (13,308) byte `ST_PROFILE`
  blob, skipping empty slots (profile `+4 == 0`) `decompiled`.
  On load (`FUN_0046e0c0`) it reads the 4-byte word, then loops
  reading `0x33fc` chunks until EOF; the current profile is then
  picked by id, falling back to the first entry (`FUN_0046e040`,
  `FUN_0046e090`) `decompiled`.
- No fixed profile count in this format: the list is length-driven
  (file size), and the UI exposes create/copy/rename/delete
  (`tc_msg39`..`tc_msg42`, `icon18x18/*`) `data`/`decompiled`.
  The **device** holds one active configuration: applying a profile
  writes its LED settings, matrix, colours and macros to the device
  (the `ApplySetting` paths). There is no on-device profile-bank
  command in `wireless.md`.
- `ST_PROFILE` size is confirmed in code (`sizeof(ST_PROFILE)` log
  in the cloud-download path `FUN_00417a50`, `0x33fc` in
  load/save/export) `decompiled`. Known fields: dword 0 = magic
  `0xFCAA1245` (bytes `45 12 aa fc`, checked on import and on cloud
  download `FUN_00423940`, `FUN_00417a50`); dword at `+4` = profile
  id; wide name at `+8` (import truncates to 19 wchars, export uses
  it as the default `.bcf` filename) `decompiled`. The macro
  collector `FUN_00424190` scans the matrix area (4 layers × 144
  entries × 4 B starting at profile `+0x3c`) for macro references
  `decompiled`. The remaining internal layout (LED block, colours,
  palette, settings) mirrors the device blocks but is not yet fully
  field-mapped; treat as unknown until the lighting/keymap/settings
  workers land.

### Import / export file formats

Profile export/import (`.bcf`, filter `bcf(*.bcf)|*.bcf`):

- Export `FUN_00423f20`: writes one `ST_PROFILE` (`0x33fc`), then
  for each macro the profile references (collector `FUN_00424190`):
  the macro blob, `0x68` header + `count × 0x0c` records, count at
  blob `+0x58` `decompiled`.
- Import `FUN_00423940`: reads `0x33fc`, checks dword 0
  (`0xFCAA1245`), then reads macro blobs (`0x68` header, dword 0
  must be `0xFACB99A2`), each `count × 0x0c + 0x68` bytes
  `decompiled`. A mouse-device twin pair (`FUN_0042ab30` import,
  `FUN_0042b100` export) writes the same `.bcf` shape.
- Macro record internal format (12-byte records: key/action/delay
  fields) is being decompiled by the macros worker; only the
  container sizes/magics above are settled here.

Macro import/export (`.mcr`, filter `mcr(*.mcr)|*.mcr`):

- The file is one macro blob (`0x68` header + `count × 0x0c`
  records, magic `0xFACB99A2` at dword 0 of the plaintext),
  **obfuscated**: export (`FUN_0043e5a0`) transforms each 8-byte
  block with a 32-round TEA/XTEA-style function (`FUN_00470fe0`)
  before writing; import (`FUN_0043e7a0`) applies the inverse
  (`FUN_00471050`) then checks the magic, else "This is not a
  macro file" `decompiled`. Key material lives in the binary;
  not reproduced here.
- App-internal macro store `mac.dct` (not a user format): repeated
  `0x58`-byte node headers (magic `0xA8B83333`) followed by the
  macro blob when present; load `FUN_0046d6b0`→`FUN_0046d3e0`,
  save `FUN_0046d820`→`FUN_0046d750` `decompiled`. The `0x58`
  header is the in-memory tree node (folder/id/name fields not
  yet mapped).

Other app files (all under the app-data/`BYCOMBO4` area):

| File | Format | Evidence |
|---|---|---|
| `profile.dct` | `[u32 current id][ST_PROFILE × n]`, per device | `decompiled` `FUN_0046e0c0`, `FUN_0046e250`, path built at `0x465900` |
| `mac.dct` | `[0x58 header][macro blob]` repeated | `decompiled` above |
| `gSetting.dct` | 84-byte (`0x54`) global settings struct; defaults set in `FUN_0046e350` (several `1`s, a `0xff00`, then `0xffffff` colour words) | `decompiled` `FUN_0046e3d0` load, `FUN_0046e4d0` save |
| `Register.dct` | Cloud login data; only reachable with `EnableYun=1` | string `%sRegister.dct` `decompiled` |

### What the app does on connect

1. Enumerate by VID/PID + `Fw` + usage page/report size per KB.ini,
   read and compare the 6-byte `Psd` (wired cmd `0x82`; wireless
   device lookup by VID/PID + Psd, type word `0x3632` builds the
   wireless object) `decompiled` (inventory §4.2).
2. Wireless opening sequence seen in captures and consistent with
   `wireless.md` `confirmed`/`capture` replies: `0x07` hello,
   wait for the `0x0a` link notification, then `0x05` model query.
3. It reads the device blocks (LED settings, matrix, colours,
   palette; wired equivalents `0x84`/`0x85`/`0x88`/`0x8a` in
   inventory §4.3) and then **writes back**: the F99 capture shows
   `0x44` read → `0x04` write differing only at stream offset 10
   (the LED mode byte, set from the current app profile) → `0x02`
   colour write (`capture`, sibling F99, not yet captured on F75).
   So connect is read-then-apply-current-profile, not read-only.
4. No evidence that factory defaults are written on connect: the
   capture write-back equals the read block except the mode byte.
   First-run creation of a default profile (no `profile.dct`) was
   not traced; mark unknown.
5. Asleep/disconnected device surfaces `tc_msg44`; busy/error on
   apply surfaces `tc_msg53` `data`.

### Cartoon and ET files

- `Dev/kb/<dev>/Cartoon/*.txt` (F75: `breath_unit`, `fixon_unit`,
  `wheel_unit`; F75KR adds `flower`, `rotate`, `stream`) and
  `Dev/kb/<dev>/ET/*.txt` (`audiobar`, `flower`, `happy`,
  `stream_h`) are ANSI/GBK text: lines of comma-separated key
  names, colon-separated groups in ET, optional `:R,G,B` colour
  anchors `data`.
- They are **host-side preview groups, not streamed files**
  `decompiled`: the Cartoon loaders `FUN_00430ba0`/`FUN_00430ea0`
  parse `<dev>\Cartoon\<file>` into key-group tables (max 25–26
  groups, 30 keys per group); their only caller is the LED preview
  builder `FUN_00430260` (called from `FUN_0042f250`/`FUN_0042f560`),
  which switches on the hardware effect byte and runs the
  `FUN_00477xxx`–`FUN_0047cxxx` software preview calculators into
  an on-screen colour buffer — no HID writes in these functions.
  The same `FUN_004786a0` parser is reused for ET.
- ET files are loaded inside the large music/effect routine
  `FUN_0047f250`, which references `%sET\%d` plus the four named
  files (`flower.txt`, `stream_h.txt`, `audiobar.txt`,
  `happy.txt`) `decompiled`. Exact mode→file mapping is unknown.
  Whatever frames these groups help compute leave the host as
  ordinary per-key colours (`0x88` realtime or the `0x02` block);
  no Cartoon/ET bytes are sent to the keyboard.

## Gated-off features (in the binary/strings, not for F75)

| Feature | Strings / dialog | Why off on F75 |
|---|---|---|
| Cloud sharing centre + login | `tc_yun1`..`48`, `CShareDlg`, `CLogOnDlg` | `EnableYun=0` in Cfg.ini `data` |
| Battery readout in UI | `tc_msg5` | `ShowPower=0` all KB.ini `data` (device itself answers `0x4a`) |
| Side-LED strip | `tc_kb_side*`, `CLedKBSideDlg` | `ShowSideLED` default 0, absent `decompiled` |
| FN2 layer | `tc_kb7` | No `[FN2]` section in any F75 KB.ini `data` |
| Polling rate, DPI stages/lock/loop, triple-click, fire key, XY-independent DPI, pointer precision, scroll speed, double-click speed, mouse sensitivity, mouse LED effects (`tc_ms_led1`..`10`) | `tc_ms1`..`tc_ms23`, mouse dialogs (`CDpiDlg`, `CFirekeyDlg`, `CLedMSDlg`, `CKeyMSDlg`) | Mouse devices only (`CDevG5MS`); keyboard KB.ini/parser have no such keys `decompiled` |
| Firmware/driver self-update | `tc_update1`..`8` | `FwVerNeedToUpdate`/`ForceUpdate` commented out `data`; `UpdateByLocal=0` in Cfg.ini. Never implement flashing |
| FN+W tap tip | `tc_tap_tips` | `ShowTapTip` default 0, absent `decompiled` |
| Auto-detection highlight | `tc_kb14` Automatic detection | `ShowAutoDetect` default 0, absent `decompiled` |
| Web button | `tc_web` (empty) | Empty string `data` |

## Contradictions and open conflicts

- **Music gate is ambiguous.** `ShowMusic` defaults to 1 when
  absent `decompiled`, which suggests the music screen shows on
  F75; but `MusicUI`/`MusicMask`/`LightBarMusicCmd` all default
  to 0/absent in KB.ini `data`. One of these must also gate it;
  unresolved until the lighting worker traces `CMusicDlg` init.
- **Battery:** `wireless.md` documents a `confirmed` battery reply
  (`0x4a`) on a real F75, while the OEM hides battery
  (`ShowPower=0`). Parity for the screen is "hidden"; the protocol
  capability exists regardless.
- **Macros:** `keycodes.md` (from the third-party source) says a
  macro entry "displays but cannot be created". The OEM app
  clearly creates/edits macros on F75 (`CMacroDlg`, `.mcr` files,
  `ShowMacro` default 1). The limitation is the third-party
  source's, not the device's or OEM app's.
- **Duplicate strings:** `tc_yun1`..`tc_yun10` exist twice in
  `text.xml` with different values `data`; which definition the
  loader keeps is untested. Moot while `EnableYun=0`.
- **Cmd `0x88` has two meanings by transport** (already flagged in
  inventory §8): wired GetRealData read vs. wireless realtime
  LED colours. Do not merge them.
- **Sleep on wired entry:** tri-mode KB.ini carries
  `SleepUI`/`SleepHW`; the `wired` KB.ini does not `data`, so a
  wired-only F75 (same hardware, wired transport) has no sleep
  list in its OEM data file even though `ShowSleep` defaults to 1.

## Method note

Decompiled addresses are for the current tri-mode `OemDrv.exe`
(SHA-256 in `research/oem-software/inventory.md` §1). No OEM binary
was executed and nothing was sent to a keyboard for this inventory.
