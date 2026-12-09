# OEM device database (`KB.ini`): F75 entry, record formats, and audit

Evidence labels: `data` (read from a `KB.ini` file), `decompiled` (read from
`OemDrv.exe` loaders, cited by address), `confirmed` (cross-checked against
the factory matrix read back from a real F75 in `research/f75-readback.md`),
`inferred` (derived here; the derivation is stated).

Source files, outside this repo and never committed: three device folders
under `$WORK/.../app/Dev/kb/` (`1`, `wired`, `F75KR`), each with `KB.ini`
and `keyimg.png` (679×284 px, byte-identical in all three folders). `$WORK`
is the scratch OEM unpack named in `research/oem-software/inventory.md` §1.
Reproduce the key table with `python3 -I tools/parse_kbini.py <path-to-KB.ini>`.

## Which folder is the F75

| Folder | Name (`data`) | VID:PID wired | VID:PID wireless | Psd (`data`) |
|---|---|---|---|---|
| `1` | AULA F75 | `258a:010c` | `3554:fa09` | `3,0,0,0,0,cd` |
| `wired` | AULA F75 Wired | `258a:010c` | `0:0` | `3,0,0,0,0,e1` |
| `F75KR` | AULA F75 KR | `258a:010c` | `3554:fa09` | `3,0,0,0,1,91` |

The F75 this repo targets is folder `1`: wireless `3554:fa09` and Psd byte 5
`cd`. That matches the real board's model-ID reply (`confirmed`: payload
`03 00 00 00 00 cd 01...`, model byte `0xCD` at packet byte 10 in
`docs/protocol/wireless.md`). Folder `wired` is the same key table with the
wireless IDs zeroed and no sleep lists. Folder `F75KR` differs from `1` in
Psd/Name, in one key record (K75's code is `0xC4` there, `0xA3`
RightCtrl in `1`), and in the commented `KeyNotToSet` line (`…,75`).

Diffs against folder `1` are only the fields in the table above, the sleep
lists (absent in `wired`), and K75 (F75KR). All other `[OPT]` fields, all
rects and LED indices, and the whole `[FN1]` section are identical (`data`).

## Sections and loaders

`KB.ini` has three sections on the F75 (`data`): `[OPT]` (device header),
`[KEY]` (81 records, `K1`..`K81`), and `[FN1]` (35 override records).
There is no `[FN2]` section in any of the three F75 files. A `;` comment
line above a `Kn` line names the key; one record has no name comment
(K42, `]`; its VK code names it). The OEM loaders are:

| Function | Reads | Facts used here |
|---|---|---|
| `FUN_004107b0` (`decompiled`) | `[OPT]` header: `VID`, `PID`, `VID_Wireless`, `PID_Wireless`, `Fw`, `Psd` (6 values via `FUN_00460a70`), `Name`, `ShortName`, `ShowScreen` | 0x2D8-byte device struct; `Fw` selects the wired report ID elsewhere |
| `FUN_00410a70` (`decompiled`) | Rest of `[OPT]`: lists with loader defaults (below), `LedOpt%d` (24 slots), `SideLedOpt%d`, then calls the key parsers | UI/HW list pairs must have equal length or it warns (`SleepUI!=SleepHW`, `LightUI!=LightHW`, `SpeedUI!=SpeedHW`) |
| `FUN_00412390` (`decompiled`) | `[KEY]`: 8 comma fields per `Kn`; fields 0–3 and 7 parsed decimal, fields 4–6 hex | Rect array plus the default matrix record per key (conversion below); warns `Wrong matrix index value!` if the index byte is ≥ `0x90` |
| `FUN_00412720` (`decompiled`) | 3-token hex records (`type,code,extra`) for `Kn`, up to K143 | `[FN1]`/`[FN2]` overrides; same type-0x02 modifier conversion as `[KEY]` |

## `[OPT]` fields (folder `1`)

`Name`/`ShortName` are display names. Every other field present in the
file, with the loader default where `FUN_00410a70`/`FUN_004107b0` supplies
one for an absent field:

| Field | F75 value (`data`) | Meaning |
|---|---|---|
| `VID` / `PID` | `0x258a` / `0x010C` | Wired USB IDs (Sinowealth) |
| `VID_Wireless` / `PID_Wireless` | `0x3554` / `0xfa09` | 2.4G dongle IDs; `0` in folder `wired` |
| `Fw` | `24` | Firmware/transport selector (`0x18`); wired report ID formula and interface filters key on it (`decompiled`, inventory §4.2) |
| `Psd` | `3,0,0,0,0,cd` | 6-byte identity, hex list. Bytes 0–5 as read back in the model-ID reply (`confirmed`) |
| `CRC` | `1` | Byte flag, loader default 1. No checksum is computed in the wired `AccessData` path seen in inventory §4.3 (`decompiled` there); meaning on the firmware side only |
| `MatrixLen` | `128` | Loader byte, default `0x80`. Internal matrix capacity; the wire matrix block is 126 entries / 504 bytes (`confirmed`, `docs/protocol/keycodes.md`) |
| `clrKeyOv` | `255,255,255` | RGB shown for a key hovered in the UI; default white (`decompiled`) |
| `clrKeyDn` | `255,0,0` | RGB for a key pressed in the UI; default white |
| `clrKeyHasFunc` | `10,147,255` | RGB for a key that has a function assigned; default `29,69,232` |
| `KbLayout` | `0` | Layout selector byte, default 0 (`decompiled`) |
| `KbDrawType` | `0` | Board drawing type byte, default 0 |
| `SleepTime` | `300` | Sleep seconds value, default 120 (`0x78`) in the loader. Which list entry it preselects is not read in these loaders (`inferred`: 300 s is a `SleepUI` entry) |
| `ChannelMask` | `3` | Mask byte(s), default 0. Bit meanings are not decoded in these loaders |
| `ShowPower` | `0` | Battery UI gate (byte). `0` = do not show; the device still answers the status read (`confirmed` in `wireless.md`), so this gates display only |
| `ShowDebounce` | `0x04000101` | Stored as one u32 (loader default 0). Byte fields are not decoded in the loader; do not read more into it than the stored value |
| `DefLedIndex` | `10` | Default LED index byte, default 0. Presumably the key preselected in the UI (`inferred` from the name); index 10 is Z |
| `Light` / `LightHW` | `0..9` / `0..9` | Brightness UI list / hardware values, 10 entries each. Absent: UI becomes 1..20 and HW copies UI (`decompiled`) |
| `Speed` / `SpeedHW` | `0..4` / `0..4` | Effect-speed UI list / hardware values, 5 entries. Absent: 1,2,3,4 (`decompiled`) |
| `RGBIndex` | `0,1,2` | Plane order for stored per-key colours. Absent: bytes `2,1,0`; loader warns `R G B Index Error` if the three values do not sum to 3 (`decompiled`). F75 value is identity R,G,B plane order |
| `GameRGBIndex` | `0,1,2` | Same, for the game/highlight colour table; same default and warning (`decompiled`) |
| `clrGaoshou` | `255,0,0` | Colour for the Gaoshou game-key highlight group; default white |
| `GaoshouGroupNum` | `1` | Number of `GaoshouKey%d` groups, default 5 |
| `GaoshouKey1` | `1b,57,41,53,44,26,28,25,27` | Keys of group 1 as VK codes (`inferred` label: read as hex VKs this is Esc,W,A,S,D,Up,Down,Left,Right — see parser output) |
| `SleepUI` / `SleepHW` | `60..1200` s / `2..40` | Sleep-timer UI seconds / hardware raw values (raw = seconds/30). Absent UI: 30,60,90,120,180,240,300,600,900,1200 with HW = UI/30 (`decompiled`); counts must match or it warns |
| `LedMask` | `0x22120` | Stored u32, default 0. Bit meanings not decoded in these loaders |
| `GaoshouIndex` | `18` | Gaoshou effect/index byte, default −1 (`0xFF`). Meaning beyond the stored byte is not decoded here |
| `LedOpt1`..`LedOpt20` | table below | Effect table, 20 rows present (loader reads up to 24) |
| `FnNotToSet` | `0` | Byte flag, loader default 1 when absent. Present value 0 on the F75 |

Commented-out lines are not read (Windows INI comments): `;ShowEffect=0`
(loader default `0xFFFFFF`, a shown-effects mask), `;FwVerNeedToUpdate=0x10ff`
(default 0), `;ForceUpdate=1` (default 0), `;CfgVal=0x001b` (default 0),
`;KeyNotToSet=14,15,16,17,18` (default: −1 fill, i.e. no key locked) —
all `decompiled` defaults, `data` for the commented text. Folder `wired`
comments `FwVerNeedToUpdate=0x13ff` instead and has no `;ForceUpdate` line.

Fields the loader reads that the F75 file does not set, with defaults
(`decompiled`): `MacroBufferSize` `0x1000`, `MaxLoopCnt`/`MaxDelay`/
`MaxAction` 0, `SideLightNum` 5, `ShowSleep` 1, `ShowLED` 1, `ShowMusic` 1,
`MaxFnNum` `0x30`, `LayerMask` 0, `WheelMode` 0, `FnAlign` 1, `SyncKB` 1,
`SyncMask` 7, `ShowDevTy` 1, `RGB` 1, `RandomVal` 7, `KnobIndex` absent,
`NaviInx` absent (becomes 0..7), `KeyLineStart` absent, `LedParam` absent
(loader synthesises 24 slots from the Light/Speed counts).

### `LedOpt` rows

The file's own comment over the table (`data`) is
`hw effect speed light direct random color` — seven column names for the
seven values. Loader struct mapping (`decompiled`, `FUN_00410a70`): token 0
to slot byte 1, tokens 1–4 to slot bytes 0,2,3,4, token 5 to byte 5,
token 6 to byte 6 (with `0x80` normalised to 0), token 7+ packed as dwords.
Token 0 matches the firmware effect numbers in `docs/protocol/wireless.md`
(1 static … 18, 21 custom, 0 off). Tokens 5 and 6 are equal in every F75
row. Which token is speed/colour flags follows the file comment; treat the
column names beyond token 0 as `inferred` (they agree with the
third-party speed/colour offering table in `wireless.md`: rows with token 2
= 0 are Static/Custom/Off, rows with tokens 5/6 = 0/0 are Rainbow,
Windmill, Waterfall, Blossom, Custom, Off).

| Row | Values (`data`) |
|---|---|
| LedOpt1 | 1,1,0,1,0,1,1 |
| LedOpt2 | 2,3,1,1,0,1,1 |
| LedOpt3 | 3,2,1,1,0,0,0 |
| LedOpt4 | 4,19,1,1,0,1,1 |
| LedOpt5 | 5,15,1,1,0,1,1 |
| LedOpt6 | 6,13,1,1,0,1,1 |
| LedOpt7 | 7,20,1,1,0,1,1 |
| LedOpt8 | 8,16,1,1,0,1,1 |
| LedOpt9 | 9,18,1,1,0,1,1 |
| LedOpt10 | 10,5,1,1,0,1,1 |
| LedOpt11 | 11,7,1,1,0,1,1 |
| LedOpt12 | 12,17,1,1,0,1,1 |
| LedOpt13 | 13,12,1,1,0,1,1 |
| LedOpt14 | 14,8,1,1,0,1,1 |
| LedOpt15 | 15,28,1,1,0,0,0 |
| LedOpt16 | 16,30,1,1,0,0,0 |
| LedOpt17 | 17,14,1,1,0,0,0 |
| LedOpt18 | 18,29,1,1,0,1,1 |
| LedOpt19 | 21,0,0,0,0,0,0 |
| LedOpt20 | 0,0,0,0,0,0,0 |

## Key record formats

### `[KEY]` — 8 fields

`Kn=x1,y1,x2,y2,type,code,extra,led_index` (`data`; parsed by
`FUN_00412390`, `decompiled`, decimal for fields 0–3 and 7, hex for 4–6):

| Field | Meaning |
|---|---|
| `x1,y1,x2,y2` | Key rectangle in `keyimg.png`, pixels. 67 keys are 25×27 px (1u); the 13 wide keys are wider, and every key is 27 px tall (`data`) |
| `type` | `0x02` = virtual-key default (80 records); `0x09` = literal wire entry (K81 only) |
| `code` | Type `0x02`: Windows virtual-key code (Esc `0x1B`, F1 `0x70`, letters/digits ASCII, modifiers `0xA0`–`0xA5`, Fn `0xFA`). Type `0x09`: `0x01` on K81 |
| `extra` | Type `0x02`: `0` on every F75 record. Type `0x09`: the 4-byte matrix entry as written (`0x0700001D` → bytes `07 00 00 1D`) |
| `led_index` | The one index field in the file. It is both the LED index and the matrix index: colour table, both matrix layers and realtime groups are addressed by this number (`confirmed` by the readback cross-check below). There is no second index field |

Conversion of a type-`0x02` record to its wire matrix entry
(`decompiled` switch in both parsers, `confirmed` against readback):
plain keys become `00 00 00 <HID usage>` (VK→HID mapping in
`tools/parse_kbini.py`); the eight modifier VKs become `00 <mod> 00 00`
with mod bits L-Ctrl `0x01`, L-Shift `0x02`, L-Alt `0x04`, L-Win `0x08`,
R-Ctrl `0x10`, R-Shift `0x20`, R-Alt `0x40`, R-Win `0x80`; VK `0xFA`
(Fn, K76) becomes `0D 00 00 00`. Type `0x09` stores `extra` literally.

### `[FN1]` — 3 fields

`Kn=type,code,extra` (hex) for only the 35 keys whose Fn action differs
from disabled; rectangle and index come from the `[KEY]` record
(`decompiled`, `FUN_00412720`). A `[KEY]` key with no `[FN1]` line is
disabled on the Fn layer, except the Fn key itself, which keeps
`0D 00 00 00` (`confirmed`: every absent key reads `00 00 00 00` in the
factory Fn layer except LED 53). Type-`0x02` Fn lines (K14 Home, K29
Insert, K37 PrintScreen, K38 ScrollLock, K39 Pause) convert like `[KEY]`
type `0x02`. The other 30 are type `0x09` with `extra` a literal wire
entry (media usages `02 00 xx xx`, special functions `07/08 ...`, and
K4 Alt+Tab `00 04 00 2B`).

Cross-check (`confirmed` on a real F75, `research/f75-readback.md`):
converting all 81 `[KEY]` defaults by the rules above reproduces matrix
layer 0 at every LED index, and all 35 `[FN1]` entries reproduce layer 1
at their indices, with no exceptions.

## Full F75 key table

LED = matrix index (see above). `Fn1 wire` is the converted 4-byte Fn
entry. Rect is `x1,y1,x2,y2` in `keyimg.png` pixels (679×284). The last
four columns are the same rect normalised to key units (method below),
so this table is also the drawing table.

| K | Name | LED | Type | Default | Fn1 wire | Rect px | x (u) | y (u) | w (u) | h (u) |
|---|---|---|---|---|---|---|---|---|---|---|
| K1 | Esc | 0 | `0x02` | VK `0x1B` Esc, HID `0x29` | `07 00 00 04` | 30,30,55,57 | 0.00 | 0.00 | 1.00 | 1.00 |
| K2 | F1 | 12 | `0x02` | VK `0x70` F1, HID `0x3A` | `02 00 02 23` | 107,30,132,57 | 2.01 | 0.00 | 1.00 | 1.00 |
| K3 | F2 | 18 | `0x02` | VK `0x71` F2, HID `0x3B` | `02 00 01 8A` | 144,30,169,57 | 2.98 | 0.00 | 1.00 | 1.00 |
| K4 | F3 | 24 | `0x02` | VK `0x72` F3, HID `0x3C` | `00 04 00 2B` | 183,30,208,57 | 4.00 | 0.00 | 1.00 | 1.00 |
| K5 | F4 | 30 | `0x02` | VK `0x73` F4, HID `0x3D` | `00 08 00 08` | 222,30,247,57 | 5.01 | 0.00 | 1.00 | 1.00 |
| K6 | F5 | 36 | `0x02` | VK `0x74` F5, HID `0x3E` | `08 03 02 00` | 269,30,294,57 | 6.24 | 0.00 | 1.00 | 1.00 |
| K7 | F6 | 42 | `0x02` | VK `0x75` F6, HID `0x3F` | `08 03 01 00` | 305,30,330,57 | 7.18 | 0.00 | 1.00 | 1.00 |
| K8 | F7 | 48 | `0x02` | VK `0x76` F7, HID `0x40` | `02 00 00 B6` | 343,30,368,57 | 8.17 | 0.00 | 1.00 | 1.00 |
| K9 | F8 | 54 | `0x02` | VK `0x77` F8, HID `0x41` | `02 00 00 CD` | 388,30,413,57 | 9.35 | 0.00 | 1.00 | 1.00 |
| K10 | F9 | 60 | `0x02` | VK `0x78` F9, HID `0x42` | `02 00 00 B5` | 439,30,464,57 | 10.68 | 0.00 | 1.00 | 1.00 |
| K11 | F10 | 66 | `0x02` | VK `0x79` F10, HID `0x43` | `02 00 00 E2` | 477,30,502,57 | 11.67 | 0.00 | 1.00 | 1.00 |
| K12 | F11 | 72 | `0x02` | VK `0x7A` F11, HID `0x44` | `02 00 00 EA` | 516,30,541,57 | 12.69 | 0.00 | 1.00 | 1.00 |
| K13 | F12 | 78 | `0x02` | VK `0x7B` F12, HID `0x45` | `02 00 00 E9` | 555,30,580,57 | 13.71 | 0.00 | 1.00 | 1.00 |
| K14 | End | 88 | `0x02` | VK `0x23` End, HID `0x4D` | `00 00 00 4A` (VK `0x24` Home, HID `0x4A`) | 605,195,630,222 | 15.02 | 4.29 | 1.00 | 1.00 |
| K15 | Grave | 1 | `0x02` | VK `0xC0` Grave, HID `0x35` | `07 00 00 08` | 31,81,56,108 | 0.03 | 1.32 | 1.00 | 1.00 |
| K16 | 1 | 7 | `0x02` | VK `0x31` 1, HID `0x1E` | `07 00 00 05` | 70,81,95,108 | 1.04 | 1.32 | 1.00 | 1.00 |
| K17 | 2 | 13 | `0x02` | VK `0x32` 2, HID `0x1F` | `07 00 00 06` | 108,81,133,108 | 2.04 | 1.32 | 1.00 | 1.00 |
| K18 | 3 | 19 | `0x02` | VK `0x33` 3, HID `0x20` | `07 00 00 07` | 147,81,172,108 | 3.06 | 1.32 | 1.00 | 1.00 |
| K19 | 4 | 25 | `0x02` | VK `0x34` 4, HID `0x21` | — (none) | 184,81,209,108 | 4.02 | 1.32 | 1.00 | 1.00 |
| K20 | 5 | 31 | `0x02` | VK `0x35` 5, HID `0x22` | — (none) | 223,81,248,108 | 5.04 | 1.32 | 1.00 | 1.00 |
| K21 | 6 | 37 | `0x02` | VK `0x36` 6, HID `0x23` | — (none) | 262,81,287,108 | 6.06 | 1.32 | 1.00 | 1.00 |
| K22 | 7 | 43 | `0x02` | VK `0x37` 7, HID `0x24` | — (none) | 300,80,325,107 | 7.05 | 1.30 | 1.00 | 1.00 |
| K23 | 8 | 49 | `0x02` | VK `0x38` 8, HID `0x25` | — (none) | 338,81,363,108 | 8.04 | 1.32 | 1.00 | 1.00 |
| K24 | 9 | 55 | `0x02` | VK `0x39` 9, HID `0x26` | — (none) | 377,81,402,108 | 9.06 | 1.32 | 1.00 | 1.00 |
| K25 | 0 | 61 | `0x02` | VK `0x30` 0, HID `0x27` | — (none) | 416,81,441,108 | 10.08 | 1.32 | 1.00 | 1.00 |
| K26 | - | 67 | `0x02` | VK `0xBD` Minus, HID `0x2D` | — (none) | 453,81,478,108 | 11.05 | 1.32 | 1.00 | 1.00 |
| K27 | = | 73 | `0x02` | VK `0xBB` Equals, HID `0x2E` | — (none) | 491,81,516,108 | 12.04 | 1.32 | 1.00 | 1.00 |
| K28 | Backspace | 79 | `0x02` | VK `0x08` Backspace, HID `0x2A` | — (none) | 531,81,591,108 | 13.08 | 1.32 | 1.91 | 1.00 |
| K29 | Delete | 85 | `0x02` | VK `0x2E` Delete, HID `0x4C` | `00 00 00 49` (VK `0x2D` Insert, HID `0x49`) | 604,81,629,108 | 14.99 | 1.32 | 1.00 | 1.00 |
| K30 | Tab | 2 | `0x02` | VK `0x09` Tab, HID `0x2B` | `08 02 00 00` | 34,120,78,147 | 0.10 | 2.34 | 1.50 | 1.00 |
| K31 | Q | 8 | `0x02` | VK `0x51` Q, HID `0x14` | `07 00 00 19` | 89,119,114,146 | 1.54 | 2.31 | 1.00 | 1.00 |
| K32 | W | 14 | `0x02` | VK `0x57` W, HID `0x1A` | `07 00 00 18` | 127,119,152,146 | 2.53 | 2.31 | 1.00 | 1.00 |
| K33 | E | 20 | `0x02` | VK `0x45` E, HID `0x08` | `07 00 00 1A` | 165,119,190,146 | 3.53 | 2.31 | 1.00 | 1.00 |
| K34 | R | 26 | `0x02` | VK `0x52` R, HID `0x15` | — (none) | 204,119,229,146 | 4.54 | 2.31 | 1.00 | 1.00 |
| K35 | T | 32 | `0x02` | VK `0x54` T, HID `0x17` | — (none) | 242,119,267,146 | 5.54 | 2.31 | 1.00 | 1.00 |
| K36 | Y | 38 | `0x02` | VK `0x59` Y, HID `0x1C` | — (none) | 280,119,305,146 | 6.53 | 2.31 | 1.00 | 1.00 |
| K37 | U | 44 | `0x02` | VK `0x55` U, HID `0x18` | `00 00 00 46` (VK `0x2C` PrintScreen, HID `0x46`) | 318,119,343,146 | 7.52 | 2.31 | 1.00 | 1.00 |
| K38 | I | 50 | `0x02` | VK `0x49` I, HID `0x0C` | `00 00 00 47` (VK `0x91` ScrollLock, HID `0x47`) | 356,119,381,146 | 8.51 | 2.31 | 1.00 | 1.00 |
| K39 | O | 56 | `0x02` | VK `0x4F` O, HID `0x12` | `00 00 00 48` (VK `0x13` Pause, HID `0x48`) | 395,119,420,146 | 9.53 | 2.31 | 1.00 | 1.00 |
| K40 | P | 62 | `0x02` | VK `0x50` P, HID `0x13` | — (none) | 433,119,458,146 | 10.52 | 2.31 | 1.00 | 1.00 |
| K41 | [ | 68 | `0x02` | VK `0xDB` LeftBracket, HID `0x2F` | — (none) | 471,120,496,147 | 11.52 | 2.34 | 1.00 | 1.00 |
| K42 | ] | 74 | `0x02` | VK `0xDD` RightBracket, HID `0x30` | — (none) | 509,119,534,146 | 12.51 | 2.31 | 1.00 | 1.00 |
| K43 | \ | 80 | `0x02` | VK `0xDC` Backslash, HID `0x31` | `08 00 00 00` | 549,119,593,146 | 13.55 | 2.31 | 1.50 | 1.00 |
| K44 | PgUp | 86 | `0x02` | VK `0x21` PageUp, HID `0x4B` | — (none) | 605,120,630,147 | 15.02 | 2.34 | 1.00 | 1.00 |
| K45 | CapsLock | 3 | `0x02` | VK `0x14` CapsLock, HID `0x39` | — (none) | 33,158,85,185 | 0.08 | 3.32 | 1.71 | 1.00 |
| K46 | A | 9 | `0x02` | VK `0x41` A, HID `0x04` | — (none) | 98,158,123,185 | 1.78 | 3.32 | 1.00 | 1.00 |
| K47 | S | 15 | `0x02` | VK `0x53` S, HID `0x16` | — (none) | 136,158,161,185 | 2.77 | 3.32 | 1.00 | 1.00 |
| K48 | D | 21 | `0x02` | VK `0x44` D, HID `0x07` | — (none) | 174,158,199,185 | 3.76 | 3.32 | 1.00 | 1.00 |
| K49 | F | 27 | `0x02` | VK `0x46` F, HID `0x09` | — (none) | 213,158,238,185 | 4.78 | 3.32 | 1.00 | 1.00 |
| K50 | G | 33 | `0x02` | VK `0x47` G, HID `0x0A` | `07 00 00 0A` | 252,158,277,185 | 5.80 | 3.32 | 1.00 | 1.00 |
| K51 | H | 39 | `0x02` | VK `0x48` H, HID `0x0B` | — (none) | 290,158,315,185 | 6.79 | 3.32 | 1.00 | 1.00 |
| K52 | J | 45 | `0x02` | VK `0x4A` J, HID `0x0D` | — (none) | 327,158,352,185 | 7.76 | 3.32 | 1.00 | 1.00 |
| K53 | K | 51 | `0x02` | VK `0x4B` K, HID `0x0E` | — (none) | 366,158,391,185 | 8.78 | 3.32 | 1.00 | 1.00 |
| K54 | L | 57 | `0x02` | VK `0x4C` L, HID `0x0F` | — (none) | 405,158,430,185 | 9.79 | 3.32 | 1.00 | 1.00 |
| K55 | ; | 63 | `0x02` | VK `0xBA` Semicolon, HID `0x33` | — (none) | 443,158,468,185 | 10.79 | 3.32 | 1.00 | 1.00 |
| K56 | ' | 69 | `0x02` | VK `0xDE` Apostrophe, HID `0x34` | — (none) | 481,158,506,185 | 11.78 | 3.32 | 1.00 | 1.00 |
| K57 | Enter | 81 | `0x02` | VK `0x0D` Enter, HID `0x28` | — (none) | 521,158,591,185 | 12.82 | 3.32 | 2.18 | 1.00 |
| K58 | LShift | 4 | `0x02` | modifier L-Shift (wire `00 02 00 00`) | `08 00 00 01` | 33,195,105,222 | 0.08 | 4.29 | 2.23 | 1.00 |
| K59 | Z | 10 | `0x02` | VK `0x5A` Z, HID `0x1D` | — (none) | 116,195,141,222 | 2.25 | 4.29 | 1.00 | 1.00 |
| K60 | X | 16 | `0x02` | VK `0x58` X, HID `0x1B` | — (none) | 155,195,180,222 | 3.26 | 4.29 | 1.00 | 1.00 |
| K61 | C | 22 | `0x02` | VK `0x43` C, HID `0x06` | — (none) | 193,195,218,222 | 4.26 | 4.29 | 1.00 | 1.00 |
| K62 | V | 28 | `0x02` | VK `0x56` V, HID `0x19` | — (none) | 232,195,257,222 | 5.28 | 4.29 | 1.00 | 1.00 |
| K63 | B | 34 | `0x02` | VK `0x42` B, HID `0x05` | `07 00 00 11` | 270,196,295,223 | 6.27 | 4.31 | 1.00 | 1.00 |
| K64 | N | 40 | `0x02` | VK `0x4E` N, HID `0x11` | — (none) | 309,195,334,222 | 7.29 | 4.29 | 1.00 | 1.00 |
| K65 | M | 46 | `0x02` | VK `0x4D` M, HID `0x10` | — (none) | 347,195,372,222 | 8.28 | 4.29 | 1.00 | 1.00 |
| K66 | , | 52 | `0x02` | VK `0xBC` Comma, HID `0x36` | — (none) | 384,195,409,222 | 9.25 | 4.29 | 1.00 | 1.00 |
| K67 | . | 58 | `0x02` | VK `0xBE` Period, HID `0x37` | — (none) | 424,195,449,222 | 10.29 | 4.29 | 1.00 | 1.00 |
| K68 | / | 64 | `0x02` | VK `0xBF` Slash, HID `0x38` | — (none) | 463,195,488,222 | 11.31 | 4.29 | 1.00 | 1.00 |
| K69 | RShift | 70 | `0x02` | modifier R-Shift (wire `00 20 00 00`) | — (none) | 502,195,558,222 | 12.33 | 4.29 | 1.81 | 1.00 |
| K70 | Up | 82 | `0x02` | VK `0x26` Up, HID `0x52` | `08 03 01 00` | 567,195,592,222 | 14.02 | 4.29 | 1.00 | 1.00 |
| K71 | LCtrl | 5 | `0x02` | modifier L-Ctrl (wire `00 01 00 00`) | — (none) | 34,234,69,261 | 0.10 | 5.30 | 1.26 | 1.00 |
| K72 | LWin | 11 | `0x02` | modifier L-Win (wire `00 08 00 00`) | `07 00 00 01` | 79,234,114,261 | 1.28 | 5.30 | 1.26 | 1.00 |
| K73 | LAlt | 17 | `0x02` | modifier L-Alt (wire `00 04 00 00`) | — (none) | 122,235,157,262 | 2.40 | 5.32 | 1.26 | 1.00 |
| K74 | Space | 35 | `0x02` | VK `0x20` Space, HID `0x2C` | — (none) | 174,235,400,262 | 3.76 | 5.32 | 6.25 | 1.00 |
| K75 | RCtrl | 59 | `0x02` | modifier R-Ctrl (wire `00 10 00 00`) | — (none) | 463,236,497,263 | 11.31 | 5.35 | 1.24 | 1.00 |
| K76 | FN | 53 | `0x02` | Fn (wire `0D 00 00 00`) | — (none) | 414,235,449,262 | 10.03 | 5.32 | 1.26 | 1.00 |
| K77 | Left | 77 | `0x02` | VK `0x25` Left, HID `0x50` | `08 04 02 00` | 529,234,554,261 | 13.03 | 5.30 | 1.00 | 1.00 |
| K78 | Down | 83 | `0x02` | VK `0x28` Down, HID `0x51` | `08 03 02 00` | 568,234,593,261 | 14.05 | 5.30 | 1.00 | 1.00 |
| K79 | Right | 89 | `0x02` | VK `0x27` Right, HID `0x4F` | `08 04 01 00` | 605,234,630,261 | 15.02 | 5.30 | 1.00 | 1.00 |
| K80 | PgDn | 87 | `0x02` | VK `0x22` PageDown, HID `0x4E` | — (none) | 604,159,629,186 | 14.99 | 3.35 | 1.00 | 1.00 |
| K81 | Wheel | 84 | `0x09` | wire `07 00 00 1D` | — (none) | 0,0,0,0 | — | — | — | — |

## Normalised positions (method)

Pitch: mean left-edge delta of neighbouring 1u keys (deltas < 42 px,
cluster gaps excluded) = 38.29 px horizontally; mean row-top delta below
the F-row gap = 38.5 px vertically (`data`, computed from the rects).
Each rect is expanded by half the inter-key gap — `(pitch−25)/2` px in x,
`(pitch−27)/2` px in y — to a cell rect, then expressed from the minimum
cell corner. A 1u key is therefore exactly 1.00×1.00 u by construction,
and wide-key widths come out at their standard sizes (Space 6.25,
Tab/Backslash 1.50). Normalised board span: 16.02 u wide (x 0 to
RightArrow's right edge) × 6.35 u tall, inside the 679×284 px image with
margins (rects span px x 30..630, y 30..263) (`data`, `inferred` method).
The knob has no rect (next section), so it has no normalised position here.

## Knob / wheel record

K81 (`Wheel`): `0,0,0,0, 0x09,0x01,0x0700001D,84` (`data`). Type `0x09`,
so its normal-layer entry is the literal wire bytes `07 00 00 1D` at LED
84 — confirmed in the factory readback at index 84, disabled on the Fn
layer (no `[FN1]` K81). Rect is all-zero: `KB.ini` gives the knob no
position or size. `[OPT]` has no `KnobIndex` and no `WheelMode` on the
F75 (loader defaults: `WheelMode` 0, `KnobIndex` absent; `decompiled`).
Index 84's wire type `0x07` is a special-function type in
`docs/protocol/keycodes.md`, not in its special table.

Indices 75 and 76 (`confirmed` readback, not in `KB.ini`): layer 0 holds
`00 00 00 32` (ISO `#`) and `00 00 00 64` (ISO backslash); layer 1 holds
disabled. `KB.ini` has no record for them, matching the ANSI board.

## Audit against this repo's tables

### (a) `F75_ANSI` in `crates/aula-proto/src/layout.rs`

Key set: the 80 layout keys are exactly the 80 rect-bearing `KB.ini`
records (K1..K80; K81 Wheel is the knob, held separately in the layout).
No key is missing on either side. Usages (HID page 0x07)
in the layout match the VK→HID conversion of every `[KEY]` code,
including Fn = no usage (VK `0xFA`).

Order: list order differs. `KB.ini` order is F-row, then End (K14)
interleaved before the number row, number/Q/A/shift rows, bottom row,
PageDown last (K80). The layout lists reading order: End after UpArrow,
PageDown after Enter, Fn before RightControl. Physically (by rect) the
layout's reading order is the board order: End's rect is in the shift
row right column, PageDown's in the A row, and Fn's rect (x 414) precedes
RightControl's (x 463) even though KB numbers them K76/K75 in the
opposite order. So this is K-numbering order only, not a position error.

Positions: every key agrees within 0.10 u in x except the groups listed
under Mismatches; widths agree within 0.09 u (Backspace 1.91 vs 2.00,
Enter 2.18 vs 2.25, CapsLock 1.71 vs 1.75, RightShift 1.81 vs 1.75 are
the largest). Y values run +0.04..+0.10 u against the layout because the
KB F-row-to-number-row gap is 51 px = 1.33 u (layout: 1.25 u).

### (b) `led_index` in `crates/aula-proto/src/keymap.rs`

All 80 physical keys match `KB.ini` LED indices exactly. The function
has no entry for LED 84 (Wheel/K81), which `KB.ini` does carry.

### (c) `F75_LED_INDEX` in `crates/aula-proto/src/wired.rs`

All 80 entries match `KB.ini` LED indices, and every usage matches both
the layout usage and the VK→HID conversion of the `[KEY]` code (Fn
usage 0 included). Like (b), there is no entry for LED 84.

## Mismatches

Only `crates/` is wrong or incomplete here; `KB.ini` values are the
evidence (`data`). Position tolerance used: 0.15 u.

1. **Wheel LED 84 missing from (b) and (c).** `KB.ini` K81 `led_index`
   = 84, wire entry `07 00 00 1D`. Neither `led_index` nor
   `F75_LED_INDEX` has an 84 entry, and the layout's `Knob` struct
   carries no LED/matrix index at all. Indices 75/76 have no `KB.ini`
   record and correctly have no entry in (b)/(c) either.
2. **Knob position has no KB evidence.** Layout knob `(15.25, 0, d=1)`;
   K81 rect is `0,0,0,0`. `KB.ini` cannot confirm or refute it.
3. **Right column 0.23–0.26 u too far right in the layout.** Layout x =
   15.25 for Delete/PageUp/PageDown/End/RightArrow. KB normalised x ≈
   15.02 (rects: Delete K29 `604,81,629,108`; PageUp K44 `605,120,630,147`;
   PageDown K80 `604,159,629,186`; End K14 `605,195,630,222`; Right
   K79 `605,234,630,261`). The layout's 0.25 u cluster gap before this
   column is not in the rects: the cap gap there is one normal gap
   (13 px).
4. **Arrow cluster 0.20–0.23 u too far right.** Layout Up 14.25,
   Down 14.25, Left 13.25. KB normalised: Up 14.02 (K70 rect x 567),
   Down 14.05 (K78 x 568), Left 13.03 (K77 x 529).
5. **F9–F12 0.17–0.21 u too far left.** Layout 10.5/11.5/12.5/13.5.
   KB normalised 10.68/11.67/12.69/13.71 (K10 rect x 439, K11 477,
   K12 516, K13 555). The KB F9 group gap is wider than the layout's
   0.25 u.
6. **Board width.** Layout width 16.25 u; KB-normalised span is
   16.02 u (right edge of the right column). Height: layout 6.25 u;
   KB-normalised 6.35 u, driven by the F-row gap in (a).
7. **K-order vs reading order** (not a position error): End is K14 in
   `KB.ini` but sits in the shift row; PageDown is K80 but sits in the
   A row; RightControl is K75 and Fn K76 although Fn's rect is left of
   RightControl's. Code that assumes `Kn` order = reading order will
   misplace these three.
8. **`MatrixLen=128` vs 126 wire entries.** `KB.ini` and the loader
   default say 128; the wire matrix block and `MATRIX_ENTRIES` say 126.
   Both are as written; 128 is the OEM internal capacity, 126 the wire
   count. No LED index in `KB.ini` exceeds 89.

No other mismatches: (b) and (c) agree with `KB.ini` on all 80 physical
keys (index and, for (c), usage), and (a) agrees on key set, usages,
all widths within 0.09 u, and all other positions within 0.15 u.

## Contradictions

- Inventory §4.1 (`research/oem-software/inventory.md`) says
  `FUN_00412720` parses `[KEY]`; decompilation shows `[KEY]` (8 fields,
  decimal/hex bases) is parsed by `FUN_00412390`, and `FUN_00412720`
  parses the 3-token hex records. The file field order in the inventory
  is still correct.
- `docs/protocol/keycodes.md` and `wired.md` list LED 84 among indices
  with no physical key. `KB.ini` K81 assigns LED 84 to the wheel, and
  the readback confirms a factory entry there; "no key" holds only for
  the 80-key ANSI set, not for the knob.
- `docs/protocol/wireless.md` effect numbering (21 = Custom) matches
  `LedOpt19` token 0 = 21 here. One third-party source in
  `research/related-protocols.md` reports 32 = Custom from a hardware
  sweep; the OEM data carries 21. The wire value still needs a capture
  before any encoder relies on it.
- `ShowPower=0` in `KB.ini` vs the confirmed battery/status read in
  `wireless.md`: the flag gates the OEM UI display, not the device read.

## Reproduction

Run `python3 -I tools/parse_kbini.py $WORK/unpacked/current/app/Dev/kb/1/KB.ini`
(or `wired`/`F75KR`) to print the `[OPT]` fields and every record in the
form used for the tables above. The vendor files are read at runtime
only and are never committed.
