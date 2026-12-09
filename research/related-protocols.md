# Related protocols: sibling keyboards and shared chips

Survey of open-source projects that speak the same or sibling protocols as
the AULA F75, so its full command set can be mapped without the Windows-only
OEM software.

- F75 baseline (this repo, `docs/protocol/wireless.md`): 2.4G dongle
  `3554:fa09`, interface 1, usage page `0xFF02`, report `0x13`, 20-byte
  packets, byte-sum checksum at byte 19 (`0x05` model ID, `0x07` first OEM
  command, `0x88` LED colors). Wired: `258a:010c`, usage page `0xFF00`,
  feature report `0x06`, 520 bytes.
- Every claim below is marked **`related`**: it was read in another project,
  never confirmed on an F75 by this repo. A claim only becomes usable here
  with a capture from OEM software driving an F75 (the repo rule).
- Nothing was sent to a real keyboard for this survey. Cloned sources were
  read only, never run.
- **DANGER** marks factory-reset and firmware/ISP commands. Those are
  recorded so they can be avoided, never so they can be sent.

Contents: per-project sections, then a ranked comparison, then disputed
points, then license notes.

## 1. aula-f75-hub (bakiakyol)

- URL: https://github.com/bakiakyol/aula-f75-hub
- License: MIT.
- Devices: AULA F75 direct. Dongle `3554:FA09`, Bluetooth `3554:FA07`
  (same vendor channel), wired `258A:010C`.
- Transport, dongle: report `0x13`, 20 bytes, interface 1, usage page
  `0xFF02`. `[0]=0x13 [1]=cmd (read = write|0x40) [2]=packet count
  (bit 7 in a reply = error) [3]=index [4]=(sub<<4)|payload_len<=14
  [5..18]=payload [19]=sum(bytes 0..18)`. Writes are echoed packet by
  packet (ack); commands with bit 7 set and `0x06` get no reply. Read
  request is one packet, reply is reassembled by index.
- Transport, wired: feature report `0x06`, 520 bytes, usage page `0xFF00`.
  `[0]=0x06 [1]=cmd [2]=sub [3]=0 [4]=total [5]=index [6..8]=len LE
  [8..]=data`. Read = set-feature request then get-feature reply.

Dongle command table (`related`):

| Write | Read | Len | Purpose | Layout / notes |
|---|---|---|---|---|
| `0x01` | `0x41` | 504 | Keymap | sub = layer (0 base, 1 Fn). 126 entries x 4 bytes `[type, mods, ?, HID usage]` |
| `0x02` | `0x42` | 378 | Per-key RGB stored to flash | Planar `R[126] G[126] B[126]`, used by effect 32 (custom) |
| `0x03` | `0x43` | 512-byte blocks | Macro storage | sub = block number; block 0 holds the store |
| `0x04` | `0x44` | 128 | LED config block | see below; ends `5A A5` |
| `0x06` | - | 1 | **DANGER factory reset** | no ack; untested by the author |
| `0x07` | - | 1 | Read via a separate helper | probably battery/link status |
| `0x09` | `0x49` | 490 | Effect palettes | 23 palettes x 7 colors x RGB, plus 7-byte tail `03 00 00 00 00 CD 01` |
| `0x0A` | `0x4A` | 1-2 | Profile per the app | Reply `64 01`: byte 0 probably battery % (author unconfirmed at low charge) |
| `0x0B` | - | ? | Screen parameters | F75 has no screen |
| `0x88` | - | <=200 | Real-time lighting | no ack, not stored; sub 2 = solid `R G B`, sub 1 = per-key groups `R G B count key*` |
| `0x8E` | - | - | Light-bar music data per the app | untested |

LED config block (128 bytes, `related`): offset 9 = special-effect flag,
10 = hardware effect number, 15 = Windows-key lock, 18 = side-light mode,
24 = sleep timer in 30 s units (0 = off), 26 = knob mode (0 media,
1 lighting), 27 = OS mode (0 Win, 1 Android, 2 Mac), 58+2*(hw-1) =
`[brightness 0-9, (speed 0-4 <<4)|color]`, 126-127 = `5A A5`. Color slot:
0 red, 1 green, 2 blue, 3 yellow, 4 purple, 5 cyan, 6 white, 7 multicolor.

Firmware effect numbers (author tried 1-34 on hardware): 1 static,
2 breathing, 3 spectrum, 4 row ripple, 5 raindrops, 6 slow wave,
7 full-board ripple, 8 twinkle, 10 snake, 11 stream, 12 reactive,
13 center wave, 15 rainbow wheel, 16 waterfall, 17 fast flicker,
32 custom per-key. The app's `LedOpt` numbering does not match firmware
(this matters; see Disputed points).

Keymap entry: `[type, modifier_bits, ?, HID_usage]`, type `0x00` plain
key, `0x07` special function, `0x08` Fn functions, `0x0D` Fn key, macro
keys `[0x03, mode, count, macro_index]`.

Macro store: per-macro header `[addr u16 LE, size u16 LE]`, then
`[name_len][name][event*n]`, event =
`[(kind<<4)|(delay>>16)|0x80 if release, delay>>8, delay, code]`,
kind 0 key, 1 modifier, 2 mouse button, 3/4 mouse move, 5 wheel.
Firmware overwrites bytes 126-127 of the store with `5A A5`.

Wired table (`related`): lighting block write `0x04` / read `0x84` (128 B),
keymap read `0x83` (sub = layer), palettes write `0x0A` / read `0x8A`
(490 B of a 512 page), per-key write `0x06` / read `0x86` (378 B planar),
real-time write `0x08` with fixed header `06 08 00 00 01 00 7A 01`
(122 keys interleaved RGB). Wired `0x88`, `0x8B`, `0x8E`, `0x91` return
firmware code and are never sent (**DANGER** by omission).

## 2. aula-f75-linux (trenbolone1122)

- URL: https://github.com/trenbolone1122/aula-f75-linux
- License: **none found in the repo** (learn facts only; see License notes).
- Devices: AULA F75 direct, dongle `3554:FA09` and wired `258A:010C`.
  Bluetooth `3554:FA08` same channel, treated as view-only.
- Transport: identical framing to section 1 (decompiled from `OemDrv.exe`
  classes `CDev3632` receiver / `CDevG5KB` wired-and-forwarding). Write:
  14-byte chunks, wait for echo with byte1 == cmd; byte0 `0xFF` = error,
  byte2 bit7 = CRC error. Read request
  `13 <cmd|0x40> 01 00 <sub<<4> 00.. <sum>`, replies reassembled by index.

| Write | Read | Purpose |
|---|---|---|
| `0x01` | `0x41` | Key matrix, sub = layer (4 layers, 512 B each, last entry `00 00 5A A5`) |
| `0x02` | `0x42` | Per-key LED matrix, sub = colour group; 384 B sent = three 126-byte planes + 6 pad |
| `0x03` | `0x43` | Macro data (512-byte pages over 2.4G) |
| `0x04` | `0x44` | LED settings block, 128 B, checked `5A A5` before write |
| `0x06` | - | **DANGER reset device** (no ack) |
| - | `0x07` | Online flag, 1 byte (author: not battery; KB.ini `ShowPower=0`) |
| `0x09` | `0x49` | LED RGB table (palettes) |
| `0x0A` | `0x4A` | On-board profile |
| `0x0B` | - | Screen parameters (unused on plain F75) |
| `0x88` | - | Real-time frame, no ack; sub 0 = 378 B interleaved full frame, sub 2 = compact `[R,G,B,count,led...]` groups |

Wired equivalents (`related`): key matrix `0x03`, LED block `0x04`,
macro `0x05`, per-key `0x06`, real-time `0x08`, RGB table `0x0A`,
screen `0x0B`, GIF `0x0D`, **DANGER reset `0x11`** (vs dongle `0x06`).
Wired reads are `cmd|0x80`. Example: wired read of the LED block sends
header `06 84 .. 80 00` (len 128 LE).

LED block here: offset 9 = self-define flag, 10 = hardware effect id,
`0x3A+2i` brightness (0-9), `0x3B+2i` = `(speed<<4)|colour` (speed 0-4),
sleep at `block[0x18]` in 30 s units. `LedOpt` effect names: 1 Fixed on,
2 Respire, 3 Rainbow, 4 Flash away, 5 Raindrops, 6 Rainbow wheel,
7 Ripples shining, 8 Stars twinkle, 9 Shadow disappear, 10 Retro snake,
11 Neon stream, 12 Reaction, 13 Sine wave, 14 Retinue scanning,
15 Rotating windmill, 16 Colorful waterfall, 17 Blossoming,
18 Rotating storm, 21 Self-define, 0 Off.

Key matrix entry: LE u32 `[00, modifiers, 00, HID]` keyboard,
`[02, 00, usage_hi, usage_lo]` consumer, `[03, mode, count, index]`
macro. Macro events as in section 1, with type 0 = normal key (the author
notes an earlier build mistagged them as modifiers).

## 3. keylux (SibteProf)

- URL: https://github.com/SibteProf/keylux
- License: MIT **or** Apache-2.0 (dual).
- Devices: AULA F75 wired `258A:010C` primary; dongle `3554:FA09` decoded
  from a USBPcap capture of the vendor driver.
- Transport, wired: feature report `0x06`, 520 bytes:
  `[0]=0x06 [1]=cmd [2..5]=address [6..7]=len LE [8..]=payload`.
  Interface selection is by probing: only the real collection accepts
  report `0x06`, and only a `0x84` reply ending `5A A5` proves it is the
  keyboard (a bare read returns 9 bytes, and the receiver's `0xFF04`
  feature collection returns a constant `06 84 02 00 E5 00 46 29 BD`).
- Transport, dongle: output report `0x13`, 20 bytes, same framing and
  checksum (author: checksum held on 732/732 captured packets).

Wired table (`related`):

| Cmd | Len | Purpose | Layout |
|---|---|---|---|
| `0x06` | 384 (`0x180`) | static per-key, persists | planar 128 R, 128 G, 128 B |
| `0x08` | 378 (`0x17A`) | live streaming | interleaved RGB, 126 slots |
| `0x0A` | 512 (`0x200`) | solid single colour | interleaved, one colour on every key |
| `0x04` / `0x84` | 128 | config block write/read at addr `00 00 01 00` | must end `5A A5` |

Mode bytes: per-key `[9]=01 [10]=0x15 [59]=0x47`; solid
`[9]=00 [10]=01 [59]=0x40` (all three matter).

Dongle table (`related`): `0x88` lighting groups `[R,G,B,count,index...]`
(e.g. `13 88 01 00 15 00 FF FF 01 37 .. E7` = LED `0x37` cyan),
`0x04` config block in ten chunks (`13 04 0A 00 0E ..` first,
`13 04 0A 09 02 5A A5` last). **Safety warning from the author:** writing
the *wired* config block over the dongle `0x04` "stopped the keyboard
typing; recovery took a firmware reflash" (wireless vs wired blocks differ
in 8 of 128 bytes, byte 14 included). Never brute-force wired command
bytes: `0x81`, `0x88`, `0x89`, `0x9D`-`0xA2` return 8051 firmware code, so
their write counterparts would write firmware (**DANGER**).

## 4. aula-f75-linux-drivers (cloudglides)

- URL: https://github.com/cloudglides/aula-f75-linux-drivers
- License: MIT (the keybind templates it embeds are separately MIT).
- Devices: AULA F75 wired `258A:010C` and dongle `3554:FA09`.
- Transport: wired feature `0x06` 520 B as above; dongle output `0x13`
  20 B. **Framing dispute:** this project describes the dongle frame as
  `[2]=subcmd [3]=seq [4..18]=15-byte payload`, against every other
  source's `[2]=total [3]=index [4]=(sub<<4)|len [5..18]=14-byte payload`.
  Treat its dongle sub-command numbers with suspicion (see Disputed).

Wired (`related`): reads are SET-then-GET. Config region read `0x84` /
write `0x04`, addr `00 00 01 00`, len `0x0080`; colour table read `0x8A` /
write `0x0A`, same address, len `0x0200` selects the region instead
(layout claimed `RR GG BB 00` x 128); live stream `0x08` at 122 LEDs
interleaved, `d[4]=01`, count `0x7A` at `d[6]`, needs continuous frames
(~20 fps) or the firmware reverts. Config: effect select at offset 10,
effect table at `64+2n` brightness / `65+2n` `(speed<<4)|colorful`,
trailer `5A A5` at 126-127.

Keybind blob (wired `0x03` in report terms): header
`06 03 <layer> 00 01 00 00 FF`, then per key `page, 0, 0, usage` at
`8+4i` (page `0x00` = keyboard page, `0x02` = consumer page), trailer
`5A A5` at 518-519.

Dongle claims (`related`, disputed): read config `0x44` sub `0x0A`,
write config `0x04`, write palette `0x09` sub `0x25`, write per-key
`0x02` sub `0x1C`, save `0x0A` sub `0x01` ("save is always issued last or
nothing persists" - no other source has a save command).

## 5. keyboard-rgb (PrinceAlii) and the SignalRGB built-in plugin

- URL: https://github.com/PrinceAlii/keyboard-rgb
- License: MIT **or** Apache-2.0 (dual).
- Devices: AULA F99 wired `258A:010C` (model `0xA4`); F75 is model `0xCD`
  in the same family.
- Transport: wired feature `0x06`, 520 B. Header `[0]=0x06 [1]=cmd
  [2..6]=address [6..8]=len LE [8..]=payload`.

| Cmd | Purpose | Layout |
|---|---|---|
| `0x82` | model query (read) | header `06 82 01 00 01 00 06 00`; model at response byte 13 (`0xA4` F99) |
| `0x84` / `0x04` | config read/write, 128 B at `00 00 01 00` | ends `5A A5`; per-key mode `[9,10,59]=01,15,47` |
| `0x83` | key matrix / LED map read | 512 B payload, 4-byte entries, footer usage `5A A5` |
| `0x06` | static per-key (persists) | planar 128x3 |
| `0x08` | live stream | interleaved, 126 slots; header `06 08 00 00 01 00 7A 01` |
| `0x0A` | solid single colour | 512 B payload |

The author states SignalRGB's installed built-in `Sinowealth` plugin
contains the exact same `0x08` packet builder and an F99 model entry -
i.e. the official plugin and this project agree on the wired stream frame.

SignalRGB side (`related`): the built-in plugin is not in any public repo
found here (see section 7). Public evidence of its behaviour: it claims
`258A:010C` on the collection with `usage_page=0xFF00, collection=0x06`,
reads a model byte (unknown model `133` on the Portronics Hydra 10), and
streams with a `0x08` packet. Its model table is the missing piece for an
F75 entry; OpenRGB's table (section 6) already has `0xCD` = AULA F75.

## 6. OpenRGB (master) and MR !3027 (wireless draft)

- URL: https://gitlab.com/CalcProgrammer1/OpenRGB (MR !3062 merged for
  wired; MR !3027 wireless still draft)
- License: GPL-2.0-or-later for the drivers cited (facts only for MIT).
- Devices: Sinowealth wired keyboards `258A:010C` (AULA F75 `0xCD`,
  F99 `0xA4`, F87 Pro, LEOBOG Hi75C Pro, Redragon K686, Kreo Swarm75 in
  the model table); sibling Sinowealth PIDs `0016`, `0090`, mice.

Wired 010C driver (`related`):

| Bytes | Purpose | Layout |
|---|---|---|
| `06 82 01 00 01 00 06 00 ..` (520 B request) | identity/model read | model id at response[13]; `0xCD` F75, `0xA4` F99 |
| `06 08 00 00 01 00 7A 01 <RGB..>` | direct per-key stream (`SetLEDsDirect`) | `buf[4]=01 buf[6]=0x7A buf[7]=01`, RGB triples from byte 8 |

That is the whole 010C driver: detection by the `0x82` query, then live
streaming only. No effect/brightness/speed, keymap, macro, battery, or
polling commands in it.

Other Sinowealth variants in the same tree (different PIDs, for contrast):

| Variant | Transport | Commands |
|---|---|---|
| Keyboard (1032-byte reports) | feature `0x06`, 1032 B | detect `05 83 B6 00..`; direct `06 09 BC 00 40 ..` planar-by-channel with key index table; static `06 08 B8 00 40` + RGB at `0x1D`; mode packet `06 03 B6 ..` with mode at `0x15`, `speed+brightness` at `0x29+(mode-2)*2`, random-colour `0x07` |
| Keyboard16 (`0016`) | feature `0x06`, 1032 B; 6-byte command reports on a second collection | init `05 01 AA BB 2F 3E`; read modes `05 83`, colours `05 88 A8`, per-LED `05 89 AC/B0/B4` (addr low byte = region, `|0x80` reply flag); mode config has per-effect `[brightness:4, speed:4, colour:3, direction_left:1]` bitfields and 7 colour presets per mode |
| Keyboard90 | feature, 8-byte packets `0A <cmd> <args>` | `03` init, `0A` mode+brightness+speed+colour, `0C` per-key `01,key,R,G,B`, `89` stream trigger |
| Mouse (Glorious) | feature `0x04`/`0x05`, 520 B | init `05 01`, config read `05 11`; mode at `0x35`, packed brightness/speed nibbles per mode |

MR !3027 wireless dongle driver (`related`, unmerged): PID `0x3554`,
packet 20 B. Model query `13 05 01 00 00 .. 19` (checksum byte preset
`0x19`), model returned at byte 10 - byte-for-byte the query this repo
already sends. Solid colour: `13 88 01 00 23 <R G B> .. <sum>`.
Per-key: `13 88 <total> <index> <0x10+len> <groups..> <sum>`, groups
built by colour. No other dongle commands in the MR.

Negative finding: OpenRGB master has **no** controller named Kemove or
Ajazz for these VIDs. Ajazz boards appear under the EVision driver
(`320F:*` / `0C45:*`, usage page `0xFF1C`, packets `01` begin / `11`
colour data / `06` parameter, and a V2 with `AA 55` header and 16-bit
checksum) - a different family from both F75 transports.

## 7. SignalRGB plugins (SRGBmods/plugins, Portronics fork)

- URLs: https://github.com/SRGBmods/plugins (community plugins repo),
  https://github.com/MRtojisan/portronics-hydra-10-SignalRGB-Plugin
- License: SRGBmods/plugins has **no license file**; the Portronics fork
  is MIT. SignalRGB's own built-in Sinowealth plugin is proprietary and
  ships inside the app.
- Devices: the SRGBmods plugins repo contains **no Sinowealth plugin**
  (checked: only network/end-of-life and generic USB plugins). The
  built-in `Sinowealth_Keyboard_Controller.js` claims `258A:010C`.
  The Portronics fork targets the Hydra 10 (`258A:010C`, model 133).

Portronics fork command table (`related`, MIT, wired only):

| Bytes | Purpose |
|---|---|
| `06 08 00 00 01 00 7A 01 <90xRGB..>` padded to 520, sent as report | live per-key stream (its `writeRGBPackage`); same fixed header as sections 1/5/6 |

No config, effect, keymap, macro, battery, or dongle commands. The fork
exists because the built-in plugin rejects model 133 - useful evidence
the built-in plugin has a model table keyed on the `0x82` reply byte.

## 8. Battery readers on the Compx dongle

### 8a. Device-Battery-Info (PyFlat)

- URL: https://github.com/PyFlat/Device-Battery-Info
- License: MIT.
- Devices: AULA F75 on `3554:FA09` (also MCHOSE/Redragon on the shared
  receiver; models identified by command `0x05` as in M HUB, per the
  sibling Wireless-Device-Battery-Monitor).
- Transport: output report `0x13`, 20 B, usage page `0xFF02` usage 2,
  byte-sum checksum. Request built as `13 4A 00.. 5D` (only bytes 0,1
  and checksum set).

| Cmd | Purpose | Layout |
|---|---|---|
| `0x4A` (read of `0x0A`) | battery | reply `13 4A 01 00 02 <level> <state> .. <sum>`; captured on an F75: `..61 01` = 97% discharging, `..64 10` = 100% on cable. Level = payload[0], state payload[1]: `01` on battery, `0x10` on cable (level then always reads 100) |

The receiver also pushes unsolicited `0x0A` status frames
(`13 0A 01 00 04 05 64 01 .. 8C` in its tests); match the command byte
(masked `&0x7F`) plus checksum before trusting a reply.

### 8b. Wireless-Device-Battery-Monitor (krisgfx9)

- URL: https://github.com/krisgfx9/Wireless-Device-Battery-Monitor
- License: GPL-3.0 (facts only for MIT).
- Same dongle frame and `0x4A` battery read, credited to
  Device-Battery-Info, `womier-l65-linux`, and MCHOSE M HUB. Broader
  device list (AULA F75/F87 Pro/F99, MCHOSE, Redragon on `3554:FA09`;
  `41E4:2001` receivers) - no additional keyboard commands.

## 9. womier-l65-linux (Deepan Alve)

- URL: https://github.com/deepan-alve/womier-l65-linux
- License: MIT.
- Devices: Womier L65 wired `258A:010C` (SinoWealth SH68F90 firmware
  read directly). Sibling of the F75 wired path, same report `0x06`.
- Transport: feature `0x06`, 520 B: `06 CMD INDEX 00 PACKETS SIZE_LO
  SIZE_HI <data>`; reads are `CMD|0x80`. Firmware dispatches only
  CMD 3-10 and `0xAA` on this model (`0x0B`-`0x0F`, `0x11` ignored).

| Cmd | Data | Purpose |
|---|---|---|
| `03`/`83` | 504 B = 126 x `[type, mods, key2, key1]` | key matrix, INDEX = layer |
| `04`/`84` | 128 B config | see offsets below; flash `0xC600` |
| `05`/`85` | macros | format not decoded here |
| `06`/`86` | 378 B planar R,G,B planes (126) | stored per-key colours (Self-define) |
| `08` | 378 B interleaved | real-time frame, RAM only; INDEX 2 + zero = stop |
| `0A`/`8A` | 512 B colour table | row per effect, 21 B = 7 RGB slots, `5A A5` at `0x1FA` |
| `82` | 6 B | device id / "Psd" (`03 00 00 00 01 CA` on L65) |
| `87` | 2 B | battery (wireless models) |
| `AA` | - | echo test, answered on input report 3 |

Config offsets: `0x03` debounce stage-1, `0x09` self-define flag,
`0x0A` effect, `0x12`-`0x15` side strip mode/colour/brightness/speed,
`0x16` tap sensitivity, `0x18` sleep in half-minutes (0 = off),
`0x38+2n` brightness 0-4, `0x39+2n` `(speed<<4)|colour slot`,
`0x75` self-define brightness, `0x7E` `5A A5`. Effects 0 off, 1-18
named, 21 Self-define.

**DANGER:** collection for feature report 5 is the ISP/bootloader
channel; `05 75 ..` jumps to the bootloader (tool: sinowisp). A reboot
through it restores factory templates for config/colours/keymap layers
are untouched in their map - back up before any ISP use. Never send.

## 10. mijia-desktop, MCHOSE BY keyboards (ALittlePandaMan)

- URL: https://github.com/ALittlePandaMan/mijia-desktop (`plugins/mchose-hub`)
- License: MIT (project LICENSE).
- Devices: MCHOSE BY keyboards sharing both F75 transports: dongle
  `3554:FA09` (and `41E4:2001`) report `0x13` 20 B, wired `258A:010C`
  report `0x06` (or `0x09` on extended layouts) 520 B. Models include
  G75 Pro, K99 V2, G98, GX87... - same OEM family ("BY"), **not** AULA.
- Transport, dongle: `13 <cmd> <total> <seq> <14B fragments> <sum>`,
  fragments of 14. Identity is command `0x05`, reply = 6-byte
  fingerprint `[family,0,0,0,model_hi,model_lo]`.
- Transport, wired: `[id, cmd, addr, 0, 1, 0, len_lo, len_hi]`, reads
  `0x82` identity (6 B), `0x84` performance profile (128 B),
  `0x87` battery (2 B, level at [0]); write profile `0x04`.

128-byte profile offsets (`related`; standard layout): byte 1 =
polling-rate code (1=250 Hz, 2=500, 3=1000 in its table; some models
fixed 1000 and reject writes), 3 = latency/top-speed switch,
9 = light type, 10 = light mode (effect), 15 = Win lock, 24 = sleep
time, 27 = OS mode, 58 = first effect brightness, then
`(speed<<4)|colour` at 59+2n. Extended layouts move light/win/sleep/os
to 32/11/9/4 and use report `0x09`. Dongle battery: read `0x4A`,
level at reply[0] (payload byte 0). Custom effect = 21 in its table.

Note how many offsets coincide with the F75 block (9, 10, 15, 24, 27,
58): strong evidence of one shared 128-byte profile structure across
the BY family, with per-model layout variants.

## 11. openajazz (not-nullptr)

- URL: https://github.com/not-nullptr/openajazz
- License: **none found** (facts only).
- Devices: AJAZZ AK820 (`320F:505B`, usage `0xFF1C`), AK35i and **AULA
  F75 Max** (`0C45:8009`/`800A`, usage `0xFF13`) - Sonix/Evision family,
  not Compx/Sinowealth-010c.
- Transport: feature reports, 65-byte buffers (report id + 64 B).
  AK820: one report `04 2A 3D 06 1D ..`; AK35i/F75Max: control pair
  `04 <0x18 begin|0x02 end>` around a pre-data report `04 <0x13 RGB|
  0x28 time> [9]=01`, then a data report with bytes 15-16 = `AA 55`.

RGB fields (AK35i/F75Max layout): effect id at buf[1] (1 static,
4 glittering, 5 falling, 6 colourful, 7 breath, 8 spectrum, 9 outward,
10 scrolling, 11 rolling, 12 rotating, 13 explode, 14 launch, 15 ripples,
16 flowing, 17 pulsating, 18 tilt, 19 shuttle), colour RGB at buf[2..4],
brightness 0-4 at buf[10], speed inverted (`4-speed`) at buf[11],
direction 0/1 at buf[12]. AK820 layout: effect at buf[9], brightness
buf[10], speed buf[11] (not inverted), direction buf[12], rainbow flag
buf[13]=01, RGB at buf[14..16]. Time sync (F75Max/AK35i): `01 5A` magic
at buf[2..3], then year%100, day, month, hour, minute, second - note
day/month order is as-coded and looks swapped; treat as suspect.

No keymap, macro, battery, polling, or sleep commands.

## 12. f108-pro (parsiya, AULA F108 Pro CLI)

- URL: https://github.com/parsiya/f108-pro
- License: MIT.
- Devices: AULA F108 Pro `0C45:800A` (Sonix), interface 3 feature
  reports 64 B, no report ID. Same OEM software family as section 11.
- Transport: transaction-wrapped feature reports, readback (GET_REPORT)
  after begin/apply steps is **required** (reply byte[3]=`0x01` ACK);
  35 ms between commands. Trailer `AA 55` on the wire (its Go code
  writes `55 AA` at the same offsets - the docs flag the byte order as
  capture-confirmed `AA 55`; treat the Go constant as suspect).

| Bytes 0-1 | Purpose |
|---|---|
| `04 18` / `04 02` / `04 F0` | begin / apply / finalize transaction |
| `04 17` + `00 01` | function settings: FN switch, sleep time, key response time |
| `04 13 01` + data | built-in lighting: data `[mode, R,G,B, .., colorful@8, brightness@9 0-5, speed@10 0-5, direction@11, trailer@14]` |
| `04 23` + data | per-key RGB stored: 576 B = 144 x `[light_index,R,G,B]` (mono mode 192 B 1 byte/key) |
| `04 11` / `04 27` | key remap normal / FN layer: 576 B table, slots 4 B `[action, p1, p2, p3]` |
| `04 19` + `04 15` | macro upload: header area 100 slots x `[offset u16,0,0]`, events 4 B `[delay_lo,delay_hi,code,flag]` flags `B0` keydown `30` keyup `90/10` mouse `50` delay |
| `04 28` + data | LCD clock sync: `[00, profile=1, 5A, year%2000, month, day, h, m, s, .., dow@10, trailer@62]` |
| `05 10` | **2.4G wireless lighting**, single packet: `[00, 05 10, 00, mode, R,G,B, .., colorful@12, brightness@13, speed@14, direction@15, trailer@18]` in a 64 B report |
| `00 80` | sidelight/screen config (disabled on F108 Pro) |
| `04 72` | LCD image header (interrupt-transfer data pages - firmware crash if sent as control transfers) |

Effects 0 off, 1 static, 2-19 named as in section 11's AK35i list plus
single-on/off. Knob: firmware-only consumer reports, no HID command to
configure it. **DANGER:** firmware update is a separate Sonix ISP tool:
commands `0x20` enter ISP, `0x21` get version, `0x22` password, `0x24`
erase, `0x25` program, `0x26` checksum, `0x27` return to user mode.
Never send (see also section 9's report-5 channel).

## 13. AK820 Max Plus family: openajazz (shrey715) and ajazz-linux (prasoondev)

- URLs: https://github.com/shrey715/openajazz ,
  https://github.com/prasoondev/ajazz-linux
- License: MIT (both).
- Devices: AJAZZ AK820 Max Plus wired `1A2C:A036`, dongle `1A2C:8FFF`,
  usage page `0xFF02` usage 2. Third framing family - useful semantics,
  not wire-compatible with the F75.
- Transport: 64-byte output reports (report id 0), header
  `AA 55 CC 33 <cmd> <args>`, zero padded; replies echo the header.
  100 ms sleep + 500 ms read timeout for polling commands.

| Cmd | Purpose | Layout |
|---|---|---|
| `07` | lighting effect | `[mode-1, brightness-1, speed-1, direction, colour_index]` (brightness/speed 1-5 in UI; colour index 0 red..6 white, 7 rainbow; direction 0 L->R, 1 R->L) |
| `F6`-`FB` | stored per-key colours (after `07` mode 24 + `0B`) | 54 B chunks, 108 LEDs x RGB |
| `F0`-`F5` | live LED frames (after `07` mode 22 + `09`) | same chunking, not stored |
| `09` | begin live stream | vendor app waits for a reply that never comes |
| `04` | single key assignment | `[layer+1, src_key HID, value]` (value = HID usage or media code `0xE8`-`0xF9`) |
| `00`-`02` | macro/shortcut block | 162 B in three 54 B chunks: `[layer+1, src, repeat, n_events, (usage,timing)*]`; timing byte bit7=release, bits6-5 time base, bits4-0 count |
| `0F` | reset all key assignments | sent before re-uploading every key (no per-key "default") |
| `0C` | sleep timer | 1=5 min, 2=15, 3=30, 4=never (shrey715 numbering; prasoondev: 0=5,1=15,2=30,3=never - disputed by one) |
| `0D` | key response gear | 0-2 |
| `10` | FN switch | 0/1, no visible effect observed |
| `0E` | status/battery | reply[5]=battery % (<=100 trusted), reply[6]=state 0 none,1 charging,2 on battery,3 full |
| `08` | **DANGER restore factory settings** | - |

Section 11's AK820 (EVision `320F:505B`) is yet another protocol for a
different AK820 PCB - same model name, three firmwares. Model name alone
never identifies the protocol.

## 14. Aegis 2067usb protocol (progzone122)

- URL: https://github.com/progzone122/aegis-2067usb-protocol
- License: GPL-3.0 (facts only for MIT).
- Devices: AULA Aegis 2067usb / F2067, `1A2C:9CF4` default.
- Transport: USB HID SET_REPORT control transfers (`bmRequestType 0x21`,
  `bmRequest 0x09`), `wValue=0x0207`, 8-byte data. No checksum in data.

| Data | Purpose |
|---|---|
| `07 FF FF <effect> <brightness> <speed> <loader> 00` | LED config; effect 0x00-0x13 named (swim, rainbow wheel, ... fixed_on `0x0B`), brightness 0-5 (0/20/.../100%), speed 0 slow,1 avg,2 fast, loader 0/1 |
| `07 F0 AA 00 00 00 00 00` | **DANGER settings restore (factory reset)** |

Example: `07 ff ff 07 05 01 00 00` = effect 7, brightness max, avg speed.
Only two commands documented; no colour, keymap, macro, battery, or
polling data. Weakest sibling evidence in this survey (8-byte reports,
different VID), included because it is an AULA board with a published
effect/brightness/speed split.

## 15. Royal Kludge tools: rangoli and rkcu

- URLs: https://github.com/rnayabed/rangoli (GPL-3.0, facts only),
  https://github.com/oddlyspaced/rkcu (no license found - facts only).
- Devices: RK keyboards on VID `258A` (RK61 `258A:004A` for rkcu;
  several PIDs for rangoli). 65-byte feature reports - a different
  sub-family from the 520-byte `010C` boards despite the shared VID.
- Transport: `hid_send_feature_report`, 65-byte buffers, first byte a
  chunk/type tag (usually `0x0A`).

Rangoli lighting buffer (`related`): `[0]=0x0A [1]=01 [2]=01 [3]=02
[4]=0x29 [5]=mode bit [7]=animation [8]=brightness [9..11]=R,G,B
[12]=random flag [13]=sleep`. Custom per-key: chunks tagged `0x0A` with
`[3]=03 [4]=0x7E [5]=01` on chunk 1, then interleaved RGB stream.
Keymap: chunks tagged `0x0A` with `[3]=01 [4]=0xF8` on chunk 1, then
4-byte big-endian keycodes per slot. rkcu sends the same `0x0A` lighting
report with speed 1-5, brightness 0-5, sleep gears (5/10/20/30 min,
never), and its own animation enum (steady, breathing, neon stream,
ripples shining, sine wave, ...).

No macros (rangoli refuses by design), no battery, no polling-rate
command found. Included because RK/`258A` is the family most often
confused with the F75's wired PID - the report size (65 vs 520) is the
tell.

## Comparison: what likely applies to the F75, ranked

Ranking key: **framing** = does the source use the F75 dongle frame
(`0x13`/20 B/sum) or the wired frame (`0x06`/520 B)? Sources on the exact
frame outrank semantic-only siblings (Sonix 64 B, AA55CC33, 65 B, 8 B),
however complete their tables are.

### Tier 1 - exact F75 framing, multiple independent sources

| # | Command (dongle) | Wired equiv. | Purpose | Evidence |
|---|---|---|---|---|
| 1 | read `0x44` / write `0x04`, 128 B | read `0x84` / write `0x04` | LED config block: effect@10, brightness/speed/colour slots@58+, sleep@24, winlock@15, knob@26, os@27, `5A A5`@126 | hub, tren, keylux, cloudglides, womier, mijia, PrinceAlii - all `related`, unanimous on offsets 9/10/15/24/27/58 |
| 2 | read `0x49` / write `0x09`, 490 B | read `0x8A` / write `0x0A` | effect colour palettes (7 colours per effect) | hub, tren, womier (512 B page) `related` |
| 3 | read `0x42` / write `0x02`, 378 B | read `0x86` / write `0x06` | stored per-key colours, planar R/G/B planes | hub, tren, womier, cloudglides(wired muddled), mijia-custom=21 `related` |
| 4 | write `0x88` | write `0x08` (`06 08 00 00 01 00 7A 01`) | real-time per-key colours, not stored | this repo (F99 capture), MR !3027, hub, keylux, tren, SignalRGB fork, OpenRGB 010C, PrinceAlii `related` |
| 5 | read `0x41` / write `0x01` | read `0x83` / write `0x03` | keymap, sub=layer, 4-byte entries | hub, tren, womier, cloudglides, PrinceAlii `related` |
| 6 | read `0x43` / write `0x03` | `0x85` / write `0x05` | macro store, header+event format as in sections 1-2 | hub, tren `related` (womier has the slot, not the format) |
| 7 | read `0x4A` | read `0x87` | battery: dongle reply payload[0]=level, [1]=state (`01` batt, `0x10` cable) | DBI (captures on an F75), WDBM, mijia, womier `related` |

### Tier 2 - exact framing, single-source or disputed details

| Command | Purpose | Caveat |
|---|---|---|
| dongle `0x05` read | identity/"Psd" 6-byte fingerprint `[03 00 00 00 mhi mlo]`; model at payload[5] (`0xCD` F75) | this repo `confirmed` (byte 10, = payload[5]); tren's KB.ini `Psd=3,0,0,0,0,cd`, womier `0x82`, mijia fingerprint all `related` and consistent. Wired twin: `0x82` request `06 82 01 00 01 00 06 00`, model at frame byte 13 |
| dongle `0x07` read | 1-byte online flag (tren) vs "probably battery/link" (hub) | our repo only knows it is the first OEM command; treat as read-only status, meaning `related`-disputed |
| config sub-command `0x0A` **save** (cloudglides) | persist | no other source has a save step; hub/tren writes ack/read back without one. Likely cloudglides misread the `0x0A` profile command |
| effect numbers | which byte value = which effect | app `LedOpt` (21=self-define) vs hub's hardware sweep (32=custom, 21 half-works). Config offset 10 is certain; the value table needs an F75 capture `related`-disputed |
| per-key wired length | 378 B data (hub/womier/tren planes 126 + pad) vs 384 B (keylux/PrinceAlii 128 slots) | same bytes on the wire for real keys; pad handling differs |
| wired `0x0A` meaning | palettes (hub/tren/womier) vs solid colour (keylux/PrinceAlii) vs `RR GG BB 00` colour table (cloudglides) | palettes win on source count + womier firmware dump; the others likely saw palette row 0 painted solid |

### Tier 3 - sibling semantics, different framing (learn the shape, not the bytes)

- **Effect/brightness/speed/direction/colour split** (Sonix sections
  11-12, AA55 sections 13, Rangoli 15): every sibling packs
  `[effect, brightness, speed, direction, colour]` somewhere, with
  brightness/speed usually 0-4 or 0-5 and colour either an index into
  8 named colours or a `colorful` rainbow flag. On the F75 that whole
  bundle lives *inside* the 128-byte block (tier 1, row 1), one slot
  per effect - direction has no separate field in any F75 source.
- **Sleep**: F75 block byte 24 in 30 s units (tier 1). Siblings agree
  sleep is a small integer gear with 0 = never (f108 `00 01`, AK820
  `0C`, rangoli byte 13, mijia byte 24 on standard layouts).
- **Polling rate**: found only in the MCHOSE BY sibling (mijia section
  10): profile byte 1 codes 250/500/1000 Hz, other models fixed 1000 Hz
  with writes rejected. **No F75 source has a polling command.** The
  F75 block byte 1 is unclaimed in hub/tren/womier tables, so "byte 1 =
  rate code" is a plausible `related` guess, nothing more.
- **Knob**: F75 block byte 26 (0 media / 1 lighting, tier 1 row 1 -
  hub only, but the offset sits in the unanimous block map next to
  OS@27). Sonix siblings: knob is firmware-only consumer reports, no
  command exists. Expect the F75 knob *mode* to be block-writable and
  knob *actions* to stay firmware-side.
- **Firmware version read**: **not found for the F75 on either
  transport.** `0x82`/`0x05` return the identity fingerprint, not a
  version. Version reads exist only in **DANGER** families: Sonix ISP
  `0x21` (section 12) and MCHOSE mouse report `0x11` (different device
  class). Do not go looking for it with unknown command bytes - keylux
  and hub both warn that whole ranges of wired command bytes return
  firmware code.

### DANGER - recorded to avoid

| Command | Where | Why dangerous |
|---|---|---|
| dongle write `0x06` | hub, tren | factory reset, no ack |
| wired write `0x11` | tren (wired table) | reset on cable (womier L65 firmware ignores it; F75 wired may not) |
| wired writes `0x88 0x8B 0x8E 0x91` and sweeps near `81,89,9D-A2` | hub, keylux | replies are 8051 firmware code; write twins would program firmware |
| Sonix ISP `0x20`-`0x2A`; report-5 `05 75 ..` | f108-pro, womier | enter bootloader / erase / program flash |
| AK820-AA55 `08`; Aegis `07 F0 AA..` | sections 13-14 | factory restore on those boards; byte values do not transfer, listed so the *shape* is recognised |
| dongle `0x04` with a wired-sourced block | keylux | bricked typing until reflash - blocks are 8/128 bytes different per transport |

## Disputed points (do not paper over)

1. **Dongle byte 2/3/4 semantics.** Agreed by this repo, hub, tren,
   keylux, MR !3027, mijia: `[2]=total [3]=index [4]=(sub<<4)|len`,
   14-byte payload. Cloudglides alone claims `[2]=subcmd [3]=seq`,
   15-byte payload - its dongle command numbers are probably shifted.
2. **Byte 4 for config writes.** Keylux says `0x04` carries a *raw*
   length while `0x88` biases by `0x10`. With sub=0 both formulas give
   the same byte (`0x0E` full chunk), so the capture cannot distinguish
   them; hub/tren apply `(sub<<4)|len` uniformly. Harmless if sub is
   always 0 for `0x04`, which every source assumes.
3. **`0x05` reply bytes 4, 5, 11** (this repo): `0A 03 01`. Under the
   fingerprint reading, payload = `03 00 00 00 00 CD 01 00 00 00`
   (10 bytes, byte4 low nibble = 10 = length), i.e. bytes 5-10 are the
   6-byte Psd/identity and byte 11 (`01`) starts the next field.
   Consistent with tren KB.ini and mijia fingerprints; still `related`.
4. **Effect numbering** (21 vs 32 for custom; hub's names vs `LedOpt`):
   see tier 2. The F75's own app numbers do not equal firmware numbers.
5. **Battery via `0x07` vs `0x4A`.** Tren explicitly says `0x07` is an
   online flag, "not battery", citing `ShowPower=0`; hub hedges
   "probably battery/link". DBI's captured `0x4A` replies on a real F75
   (97% then cable-100) settle that `0x4A` carries level/state - what
   remains disputed is only whether the OEM app displays it.
6. **mijia profile layout variants**: standard (sleep@24, winlock@15,
   os@27) vs extended (sleep@9, winlock@11, os@4, light@32, report
   `0x09`). The F75 matches *standard* on every shared offset, but
   mijia proves the same OEM family ships moved-offset variants - never
   assume a block layout from one model applies to another.
7. **Trailer byte order** in f108-pro (`AA 55` in docs/captures vs
   `55 AA` in its Go code) and **day/month order** in openajazz-not-nullptr
   time sync: sibling-only details, flagged because they show how easily
   a swapped pair survives into print. Not F75-relevant.
8. **AK820 sleep numbering** differs by one between the two section-13
   sources (`0C` arg 1-4 vs 0-3). Sibling-only.
9. **Battery request byte 2**: Device-Battery-Info sends
   `13 4A 00.. 5D` (total=0) and got captured replies; hub's generic
   read form would send `13 4A 01 00 00.. 5E`. Both checksum correctly;
   which byte 2 the OEM app uses needs a capture. The reply layout
   (level@payload[0], state@payload[1]) is not in dispute.

## License compatibility (this project is MIT)

Copying **code** requires the source licence to allow it in an MIT
project; learning **facts** (byte layouts, offsets, command numbers)
from any source is what this file does.

| Source | License | May copy code into MIT? | Notes |
|---|---|---|---|
| aula-f75-hub | MIT | yes, with notice | most useful direct source |
| keylux | MIT or Apache-2.0 | yes, with notice(s) | includes an explicit "implement freely under any licence" note for its protocol doc |
| aula-f75-linux-drivers (cloudglides) | MIT | yes, with notice | its embedded keybind templates carry their own MIT |
| PrinceAlii keyboard-rgb | MIT or Apache-2.0 | yes, with notice(s) | |
| womier-l65-linux | MIT | yes, with notice | firmware-map facts; its re-tools are separate |
| Device-Battery-Info | MIT | yes, with notice | battery frame + captures |
| mijia-desktop (MCHOSE BY plugin) | MIT | yes, with notice | profile offsets, rate codes |
| Portronics SignalRGB fork | MIT | yes, with notice | the built-in SignalRGB plugin it replaces is proprietary - facts learned *about* it via this fork are fine, its code is not available to copy |
| openajazz (shrey715), ajazz-linux (prasoondev) | MIT | yes, with notice | third framing family |
| f108-pro | MIT | yes, with notice | Sonix family semantics |
| OpenRGB (incl. MR !3027) | GPL-2.0-or-later | **no** - copyleft | facts/offsets only; reimplement independently |
| Wireless-Device-Battery-Monitor | GPL-3.0 | **no** | facts only (its battery claim is already covered by the MIT DBI) |
| rangoli | GPL-3.0 | **no** | facts only |
| aegis-2067usb-protocol | GPL-3.0 | **no** | facts only |
| trenbolone1122 aula-f75-linux | **none** | **no** - all rights reserved by default | facts only; this is painful because its decompiled tables are excellent |
| openajazz (not-nullptr) | **none** | **no** | facts only |
| rkcu | **none** | **no** | facts only |
| SRGBmods/plugins | **none** | **no** | also contains no Sinowealth plugin |
| SignalRGB built-in plugins | proprietary | **no** | not public; only public derived descriptions used here |

Practical consequence: everything in Tier 1 rows 1-7 can be
reimplemented cleanly - each fact is available from at least one MIT
source (hub/keylux/cloudglides/womier/DBI/mijia/PrinceAlii), so the GPL
and no-license sources are corroboration, never the sole basis for code.

## Suggested next captures (for whoever maps this next)

- Dongle: OEM app changing effect via the knob/Fn keys - confirm the
  tier-1 row 1 numbers (21 vs 32) and whether a `0x04` write is preceded by a
  `0x44` read of the same block (read-modify-write, per keylux).
- Dongle: `0x05` reply on an F99/F87 to test the fingerprint reading
  (disputed point 3) - a read only, safe by repo rules.
- Wired: `0x82` identity and `0x87` battery reads on a cabled F75 -
  reads the OEM driver itself issues, per sections 6/9/10.
- Block until capture: polling rate (byte 1 hypothesis), direction,
  firmware version. No `related` source justifies sending anything for
  these.
