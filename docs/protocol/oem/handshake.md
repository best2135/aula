# OEM device detection and handshake

How the OEM Windows app (`OemDrv.exe`, tri-mode build, image base `0x400000`)
finds the keyboard and opens a session, on both transports. Every claim is
labelled. `decompiled` = read from `OemDrv.exe` pseudocode (function address
given; no vendor code quoted). `data` = read from shipped `KB.ini` files.
`confirmed`/`capture`/`third-party` = cross-references to the existing docs.

## Classes and vtables

Three device classes share one `CHidDev` vtable shape (RTTI names and vtable
addresses read from the PE `.rdata`; `decompiled`):

| Class | Role | Vtable | Object size (`OnNewDongle` alloc) |
|---|---|---|---|
| `CDevG5KB` | F75 wired, `Fw=24` | `0x6100b4` | — (app-created per `KB.ini` row) |
| `CDev3632` | F75 2.4G dongle / BT, 20-byte packets | `0x60dd6c` | `0x28c` (`FUN_00486040` ctor) |
| `CDevG5MS` | mouse, type word `0x8805` (not F75) | `0x610a84` | `0x2a0` (`FUN_0048eda0` ctor) |
| `CHidDev` | base; most slots are stubs returning 0/1 | `0x60dce4` | — |

One command layer, two (three) transports (`decompiled`): every `CDevG5KB`
accessor first checks the wireless delegate pointer at `this+0x23c`. When it
is non-null, the call goes through the delegate object's vtable at the *same
slot offset*; otherwise the wired (`0x48b4d0` `AccessData`) path runs. Slot
offsets below are therefore the stable method identity across transports.
Who assigns `this+0x23c` was not found in the functions read here.

Object fields used below (`decompiled`): `+0x0c` HID handle, `+0x10`
`KB.ini` row pointer, `+0x18` first `HIDD_ATTRIBUTES` word (logged as
"FW Version"), `+0x238` m_bOnline (dongle), `+0x23c` wireless delegate
(`CDevG5KB` only), `+0x244` 1000-byte receive ring buffer (`CDev3632`),
`+0x258` ring event, `+0x280`/`+0x284` service-thread events,
`+0x234` init state (`1` = wired init in `CDevG5KB`, `2` = dongle init set by
`FUN_0040c530`).

## Enumeration filters

Both finders walk the same pre-filled global interface-record list (record
stride `0x22c`; device path string in a parallel array). Record fields are
named here by offset relative to the usage-page field, as decompiled; member
names are inferred. `decompiled` (`FUN_0048b120`, `FUN_0048ef90`), except
`KB.ini` values (`data`).

`KB.ini` row (`Dev/kb/1/KB.ini`, `data`): `VID=0x258a PID=0x010C`,
`VID_Wireless=0x3554 PID_Wireless=0xfa09`, `Fw=24`, `Psd=3,0,0,0,0,cd`,
`CRC=1`, `MatrixLen=128`, `ChannelMask=3`, `ShowPower=0`. The `wired` row
differs only in `VID_Wireless=PID_Wireless=0`, `Psd=...,e1`, name; the
`F75KR` row has `Psd=3,0,0,0,1,91`. `Fw` is stored at row `+0x14`, `Psd` at
row `+8` (6 bytes), name at row `+0x24`.

| Transport / `Fw` | VID/PID | Usage page / usage | Report-length fields (offsets rel. usage page) | Action |
|---|---|---|---|---|
| Wired, `Fw=0x18` (24, F75) | row VID/PID (`258a:010c`) | `0xFF00` / 1 | `[-1] == 0x208` (520) | Open + Psd check (below) |
| Wired alt, `Fw=0x1a` (26) | row VID/PID | `0xFF02` / 2 | `[-1] == 0x208` and `[-3] == 8` | Open + Psd check |
| Dongle flag (any `Fw`) | row **wireless** VID/PID (`3554:fa09`) | `0xFF02` / 2 | `[-4] == 0x13`, `[-3] == 0x14`, `[-2] == 0x14` | Flag only; not opened here (`bFindWireless`) |
| Consumer flag (any `Fw`) | row VID/PID | `0x000C` / 1 | `[-3] == 3` | Flag only (`bFindMedida`) |
| `CDevG5MS` wired (mouse) | row VID/PID | `0xFF02` / 2 | `[-4] == 0x208`, `[-6] == 8` | Open + Psd check via `FUN_00490680` |

Open call (both finders, `decompiled`):
`CreateFileW(path, 0x12019f, share=3, NULL, OPEN_EXISTING=3,
FILE_FLAG_OVERLAPPED=0x40000000, NULL)`.

The dongle is *not* opened by `CDevG5KB::FindHIDDevice`. It is handled by a
separate enumeration loop (`FUN_0040c2f0` region) that opens every
not-yet-registered record the same way and spawns a watcher thread per
record: type word `0x3632` → watcher at `0x40bc60`; type word `0x8805` →
mouse watcher at `0x40bef0`; `Sleep(100)` between records (`decompiled`,
objdump of `0x40c440`–`0x40c524`).

## Psd (model fingerprint) comparison

The 6-byte `Psd` is the identity fingerprint. Its last byte is the model ID
(`0xCD` F75 tri-mode, `0xE1` F75 wired row, `0x91` F75KR — `data`).

Wired (`FUN_0048b120` → `FUN_0048c550`, `decompiled`):

1. Skip the read entirely (treat as match) when `Psd[0]`, `Psd[4]` and
   `Psd[5]` are all zero in the row.
2. Otherwise read 6 bytes with cmd `0x82` (layout under "Wired reads").
3. Compare all 6 bytes against row `+8`. On mismatch: log
   `Psd unmatch: gVar.nPsd=<row>, nDevPsd=<read>`, close the handle, set the
   mismatch flag, continue scanning. First full match wins.

Dongle (`FUN_0040c530` → `FUN_0046cb90`, `decompiled`): the watcher reads
the 6-byte Psd over the dongle (cmd `0x05`, below), gets VID/PID from
`HidD_GetAttributes` (words at `+4`/`+6`; zeroed when that call fails), then
looks the row up in the device list:

- Pass 1: VID and PID must equal the row's (a zero argument is a wildcard);
  if a Psd pointer is supplied, all 6 bytes must equal row `+8`.
- Pass 2 (fallback): same, but the Psd comparison runs only when the row's
  first Psd dword is non-zero — a zero-Psd row matches on VID/PID alone.
- Bluetooth path: `OnNewDongle` forces VID = PID = 0 before the lookup, so
  BT devices match on Psd alone.

## Startup sequence — wired

`CDevG5KB::FindHIDDevice` = `FUN_0048b120` (`decompiled`), in order:

1. Walk records; apply the `Fw=0x18` / `Fw=0x1a` filter above. Records
   matching neither wired filter can still set the dongle/consumer flags.
2. `CreateFileW` the first wired candidate.
3. Psd check as above (cmd `0x82`, 6 bytes). Mismatch → close, keep scanning.
4. Mark the global row found; call vtable slot 6 (`+0x18`,
   `FUN_0048b0f0` clear-old-handle); store handle at `this+0x0c`; set
   `this+0x234 = 1`; clear `this+0x14`…`this+0x28`; copy the row name into
   `this+0x2c` (max `0x104` wchars); `Sleep(30)`; call vtable slot 9
   (`+0x24`, `FUN_0048b470`: `HidD_GetAttributes`, log first word as
   "FW Version").
5. Return. If only the dongle flag was set, nothing is opened and the
   function just returns (the dongle path is the watcher's job).

## Startup sequence — dongle

Watcher thread entry `0x40bc60` (the `0x40bcc0` label is inside it;
`decompiled`, objdump + r2 pseudo-C):

1. Log start. `bBT = (wcsstr(devicePath, L"pid&fa07") != NULL)`, masked to
   `0x3632` or `0` — i.e. Bluetooth receivers are PID `fa07`, dongles are
   not. (`data`/`related` agree: BT `3554:fa07`, dongle `3554:fa09`.)
2. Non-BT only: online check, cmd `0x07` via `FUN_00487070`
   (`SendCMD_3632`, layout below), 1-byte reply, 5 attempts:
   - reply byte `1` → proceed immediately;
   - reply byte `0` (asleep) → block reading 20-byte packets with an
     infinite timeout (`FUN_00486dd0(-1)`), discarding everything until a
     packet with cmd `0x0a` and payload byte 1 == `1` arrives; then
     `Sleep(200)`, log "device connected";
   - cmd `0x07` itself fails → `Sleep(20)` and proceed anyway.
   BT skips this step entirely.
3. `Sleep(20)` (non-BT paths only), then Psd read: cmd `0x05`, 6 bytes, via
   `FUN_00487070`. Dongle: 5 attempts, timeout-logging on. BT: 1 attempt,
   and on timeout (`-2`) `Sleep(1000)` and retry forever. Any other failure:
   log `GetPSD_3632 Err`, remove the path from the active list, exit thread.
4. `HidD_GetAttributes(handle, attrs)` → VID/PID (0/0 on failure).
5. `OnNewDongle` = `FUN_0040c530(…, vid, pid, handle, bBT, type=0x3632)`:
   row lookup as above; no row → "unsupported device", return. If the row
   already has an initialised `CHidDev` (`this+0x234 == 1`), or it is a BT
   row and this attach is BT → log "CHidDev object has init, ignore this
   dongle", return. Otherwise delete the old object (vtable slot 0) and
   construct the new one: `0x3632` → alloc `0x28c`, `FUN_00486040`
   (`CDev3632`); `0x8805` → alloc `0x2a0`, `FUN_0048eda0` (`CDevG5MS`).
   Store row pointer at `+0x10`, handle at `+0x0c`, state `+0x234 = 2`,
   `bBT` at row `+0x2d0`; call vtable `+0x20` (stub `FUN_00485d40` for
   `CDev3632`) then `+0x24` (slot 9, attributes/"FW Version"); post message
   `0x458` to the UI. The watcher then closes its handle and exits.
6. Later, the dialog starts the receiver: vtable slot 3 (`+0x0c`,
   `FUN_00486180`) creates events `+0x280`/`+0x284` and thread
   `FUN_00485d80` (`ServiceThread_3632`): overlapped `ReadFile` 20 bytes,
   each packet dispatched by `FUN_00485f10` (below). `Sleep(200)` while the
   handle is null.

So the dongle startup order on the wire is: **`0x07` → (maybe wait for
`0x0a`) → `0x05`**, then host-side object construction. No other command is
sent by the watcher. `capture` agrees: `0x07` is the first OEM command and
the model query follows it (`docs/protocol/wireless.md`).

## Method table (vtable slots 19–32)

One method name per slot; wired cmd from the `CDevG5KB` body, wireless cmd
from the `CDev3632` body. Writes use `AccessData`; reads are
request-then-reply. All `decompiled`.

| Slot (offset) | Method | Wired cmd (`CDevG5KB`) | Wireless cmd (`CDev3632`) | Direction / reply |
|---|---|---|---|---|
| 19 (`+0x4c`) | SetScreenParam | `0x0b`, sub 0 (`FUN_0048c500`) | `0x0b` (`FUN_00486b90`) | write, no reply read |
| 20 (`+0x50`) | SetMatrix | `0x03`, sub = layer (`FUN_0048b710`) | `0x01`, sub = layer (`FUN_00486830`) | write |
| 21 (`+0x54`) | GetMatrix | `0x83`, sub = layer (`FUN_0048b750`) | `0x41`, sub = layer (`FUN_00486870`) | read |
| 22 (`+0x58`) | SetMacro | `0x05`, sub 0 (`FUN_0048b960`) | `0x03`, sub = block, 512-byte blocks (`FUN_00486940` → `FUN_004868a0`) | write |
| 23 (`+0x5c`) | GetMacro | `0x85`, sub 0 (`FUN_0048b9b0`) | `0x43`, sub 0 (`FUN_00486980`) | read |
| 24 (`+0x60`) | SetLED | `0x04`, sub 0 (`FUN_0048bbb0`) | `0x04` (`FUN_004869a0`) | write |
| 25 (`+0x64`) | GetLED | `0x84`, sub 0 (`FUN_0048bc00`) | `0x44` (`FUN_004869f0`) | read |
| 26 (`+0x68`) | SetGame (per-key colors) | `0x06`, sub = arg (`FUN_0048be00`) | `0x02`, sub = arg (`FUN_00486ad0`) | write |
| 27 (`+0x6c`) | GetGame | `0x86`, sub = arg (`FUN_0048be70`) | `0x42`, sub = arg (`FUN_00486b10`) | read |
| 28 (`+0x70`) | SetLedRgbTab (palettes) | `0x0a`, sub 0 (`FUN_0048c260`) | `0x09` (`FUN_00486b30`) | write |
| 29 (`+0x74`) | GetLedRgbTab | `0x8a`, sub 0 (`FUN_0048c2b0`) | `0x49` (`FUN_00486b70`) | read |
| 30 (`+0x78`) | SetOnBoard | stub, returns 0 | `0x0a`, len 1 (`FUN_00486a20`) | write |
| 31 (`+0x7c`) | GetOnBoard | stub, returns 0 | `0x4a`, len 1, returns reply byte (`FUN_00486a70`) | read |
| 32 (`+0x80`) | ResetDevice | `0x11` (`FUN_0048c4b0`) | `0x06`, len 1 (`FUN_00486bd0`) | **factory reset — never send** |

Related slots: 13 (`+0x34`) ApplySetting; 14 (`+0x38`) SetRealData — wired
cmd `0x08` (`FUN_0048c6e0`, delay 7), wireless cmd `0x88`
(`FUN_00487330`, delay 10, no echo wait); 15 (`+0x3c`) music data — wired
cmd `0x0e` (`FUN_0048c710`), wireless cmd `0x8e` or a row-derived byte
(`FUN_00487380`, delay 10). All `decompiled`.

Reply layouts:

- Wired reads: same 520-byte header as the request; payload reassembled
  from offset 8, chunk length from header bytes 6–7. The reader does **not**
  verify the reply cmd byte, index or total (`FUN_0048b4d0`, oper 2). Block
  sizes are the caller's buffer sizes (LED 128, palette 490 in a 512 page,
  colors 378, matrix 504/layer — `confirmed`/`third-party` in
  `docs/protocol/wireless.md`; the wired read of the palette is documented
  there as 490 bytes).
- Wireless reads (`FUN_004865d0` `SendCMD`): reply packets reassembled in
  arrival order, `min(len nibble, 14, remaining)` payload bytes per packet;
  a repeated index is logged and ignored; complete when
  `index + 1 == total & 0x7f`. Packet layout is the 20-byte frame in
  `docs/protocol/wireless.md` (`confirmed`).
- Wireless writes (`FUN_004862f0` `AccessData`): each packet waits for an
  echo matched by `FUN_00485fa0` (byte 1 == cmd exactly); echo index must
  equal the sent index or the whole transfer aborts. Cmd `0x06` and cmds
  with bit 7 set skip the echo wait (`decompiled`).

## Identity, online, power — `0x05`, `0x07`, `0x09`

### Dongle (`CDev3632` framing, 20-byte packets)

| Cmd | Request (payload len 0 unless noted) | Reply | Used by |
|---|---|---|---|
| `0x05` | `13 05 01 00 00 …` | 10 payload bytes; first 6 = Psd (`03 00 00 00 00 cd` on F75), byte 6 = `01` unread by OEM (`confirmed` reply bytes in `wireless.md`) | watcher Psd read via `FUN_00487070` |
| `0x07` | `13 07 01 00 00 …` | 1 payload byte: `1` = online/awake (`confirmed`) | watcher; slot 11 `FUN_00486c10` stores it at `this+0x238` (`-1` on failure) |
| `0x09` | palette **write** (slot 28) | echo per packet | `FUN_00486b30`; read side is `0x49` |

`0x05` reply byte 10 (packet) = payload[5] = `Psd[5]` = model ID. Packet
byte 11 = payload[6] = `01` in the confirmed F75 reply; the OEM app never
reads it. This closes the "bytes 4, 5, 11 unexplained" note in
`wireless.md` for bytes 5 and 10; byte 11 stays unexplained.

### The `0x490xxx` functions are not the dongle

`FUN_00490680` (`0x05`), `FUN_00490b00` (`0x07`), `FUN_004908c0` (`0x09`)
are `CDevG5MS` (mouse) methods on a different transport (`decompiled`):
520-byte `HidD_SetFeature`/`GetFeature` reports, byte 0 = report `0x09`,
byte 1 = checksum (sum of bytes 2…519, two even/odd accumulators into one
byte), byte 2 = cmd, byte 3 = sub, byte 4 = total, byte 5 = index,
bytes 6–7 = chunk length LE, payload at byte 8. Generic template
`FUN_0048f540`. Their reads:

| Function | Cmd/sub/len | Returns | Notes |
|---|---|---|---|
| `FUN_00490680` | `0x05`, sub 1, len 6 | 6-byte Psd | called by `CDevG5MS::FindHIDDevice` (`FUN_0048ef90`) |
| `FUN_00490b00` | `0x07`, sub 0, len 1 | 1 byte, logged `GetOnline = %d` | skipped entirely when `this+0x234 == 1`; slot 11 of `CDevG5MS` only |
| `FUN_004908c0` | `0x09`, sub 1, len 1 | 1 byte ("GetPower") | slot 8 of `CDevG5MS` only; no `CDev3632`/`CDevG5KB` equivalent (slots 8/11 are stubs there) |

Their retry shape (`decompiled`, all three + generic): `Sleep(20)`-busy-wait
before each chunk; on `SetFeature` failure log and abort at once for
`GetLastError` `0x48f` (device not connected) or 6 (invalid handle),
otherwise retry after `Sleep(60)`, 3 attempts; then wait 30 ms on the
receiver event; the decompiled branch for "signalled and byte
`this+0x293` == cmd" logs `AccessData CRC err … retry now` and retries,
while timeout/mismatch falls into a `Sleep(20)` + `HidD_GetFeature` path
that succeeds iff reply byte 2 == cmd (failure there aborts, no retry).
The `+0x293` branch label contradicts its condition as decompiled; treat
the GetFeature check as the reliable success criterion. Unresolved.

For the F75 the battery/status equivalent is slot 31, dongle cmd `0x4a`,
1-byte read (`FUN_00486a70`). `KB.ini` `ShowPower=0` on all F75 rows
(`data`), so the OEM app does not surface it for this device.

### Does `0x07` have to precede colour writes?

No writer gates on a fresh `0x07` (`decompiled`): `AccessData`
(`FUN_004862f0`) and SetRealData (`FUN_00487330`) never read `+0x238`. The
gate is one level up: `CDev3632::ApplySetting` (`FUN_004873d0`, slot 13)
checks the *cached* `+0x238`; when it is `0` it calls a UI-string helper
(`FUN_004473e0`) and applies nothing; when non-zero it sets the busy flag
`+0x1c`, sleeps 200 ms, and proceeds. `+0x238` is refreshed by slot 11
(`FUN_00486c10`, cmd `0x07`) and by unsolicited `0x0a` events (next section).
So `0x07` must have succeeded *at some point* (or a wake event arrived)
before ApplySetting will write; individual colour writes do not re-check.

## Sleep/wake and dongle-without-keyboard

- Asleep at attach: cmd `0x07` replies `0`. The watcher then blocks on
  direct 20-byte reads (infinite timeout) until a `0x0a` packet with
  payload[1] == `1`, sleeps 200 ms, and only then reads the Psd. There is
  no timeout on this wait in the decompiled code.
- No answer at all: cmd `0x07` exhausts `SendCMD_3632` retries
  (5 attempts × 1000 ms read timeout), the watcher sleeps 20 ms and tries
  the Psd read anyway; Psd failure exits the watcher thread (path slot
  zeroed). A dongle with no keyboard therefore either parks in the `0x0a`
  wait (if `0x07` answered 0) or exits after the Psd attempts.
- Runtime sleep/wake (`FUN_00485f10`, called by `ServiceThread_3632` for
  every received packet, `decompiled`): cmd `0x0a` packets are *not* queued
  to the ring buffer. If payload[0] == `2`, `this+0x238` (m_bOnline) =
  payload[1], logged as `m_bOnline = %x`. Independently, any `0x0a` packet
  posts message `0x7eb` to the UI window with `wParam` = the u16 at
  payload[0..2] and `lParam` = the row pointer. Other cmds are pushed to
  the ring buffer (`FUN_00485a20`, no checksum verification there).
  This matches the `0x0a` "online-change event, byte 5 == 2" reading in
  `wireless.md` (`third-party`); here byte 5/payload[0] and byte 6/
  payload[1] are confirmed in the OEM code (`decompiled`).
- Plug-out: service thread read error `0x48f` pushes a `0xFF`-headed packet
  and exits; error 6 exits silently (`decompiled`).

## Wired reads (for completeness)

`FUN_0048c550` is the inlined body of the Psd read (cmd `0x82` hardcoded,
len 6), not a vtable entry; `FUN_0048b4d0` is the shared core
(`oper` 1 = write, 2 = read). Layout (`decompiled`, matches §4.3 of the
inventory): byte 0 = report ID `((Fw != 0x18) - 1 & 0xfd) + 9` → `0x06` for
`Fw=24`, `0x09` otherwise; byte 1 = cmd; byte 2 = sub; byte 3 = 0;
byte 4 = packet count `ceil(len/512)`; byte 5 = index; bytes 6–7 = chunk
length LE; payload at byte 8 (512 max). No checksum. The read wrappers are
the same body inlined per method: `0x83` GetMatrix (sub = layer), `0x84`
GetLED, `0x85` GetMacro, `0x86` GetGame (sub = arg), `0x88` GetRealData
(`FUN_0048c080`, non-virtual helper), `0x8a` GetLedRgbTab.

## Delays, timeouts, retries

Busy-wait helper `FUN_00405100(ms)` is a `QueryPerformanceCounter` spin
(`decompiled`); values below are milliseconds.

| Path | Delay before send | Send/read timeout | Retries |
|---|---|---|---|
| Wired `AccessData` (`FUN_0048b4d0`) | caller delay before each chunk: 20 (normal), 7 (realtime) | synchronous `HidD_SetFeature`/`GetFeature` (no timeout); +20 before `GetFeature` | `SetFeature` fails: delay 70, counter from 3 → at most 3 sends; `GetFeature` failure is only logged, payload copied anyway |
| Dongle write `FUN_004862f0` | 15 before each packet (normal), 10 (realtime `0x88`/music) | overlapped write 500 (`FUN_00486f40`) | echo timeout/CRC (`-2`/`-3`): resend, counter 0–5 → up to **6 sends**; crc: byte2 bit7; read err `-4` or other: abort; wrong echo index: abort transfer. Cmd `0x06` and bit7 cmds: no echo wait |
| Dongle read `FUN_004865d0` | none | ring pop 1000/packet (`FUN_00485fa0`→`FUN_00485af0`); echo matcher skips up to 20 non-matching packets (`-1` beyond) | read timeout `-2`: resend request, 3 requests total; CRC `-3`: keep collecting; read err `-4`: abort |
| Dongle direct read `FUN_00487070` (watcher) | none (watcher adds 20 / 200 / 1000 sleeps) | overlapped write 1000, direct read 1000 (`FUN_00486dd0`) | timeout: `param6` attempts (watcher Psd/cmd7: 5 dongle, 1 BT); cmd-byte bit7 = CRC → redo whole request; cmd unmatch: up to 20 reads then abort |
| Overlapped write `FUN_00486f40` | 10 between rewrites (`FUN_00405100(10)`) | caller timeout (500 or 1000) | timeout → `CancelIo`, rewrite; counter 0–3 → up to 4 writes; non-timeout error: log, fail |
| `CDevG5MS` template `FUN_0048f540` family | 20 before chunk, 20 before fall-back `GetFeature` | receiver event wait 30 | 3 attempts, `Sleep(60)` between; `SetFeature` errors `0x48f`/`6` abort immediately |
| Watcher (`0x40bc60`) | 200 after wake `0x0a`; 20 before Psd (non-BT); 1000 between BT Psd retries | cmd7/Psd reads 1000 each (`FUN_00487070`); wake wait infinite | see startup sequence |
| Service threads | 200 while handle null | overlapped read, multi-object wait infinite | exit on `hObject[1]` signal, error `0x48f` (pushes `0xFF` packet) or 6 |
| SetMacro (dongle) `FUN_004868a0` | 15/packet (in `AccessData`) | 500 write | `Sleep(100)` after each 512-byte block |

Checksum (`FUN_00486d80` and inlined copies, `decompiled`): sum of packet
bytes 0…18 into byte 19, computed as four byte-accumulators by offset mod 4.

## Contradictions with existing docs

1. **Inventory §4.4 mislabels the `0x490xxx` functions.** They are not
   "wireless-side accessors" for the dongle: they are `CDevG5MS` methods on
   520-byte report-`0x09` feature reports (`decompiled`, above). The dongle
   equivalents live in `CDev3632` (`FUN_00487070`, `FUN_004865d0`,
   `FUN_00486c10`). Cmd *numbering* (5/7/…) is shared across classes; the
   framing is not.
2. **Inventory §4.2 / §4.3:** `FUN_0048c550` is not a wrapper that delegates;
   it is the inlined `AccessData` read body with cmd `0x82` hard-coded, and
   `CDevG5KB` has no GetPassword vtable slot. `FindHIDDevice` calls it
   directly with the just-opened handle.
3. **Inventory §4.2** omits the `Fw=0x1a` wired branch, the Psd skip
   condition (`Psd[0]=Psd[4]=Psd[5]=0`), the consumer-interface flag
   (`0x000C`/1, length field 3), and the fact that the dongle flag is
   logged but not acted on inside `FindHIDDevice`.
4. **`wireless.md` cmd `0x09`:** correct for the dongle (palette write), but
   the inventory's "cmd `0x09` = GetPower" reading of `FUN_004908c0` does
   not transfer to the dongle. On the dongle there is no GetPower slot;
   status is slot 31 cmd `0x4a`.
5. **`wireless.md` write retries ("up to 5 tries"):** decompiled
   `FUN_004862f0` sends up to 6 times per packet (initial + 5 resends).
   `decompiled` wins over the `third-party` summary.
6. **`wireless.md` §0x07:** the reply byte `0` case is not just correlation
   with a later `0x0a` notification — the watcher *blocks* on that
   notification (payload[1] == 1) before reading the Psd, and a failed
   `0x07` is non-fatal (proceeds after 20 ms). Also confirmed: `0x07` reply
   is cached at `+0x238` and gates ApplySetting, but no writer re-sends it.
7. **`wired.md` header:** bytes 2–5 are sub/0/total/index (decompiled core
   `FUN_0048b4d0`), not a 4-byte address `A0..A3` as the `inferred` layout
   there has it. Byte 6–7 length LE and report `0x06` for `Fw=24` agree.
   The "no checksum" claim holds for `CDevG5KB` only; the `CDevG5MS`
   report-`0x09` transport does checksum byte 1.
8. **Cmd `0x88` (§8 caveat of the inventory, resolved):** wired `0x88` is a
   *read* request (`FUN_0048c080`, GetRealData); dongle `0x88` is the
   realtime *write* (slot 14). Same byte, opposite direction, different
   framing. Wired realtime write is cmd `0x08`.
9. **`related-protocols.md` dongle `0x06`:** confirmed decompiled as
   `CDev3632` ResetDevice (slot 32, len 1) — factory reset, never send.
   Its wired twin is cmd `0x11`, confirming the `0x11` wired reset entry.

## Open unknowns

- Who assigns the `CDevG5KB` delegate pointer `this+0x23c`, and the exact
  member names of the enumeration-record length fields (`[-4]`…`[-1]`).
- The `this+0x293` byte in the `CDevG5MS` template: the signalled-and-equal
  branch is labelled "CRC err" as decompiled; the receiver that sets it
  (`ServiceThread_G5`, `FUN_0048ad50`, reads 8-byte packets with
  byte1==`0x0a` && byte2==`0x06` into a ring) was only skimmed.
- `FUN_004473e0` (called when m_bOnline == 0): exact UI text/behaviour.
- Slot 15's method name (music data is inferred from cmd `0x8e` and
  neighbouring strings, not from a log line in the slot body).
- Packet byte 11 of the `0x05` reply (`01` on the confirmed F75) — the OEM
  app never reads it.
- `Fw=0x1a` devices: which product uses the `0xFF02`/520+8 wired filter.
