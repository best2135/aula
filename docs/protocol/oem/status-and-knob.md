# OEM battery/status reads and knob/wheel

Evidence from static decompilation of the tri-mode OEM configurator
(`OemDrv.exe`, image base `0x400000`) and its device data files, plus the
real-F75 readback in `research/f75-readback.md`. Labels: `decompiled`,
`data`, `confirmed`, `third-party`, `inferred`. Function addresses are
references only.

Two device classes matter here, and they must not be conflated:

| Class | Role | Power slot | Status slot |
|---|---|---|---|
| `CDev3632` | F75 over the 2.4G/BT dongle (20-byte packets) | slot 8 (`+0x20`): stub `0x485d40`, returns 0 | slot 31 (`+0x7c`): `0x486a70` |
| `CDevG5KB` | F75 wired (520-byte feature reports) | slot 8: same stub, returns 0 | slot 31: same stub, returns 0 |
| `CDevG5MS` | Wireless mouse on the same platform (not the F75) | slot 8: `0x4908c0` | slot 31: `0x490170` |

`decompiled` (RTTI vtable names; stub `0x485d40` is `xor eax,eax; ret 4`).
The `0x490xxx` 520-byte-template functions named in
`research/oem-software/inventory.md` §4.4 belong to `CDevG5MS`. The F75
classes use the `0x486xxx` implementations or stubs. Cmd bytes agree where
both classes implement them; the consumption lengths are the useful part.

## Battery, status and firmware version

### The three reads, as the OEM consumes them

| Cmd | Request (OEM) | Bytes OEM reads | Consumer | Meaning of byte 0 |
|---|---|---|---|---|
| `0x05` | 1 packet, then collect | 6 | `FUN_00487070` from the 3632 watcher (`0x40bc60`); `FUN_00490680` in the 520-byte classes | Psd[0] (see below) |
| `0x07` | 1 packet | 1 | same watcher | online-answer byte (see below) |
| `0x09` | 520-byte template only (`0x4908c0`) | 1 | `CDevG5MS` SyncCfg only | power percent |
| `0x4a` | 1 packet, sub 0 | 1 | `0x486a70` (`CDev3632::GetOnBoard`), `0x490170` (`CDevG5MS`) | battery percent by value; "onboard" by OEM name |

`decompiled`. `FUN_004865d0` (`SendCMD`) copies
`min(reply payload length, requested length, 14)` bytes per packet, so
bytes past the requested length are discarded by construction. The
520-byte template (`0x4908c0`, `0x490680`, `0x490170`, `0x490b00`) loops
until its fixed total is copied: 1 byte for `0x09`, 6 for `0x05`, 1 for
`0x4a`, 1 for `0x07`. Each retries 3 times, sleeping 60 ms between tries
(`decompiled`).

### `0x05` reply: the Psd, plus 4 unread bytes

Real F75 reply (`confirmed`): `13 05 01 00 0a 03 00 00 00 00 cd 01 00 .. 00 f4`.

| Packet byte | Value | Meaning |
|---|---|---|
| 4 | `0x0a` | Framing: 10 meaningful payload bytes (low nibble of byte 4) |
| 5..10 | `03 00 00 00 00 cd` | Payload[0..5] = the 6-byte Psd from `KB.ini` (`Psd=3,0,0,0,0,cd`); byte 10 is Psd[5], the model byte |
| 11..14 | `01 00 00 00` | Payload[6..9]. Not read by the OEM: the watcher requests exactly 6 bytes |

`decompiled` + `data` + `confirmed`. Both watchers compare the 6 bytes
against the `KB.ini` row's `Psd` before accepting the device
(`0x40bc60`; `0x48ef90` for the mouse class, log "GetPSD Err" on
mismatch). The F75KR row differs only in Psd (`3,0,0,0,1,91`); the wired
row is `3,0,0,0,0,e1` (`data`).

Bytes 11..14 (`01 00 00 00`, a little-endian 1) have no OEM consumer.
The same 7 bytes `03 00 00 00 00 cd 01` appear as the trailer of the
real F75's RGB palette block (bytes 483..490, `confirmed` in
`research/f75-readback.md`), i.e. Psd followed by `0x01`. Whether that
trailing word is a version, a device-type marker, or padding is not
determined by the decompile; no code path reads it. Do not label byte 11
a firmware or dongle version: `inferred` only that it is part of a
stored trailing word, unread on this path.

### `0x4a` status reply: 1 byte consumed, second byte unread

Real F75 reply (`confirmed`): `13 4a 01 00 02 55 01 00 .. b6`, payload
`55 01`.

| Payload byte | Value | Meaning |
|---|---|---|
| 0 | `0x55` (85) | The only byte the OEM reads. `0x486a70` requests length 1 and stores byte 0; `0x490170` (520-byte classes) also copies exactly 1 byte |
| 1 | `0x01` | Past the requested length in both framings. No OEM consumer found |

`decompiled` + `confirmed`. The value 85 fits a percent; the third-party
source treats byte 0 as battery percent, valid at most 100
(`third-party`, `docs/protocol/wireless.md`). The OEM names the function
`GetOnBoard`/`SetOnBoard` (`0x486a70`/`0x486a20`), and its pair writes
cmd `0x0a` with 1 payload byte (`decompiled`) — see Contradictions. In
the mouse-class SyncCfg (`0x48f220`) the `0x4a` result goes to a separate
onboard field, not to the percent field the settings page prints. No
charging flag exists in any read the OEM performs: the percent value is
a single byte everywhere, and no bit of it is tested (`decompiled`).

### `0x09` GetPower: not implemented for the F75

In the 520-byte framing, `0x4908c0` sends cmd `0x09` and copies 1 byte
(`decompiled`). Two facts keep it off the F75:

- It is the `CDevG5MS` slot-8 method. Both F75 classes have the stub
  there (`decompiled`, table above).
- In the 20-byte dongle framing that the F75 actually uses, cmd `0x09`
  is the RGB palette table set command (`third-party`, and its get
  partner `0x49` read back from a real F75, `confirmed`).

The mouse-class SyncCfg (`0x48f220`, `0x489ee0` for `CDevComboFilm`)
calls it once, only when the transport field equals 2 (wireless), and
stores the byte in the device power field (`decompiled`). That field is
the one the settings page prints as `"<n>%"` — see below.

### `0x07` hello: byte 0 means "wait for the online event"

The 3632 watcher (`0x40bc60`) sends cmd `0x07` (1 byte) before the Psd
read. If the reply byte is 0, it waits for an unsolicited packet with
byte 1 = `0x0a` and byte 6 = `0x01` (the online event, below), sleeps
200 ms, then proceeds. A nonzero reply proceeds immediately.
`decompiled`. This matches the capture correlation in
`docs/protocol/wireless.md` (reply `00` until the `0x0a` notification
arrives) and resolves it: `01` = already awake, `00` = not yet.

Devices whose path string contains `pid&fa07` (the Bluetooth receiver
path in code) skip the hello entirely and use device type word `0x3632`;
the F75 dongle path does not match, so it takes the hello branch
(`decompiled`).

### Unsolicited `0x0a` events

The 3632 receive dispatcher (`0x485f10`) handles cmd `0x0a`: if packet
byte 5 (payload[0]) is 2, it stores packet byte 6 (payload[1]) in the
device online field and logs `m_bOnline = %x`; all `0x0a` packets are
also forwarded to the main window as message `0x7eb` with
`wParam = payload[0] | payload[1] << 8`. `decompiled`. No other payload
interpretation exists in the dispatcher. The captured `05 <v> 01 00`
notification (`v` = `0x53`..`0x5d`, `capture` in `wireless.md`) is
forwarded by this path, but no consumer of payload type 5 was found in
the code traced here; calling `<v>` a battery level is `inferred` from
captures only.

### Firmware version (tc_msg3) and software version (tc_msg4)

Neither comes from cmd `0x05`. The settings-page paint code
(`0x45c820`) prints:

| Line | Label | Value source | Format |
|---|---|---|---|
| Device model | tc_msg2 `Device model` | device name string | `"%s     %s"` (`data` pairing per label order) |
| Firmware version | tc_msg3 `Firmware version` | device field at `+0x18`, set by SyncCfg from `HidD_GetAttributes` VersionNumber (the USB `bcdDevice` word): `0x4862b0` stores it, logs `FW Version=0x%x` | `"V%X.%X.%X"`: bytes `(v>>8)&0xff`, `(v>>4)&0xf`, `v&0xf`, then `( 2.4G )` or `( USB )` by transport field `== 2` |
| Software version | tc_msg4 `Software version` | global `0x64413c`, set at app startup (`0x40e3ba` region) | `"V%X.%X.%X"`: nibbles `(v>>8)&0xf`, `(v>>4)&0xf`, `v&0xf` |
| Battery | tc_msg5 `Battery` | device power field (`+0x2cc` in the classes that set it) | `"%d%%"` |

`decompiled` for the sources and formats; `data` for the tc_msg texts
(`Text/en/text.xml`: tc_msg3 = "Firmware version", tc_msg5 = "Battery").
The label-to-line pairing follows the consecutive string slots
tc_msg2..5 in the paint code (`inferred` pairing, values `decompiled`).

So the firmware version the OEM shows for a dongle-connected F75 is the
dongle's USB descriptor version word, split as above. It is not in any
vendor packet traced here.

### Does the F75 show battery? No, on two independent gates

The paint code draws the battery line only if all of these hold
(`decompiled`, `0x45c820`):

1. a device object exists and its SyncCfg product pointer is nonzero;
2. its transport field equals 2 (wireless);
3. the device-data `ShowPower` byte is nonzero.

All three F75 `KB.ini` rows (`1`, `F75KR`, `wired`) set `ShowPower=0`
(`data`; parsed at `0x4113fe` region of `0x410a70`, default 0, stored as
a byte in the device-data struct). Gate 3 therefore fails for every F75
row. Independently, gate 2's data supply fails too: the F75 classes'
SyncCfg never stores a percent — `CDev3632::SyncCfg` (`0x4862b0`) reads
only the `HidD_GetAttributes` version, and both F75 GetPower slots are
stubs. The percent field is populated only by the mouse/combo-class
SyncCfg code (`0x48f220`/`0x489ee0`) via the 1-byte `0x09` read.

Conclusion: the OEM app never displays F75 battery, even though the
dongle answers `0x4a` (85% in the readback). A Linux app can display it;
the read itself is safe and confirmed.

### Polling cadence

| Read | When | Period |
|---|---|---|
| `0x07` hello, then `0x05` Psd | once per dongle arrival, in the watcher thread (`0x40bc60`), before `OnNewDongle` posts the new-device message | none; the Bluetooth-type branch retries the Psd read every 1000 ms on a specific error, the 2.4G branch does not loop |
| SyncCfg (`0x4862b0` for 3632) | on new device | once per connection |
| `0x09` power (mouse class only) | inside that class's SyncCfg | once per connection |
| `0x0a` events | unsolicited, from the receive thread (`0x485d80`, blocking `ReadFile`) | device-driven |

`decompiled`. No timer-driven re-read of power, status or version was
found for the F75 classes. Retry delays inside a single read (520-byte
template: 3 tries, 60 ms apart; `SendCMD`: timeouts with up to 2
resends) are per-read error handling, not polling.

## Knob / wheel

### The K81 record

All three F75 `KB.ini` files carry the same record under `[KEY]`
(`data`):

```
;Wheel
K81=0,0,0,0, 0x09,0x01,0x0700001D,84
```

Fields are `x1,y1,x2,y2, type, code, extra, led_index` (parser
`0x412720`): rect `0,0,0,0`, type `0x09`, code `0x01`, extra
`0x0700001d`, LED index 84. There is no K81 in `[FN1]` (35 sparse
entries, none for the wheel) in any of the three files (`data`).

For internal type 9 with a nonzero code, the hardware-code transform
(`0x488370`, `0x48c820`) returns the byte-swap of the extra dword
(helper `0x463220`), stored little-endian into the matrix buffer. The
matrix entry bytes are therefore the extra dword big-endian:
`07 00 00 1d`. `decompiled`. This matches the real F75 exactly:
normal-layer entry 84 is `07 00 00 1d`, Fn-layer entry 84 is
`00 00 00 00` (`confirmed`, `research/f75-readback.md`).

Internal type 9 is the "raw extra" type: code 0 returns the extra dword
unswapped, code nonzero returns it byte-swapped (`decompiled`). The
`[FN1]` section uses the same type for its entries (e.g. `K1` extra
`0x07000004` → entry 0 of the Fn layer reads `07 00 00 04`,
`confirmed`).

### Matrix position, separate setting, or unimplemented?

All three mechanisms exist in the platform code; the F75 uses only the
first, in its factory form:

1. **A matrix position.** K81 is a normal `[KEY]` record with LED index
   84, and entry 84 exists in the normal layer. But its rect is
   `0,0,0,0`, so no hit-test can select it in the OEM UI, and the Fn
   layer entry is empty. The OEM UI never writes to entry 84; only its
   factory value is ever on the wire from this program.
2. **A separate config byte.** `KnobIndex` (up to 4 key numbers) and
   `WheelMode` (a byte) are `[OPT]` keys parsed in `0x410a70` into the
   device-data struct (`decompiled`). Neither key exists in any F75
   `KB.ini` row, so KnobIndex is all-zero and WheelMode is 0 (`data` +
   `decompiled` defaults). When WheelMode is nonzero, the config
   assembly (`0x48d810`, called from `CDevG5KB::ApplySetting`) writes
   the WheelMode byte to config-blob offset `0x1a` iff any KnobIndex
   entry's current key record differs from its default (or, for media
   type, its usage dword differs); it logs `nWheelMode=%d`
   (`decompiled`). For the F75 this block is skipped and the byte stays
   0 from the blob's initial memset.
3. **UI deselection of wheel keys.** In the key-editor mouse handling
   (`0x421610` hover; `0x421820` click region), if WheelMode is nonzero
   and the clicked/hovered key number is in KnobIndex, the selection is
   cleared (`-1`) and the editor controls are hidden. `decompiled`.
   On devices that define KnobIndex, the wheel's rotate-left,
   rotate-right and press positions are therefore deliberately
   non-remappable through the key editor. On the F75 both keys are
   absent, so this code is inert; K81 is unselectable only because its
   rect is empty.

So for the F75: the knob is one matrix record (LED 84, normal layer
only) holding the factory type-`0x07` function `0x1d`; rotate and press
are not separate matrix positions in any data file; the separate
WheelMode/KnobIndex machinery exists but is unused (absent keys); and
in the OEM UI the knob is effectively unimplemented as a remappable
control. What that type-07 function `0x1d` does in firmware (scroll,
volume, or a wheel-mode-dependent action) is not determined by the
decompile: no wheel-specific UI text exists (`tc_` strings contain no
wheel/knob entry, `data`), and the WheelMode config byte that would
parameterise it is 0/absent for this device.

### Functions a matrix entry can take (exact bytes)

Entry 84 is a matrix entry like any other on the wire, so a direct
matrix writer could put any of these 4-byte values there. The table is
the OEM's internal-type → hardware-entry transform (`0x48c820`; the
`0x488370` variant is the same mapping packed one byte higher for the
520-byte classes). Stored bytes below are little-endian storage of the
returned dword, which is what the readback matrix contains
(`decompiled`, cross-checked against `confirmed` readback entries and
the third-party tables in `docs/protocol/keycodes.md`).

Internal type 1 (mouse), code → entry bytes:

| Code | Bytes | Action (icon name) |
|---|---|---|
| `0x11` | `01 01 01 00` | ms_left |
| `0x12` | `01 03 01 00` | ms_mid (icon order in `0x41e4d0`: left, right, mid, forward, backward) |
| `0x13` | `01 02 01 00` | ms_right |
| `0x14` | `01 04 01 00` | ms_forward |
| `0x15` | `01 05 01 00` | ms_backward |
| `0x16` | `01 01 02 00` | double click |
| `0x19` | `01 08 00 00` | scroll up |
| `0x1a` | `01 09 00 00` | scroll down |
| `0x1b` | `01 07 ff 32` | (scroll amount variant; raw transform only) |
| `0x1c` | `01 06 ff 32` | (scroll amount variant; raw transform only) |

Internal type 4 (media), code → entry bytes (`02 00 <usage hi> <usage lo>`):

| Code | Bytes | Usage |
|---|---|---|
| `0x21` | `02 00 01 83` | media player |
| `0x22` | `02 00 00 cd` | play/pause |
| `0x23` | `02 00 00 b7` | stop |
| `0x24` | `02 00 00 b6` | previous track |
| `0x25` | `02 00 00 b5` | next track |
| `0x26` | `02 00 00 e9` | volume up |
| `0x27` | `02 00 00 ea` | volume down |
| `0x28` | `02 00 00 e2` | mute |
| `0x29` | `02 00 00 6f` | brightness up |
| `0x2a` | `02 00 00 70` | brightness down |
| `0x30` | `02 00 01 8a` | email |
| `0x31` | `02 00 01 92` | calculator |
| `0x32` | `02 00 01 94` | my computer |
| `0x33` | `02 00 02 21` | search |
| `0x34` | `02 00 02 23` | browser home |
| `0x35` | `02 00 02 24` | browser back |
| `0x36` | `02 00 02 25` | browser forward |
| `0x37` | `02 00 02 26` | browser stop |
| `0x38` | `02 00 02 27` | browser refresh |
| `0x39` | `02 00 02 2a` | favorites |

Internal type 6 (adv/command presets), code → entry bytes:

| Code | Bytes | Action |
|---|---|---|
| `0x43` | `00 01 1d 00` | undo (Ctrl+Z) |
| `0x48` | `00 01 16 00` | save (Ctrl+S) |
| `0x51` | `00 04 3d 00` | close window (Alt+F4) |
| `0x52` | `00 08 0f 00` | lock (Win+L) |
| `0x54` | `00 08 15 00` | run (Win+R) |
| `0x55` | `00 08 07 00` | desktop (Win+D) |
| `0x56` | `00 01 2e 00` | zoom in (Ctrl+=) |
| `0x57` | `00 01 2d 00` | zoom out (Ctrl+-) |
| `0x5a` | `00 05 4c 00` | task manager (Ctrl+Alt+Del) |
| `0x60` | `07 00 00 00` | (type-07 function 0; raw transform) |
| `0x61` | `07 00 00 01` | lock Win key |
| `0x62` | `07 00 00 02` | lock keyboard |
| `0x63` | `07 00 00 04` | factory reset (hold) |
| `0x64` | `10 00 00 02` | (raw transform; type `0x10`) |
| `0x65` | `10 00 00 04` | (raw transform; type `0x10`) |
| `0x66`..`0x6a` | `05/06/07/08/09 00 00 07` | (raw transforms, sequential types) |

The mouse/media/adv icon lists and their internal codes are built in
`0x41e4d0` (parallel name/code arrays) and applied in `0x4247d0`
(internal type = category: 1 mouse, 4 media, 6 adv — `decompiled`).
The adv icon names are `adv_closewindow, adv_lock, adv_run, adv_desktop,
adv_task, adv_undo, adv_save, adv_zoomin, adv_zoomout, adv_lockwin,
adv_lockall, adv_sleep, adv_wakeup, adv_reset, adv_disable` etc.
(`data`, `skins/fun55x55/*.png`); the codes above are the subset with a
distinct transform branch. Full name↔code pairing for every icon is
keymap sub-task 3's table, not repeated here.

Caveat: putting any of these entries at LED 84 is a wire-level
statement, not an OEM-observed one. The OEM never writes entry 84
except by preserving/writing the whole factory matrix. Firmware
behaviour for a non-factory entry 84 (or for the factory `07 00 00 1d`)
was not observed. Per repo rules, do not send entry-84 writes to a
real keyboard until that is established by capture.

## Contradictions with existing docs

- `docs/protocol/wireless.md` lists cmd `0x09` as "Set RGB palette
  table" (`third-party`). The OEM's `0x4908c0` uses cmd `0x09` as a
  1-byte GetPower read — but only in the 520-byte framing of the mouse
  class. On the F75 dongle framing, `0x09` remains the palette set
  (`0x49` get read back, `confirmed`). The inventory's §4.4 placement
  of `0x4908c0`/`0x490170` as F75-side accessors is therefore wrong for
  the F75 classes (stubs); their same-cmd `0x486xxx` counterparts are
  the F75-relevant ones (`decompiled`).
- `wireless.md` calls `0x05` reply bytes 4, 5 and 11 unexplained.
  Resolved: byte 4 is the payload-length nibble (10), bytes 5..10 are
  the 6-byte Psd, byte 11 is the first of 4 trailing payload bytes the
  OEM never requests (it asks for 6).
- `wireless.md` leaves `0x4a` payload byte 1 unexplained and asks about
  a charging flag. The OEM requests exactly 1 byte in both framings, so
  byte 1 is unread by it; no charging flag exists in any OEM read.
- `wireless.md` treats cmd `0x0a` as keyboard-to-host only. The OEM's
  `CDev3632::SetOnBoard` (`0x486a20`) sends cmd `0x0a` with 1 payload
  byte and waits for an ack (`decompiled`). Whether that write is ever
  exercised for the F75 was not found; do not send it on this evidence.
- `wireless.md`'s `0x07` reply correlation (byte `01` vs `00`) is
  resolved by the watcher logic: `00` means wait for the online event.
  The Bluetooth-receiver path (`pid&fa07` in the device path string)
  skips the hello entirely, which the doc does not mention.
- `docs/protocol/keycodes.md` notes index 84 as "a type-`0x07` entry
  not in the special table". Decompiled: it is internal type 9
  (K81, code 1, extra `0x0700001d`) stored byte-swapped — it is not an
  adv (type 6) function, and `0x1d` is not in the OEM's adv transform
  table at all.
- Firmware version display: neither this repo's docs nor the `0x05`
  reply carry it. The OEM shows the dongle's USB `bcdDevice` word from
  `HidD_GetAttributes`, formatted `V%X.%X.%X` by nibbles.

## Open questions

- Payload[6..9] of the `0x05` reply (`01 00 00 00`) and the matching
  RGB-block trailer byte: version, type marker, or padding? Unread by
  the OEM on every traced path.
- `0x4a` payload byte 1 (`01` in the readback): charging, online, or
  second percent byte? Unread by the OEM (requests length 1).
- The `05 <v> 01 00` unsolicited notification: forwarded as message
  `0x7eb` by the dispatcher, but no consumer was located. Battery
  level is the capture-consistent guess, not a decompiled fact.
- What firmware does with entry 84 = `07 00 00 1d` (rotate vs press,
  scroll vs volume), and whether WheelMode config byte `0x1a` changes
  it on devices that define it. No OEM UI surface exists for the F75.
- Who, if anyone, calls `CDev3632::GetOnBoard`/`SetOnBoard` in the
  F75 UI flow (vtable slots 30/31; no direct caller found — calls are
  virtual).
