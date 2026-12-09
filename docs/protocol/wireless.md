# 2.4G dongle protocol

The F75's 2.4G dongle enumerates as USB `3554:fa09` ("Compx 2.4G Wireless Receiver").

Evidence labels in this file: `confirmed` (seen on a real F75), `capture` (seen in a USB capture of the OEM software, in `research/captures/openrgb-f99/`), `third-party` (read from the public WebHID configurator at https://github.com/TrueIG/AULA-F75-configurator; protocol facts only — that project carries no license file, so none of its code or text is reproduced here), `decompiled` (read from the OEM software; see the notes in [oem/](oem/handshake.md)), or `inferred`. Labels combine where sources agree. Where `confirmed` device behaviour and `decompiled` OEM code disagree, both facts are kept and labelled as such; a `decompiled` claim never overwrites a `confirmed` one.

## Interfaces

| Interface | Role | HID usage page | Reports |
|---|---|---|---|
| 0 | Boot keyboard | `0x01` / `0x07` | 8-byte boot report |
| 1 | Vendor, media, system, NKRO, mouse | `0xFF02`, `0x0C`, `0x01` | `0x13` vendor in/out (19 bytes after the ID), `0x05` consumer, `0x03` system, `0x04` NKRO bitmap, `0x07` mouse |
| 1 | Vendor feature | `0xFF04` | `0x06` feature, 7 bytes. Unused so far |

Evidence: `confirmed`, from the dongle's report descriptor. The vendor node answers to `06 02 ff` at the start of its report descriptor under `/sys/class/hidraw`.

## Packet

Every vendor message is 20 bytes on `hidraw`, report ID included.

| Byte | Meaning |
|---|---|
| 0 | Report ID `0x13` |
| 1 | Command |
| 2 | Packets in this message (`total`) |
| 3 | Index of this packet, from 0 |
| 4 | High nibble: sub-mode. Low nibble: payload length |
| 5..18 | Payload, 14 bytes |
| 19 | Sum of bytes 0..18, mod 256 |

Evidence: `confirmed`. The F75 accepted a query built this way and replied with a valid checksum.

Byte 4 reads the same way for every command seen: the low nibble is the number of meaningful payload bytes in this packet, and the high nibble is zero except for `0x88`, where it is the sub-mode. Host-to-keyboard packets go as control transfers (SET_REPORT, output report `0x13`, interface 1). Keyboard-to-host packets arrive as interrupt transfers on endpoint 2. No GET_REPORT transfer appears in any capture, and no interrupt output transfer appears either.

Evidence: `capture`, all six captures in `research/captures/openrgb-f99/`.

## Commands

| Byte | Name | Direction | Evidence |
|---|---|---|---|
| `0x01` | Set keymap matrix | host to keyboard | `third-party`; OEM layer handling `decompiled` (see [oem/keymap.md](oem/keymap.md)) |
| `0x02` | Set per-key colors | host to keyboard, echo per packet | `third-party`; echo `capture` (F99); OEM `decompiled` |
| `0x03` | Set macro buffer | host to keyboard, echo per packet | `decompiled` (see [oem/macros.md](oem/macros.md)); no real-F75 macro bytes in this repo |
| `0x04` | Set LED settings | host to keyboard, echo per packet | `third-party`; echo `capture` (F99); OEM block builder `decompiled` |
| `0x05` | Model ID / Psd | host to keyboard, reply | `confirmed`; reply `capture` (F99); OEM reads 6 bytes `decompiled` |
| `0x06` | **DANGER — ResetDevice (factory reset)** | host to keyboard, no reply waited | `decompiled`. **Never send** (see below) |
| `0x07` | Online query | host to keyboard, reply | `third-party`; reply `confirmed`, `capture` (F99); watcher logic `decompiled` |
| `0x09` | Set RGB palette table | host to keyboard | `third-party`; dongle meaning `decompiled` (not GetPower — see below) |
| `0x0a` | Event | keyboard to host; OEM also has a host write path (slot 30, `decompiled`) — **do not send on this evidence** | `third-party`; `capture` (F99); dispatcher `decompiled` |
| `0x41` | Get keymap matrix | host to keyboard, reply | `third-party`, framing `confirmed` |
| `0x42` | Get per-key colors | host to keyboard, reply | `third-party`, framing `confirmed` |
| `0x43` | Get macro buffer | host to keyboard, reply | `decompiled` (see [oem/macros.md](oem/macros.md)) |
| `0x44` | Get LED settings | host to keyboard, reply | `third-party`, layout `confirmed`; `capture` (F99) |
| `0x49` | Get RGB palette table | host to keyboard, reply | `third-party`, framing `confirmed` |
| `0x4a` | Get status (battery) | host to keyboard, reply | `third-party`, reply `confirmed`; OEM reads 1 byte `decompiled` |
| `0x88` | Realtime LED colors | host to keyboard, no reply | `third-party`; `capture` (F99); no reply `confirmed`. **Wireless only**: wired `0x88` is a read — see [wired.md](wired.md) and [oem/handshake.md](oem/handshake.md) |

A get command is its set command with bit 6 set: `0x01|0x40 = 0x41`, `0x02|0x40 = 0x42`, `0x04|0x40 = 0x44`, `0x09|0x40 = 0x49`. Evidence: `third-party`, and the pairing of replies below is `confirmed`. The macro pair follows the same shape in the OEM code: `0x03|0x40 = 0x43` (`decompiled`, [oem/macros.md](oem/macros.md)). `0x07` and `0x4a` have no set partner in the source. `0x05` is the older model query.

On the dongle there is no GetPower command: the OEM's slot-8 power stub returns 0 for the F75 classes, and the `0x4908c0` cmd-`0x09` GetPower read belongs to the mouse class (`CDevG5MS`) on a different 520-byte framing. Status on the dongle is slot 31, cmd `0x4a`, 1 byte read (`decompiled`, [oem/status-and-knob.md](oem/status-and-knob.md)). Cmd numbering is shared across classes; the framing is not. Firmware/bootloader/update commands are never sent in this repo (AGENTS.md), on either transport.

Sub-mode (byte 4 high nibble) selects the block for the matrix commands: `0` is the normal layer, `1` is the Fn layer. Evidence: `third-party`; the matrix-get reply echoes sub-mode `1` in byte 4's high nibble for the Fn layer, `confirmed`. The OEM parser, FillMatrix and ApplySetting handle layers `0`–`3` (normal, FN1, FN2, TAP) gated by `LayerMask` and dirty bits (`decompiled`, [oem/keymap.md](oem/keymap.md)); the F75 `KB.ini` defines only FN1, so layers 0 and 1 are the ones written in practice. All other blocks use sub-mode `0`, except macro writes where the sub-mode is the 512-byte block number (`decompiled`, [oem/macros.md](oem/macros.md)).

## Handshake

The OEM software opens every session the same way. Evidence: `capture` (F99) for the wire order; the watcher logic below is `decompiled` ([oem/handshake.md](oem/handshake.md)).

1. Send the `0x07` online query. The reply comes about 1 ms later and carries one payload byte.
2. Wait for the `0x0a` link-up event (`02 01 00 00`). In four captures it has already arrived when the query is answered, and the reply byte is `01`. In two captures it arrives seconds later, the reply byte is `00`, and the software waits for the event before continuing.
3. Send the `0x05` model query, once the link-up event has been seen. A second `0x0a` event follows the model reply by about 2 ms.

`decompiled` resolves step 2: a `0x07` reply byte of `1` means proceed immediately; `0` means the watcher *blocks* on direct reads (infinite timeout) until a `0x0a` packet with payload[1] == `1` arrives, then sleeps 200 ms before the Psd read. A failed `0x07` is non-fatal: the watcher sleeps 20 ms and proceeds to the Psd read anyway. The reply byte is cached as the online flag and gates ApplySetting, but no writer re-sends `0x07` before colour writes. Bluetooth receivers (device path containing `pid&fa07`) skip the hello entirely. The Psd read is 5 attempts on the dongle; failure exits the watcher.

## `0x05` model ID

Request: `13 05 01 00 00 ..00 19`.

Reply from a real F75: `13 05 01 00 0a 03 00 00 00 00 cd 01 00 .. 00 f4`. Byte 10 is the model ID. `0xCD` is the F75 and `0xA4` is the F99.

The formerly unexplained bytes are resolved by the OEM code (`decompiled`, [oem/status-and-knob.md](oem/status-and-knob.md)): byte 4 is the payload-length nibble (`0x0a`, 10 meaningful payload bytes); bytes 5–10 are payload[0..5], the 6-byte Psd (`03 00 00 00 00 cd` on the F75 tri-mode row; byte 10 is Psd[5], the model byte); bytes 11–14 are payload[6..9] (`01 00 00 00` in the confirmed reply), which the OEM never reads — it requests exactly 6 bytes. Do not label byte 11 a firmware or dongle version: in the OEM app the displayed firmware version is the dongle's USB `bcdDevice` word from `HidD_GetAttributes`, formatted `V%X.%X.%X` by nibbles, and it is not carried in any vendor packet traced here (`decompiled`).

Evidence: `confirmed` on the F75; the same shape with `a4` at byte 10 in the F99 captures, `capture`; the Psd comparison and 6-byte request are `decompiled`.

## `0x07` online

Request: one packet, byte 4 = `0x00`, no payload: `13 07 01 00 00 ..00 1b`. Reply payload is one byte: `01` means the keyboard is awake and the watcher proceeds immediately; `00` means not yet awake and the watcher blocks waiting for the `0x0a` online event (payload[1] == `1`) before reading the Psd. A failed `0x07` is non-fatal (proceed after 20 ms). `confirmed`: a real F75 replied `13 07 01 00 01 01 00 .. 1d`, payload `01`. Evidence: `third-party` for the awake interpretation, `capture` for the correlation, `decompiled` for the blocking-wait and proceed-anyway logic ([oem/handshake.md](oem/handshake.md)). The Bluetooth-receiver path (`pid&fa07`) skips this hello entirely (`decompiled`). No writer re-sends `0x07` before colour writes; the cached online flag only gates ApplySetting (`decompiled`).

## `0x0a` event

In the captures the keyboard sends this command unsolicited. It is a single packet with a 4-byte payload. Three payloads appear in the F99 captures:

| Payload | When |
|---|---|
| `02 01 00 00` | Unsolicited, once per capture, before or after the `0x07` query (link up) |
| `05 <v> 01 00` | About 2 ms after each model ID reply; `<v>` is `53` to `5d` across captures |
| `07 00 00 00` | After each `0x02` write, sometimes repeated seconds later |

In the breathing capture a second `05` event arrives mid-stream with `<v>` one less than the first (`5d` to `5c`). What the dispatcher does with these fields is below; the meaning of `<v>` itself remains unresolved.

In the source's input handler, byte 5 equal to `2` is an online-change event and byte 6 is the new online flag (`1` awake). Other byte-5 values are ignored by the source. Evidence: `third-party`. Not observed in our readback session. The payload table above is `capture` (`F99-handshake.pcapng` frames 37 and 79; `F99-red-full-keyboard-breathing.pcapng` frames 47 and 189; `F99-7-keys-red.pcapng` frame 309 and following).

`decompiled` ([oem/handshake.md](oem/handshake.md), [oem/status-and-knob.md](oem/status-and-knob.md)): the dongle receive dispatcher treats cmd `0x0a` specially — if payload[0] == `2` it stores payload[1] as the online flag; every `0x0a` packet is also forwarded to the UI as message `0x7eb` with `wParam` = the u16 at payload[0..2]. No consumer of the captured `05 <v> 01 00` payload type was found in the traced code, so calling `<v>` a battery level stays `inferred` from captures only.

The OEM also has a host-to-keyboard `0x0a` path: `CDev3632::SetOnBoard` sends cmd `0x0a` with 1 payload byte and waits for an ack (`decompiled`). Whether that write is ever exercised for the F75 was not found. Do not send it on this evidence.

## `0x4a` status

Request as for `0x07`. Reply payload byte 0 is the battery percentage, taken as valid when at most 100. Evidence: `third-party`. `confirmed`: a real F75 replied `13 4a 01 00 02 55 01 00 .. b6`, payload `55 01` — battery 85%.

`decompiled` ([oem/status-and-knob.md](oem/status-and-knob.md)): the OEM requests exactly 1 byte for `0x4a` in both framings (`CDev3632::GetOnBoard`), so payload byte 1 is unread by it and its meaning stays unknown; no charging flag exists in any read the OEM performs (the percent is a single byte, no bit tested). The OEM names this pair GetOnBoard/SetOnBoard (`0x4a`/`0x0a`), and it does not surface the value for the F75: every F75 `KB.ini` row sets `ShowPower=0` (`data`), and both F75 GetPower slots are stubs, so the OEM app never displays F75 battery even though the dongle answers `0x4a`. The read itself is safe and `confirmed`.

## Macros (`0x03` set / `0x43` get)

Resolved by decompilation ([oem/macros.md](oem/macros.md)); the third-party source simply cannot edit macros, which is why this file previously called the format unknown. No macro bytes from a real F75 exist in this repo (the factory readback has no type-`0x03` entries), so every byte below is `decompiled` or `inferred`, not `confirmed`.

One flat buffer, sent whole. Layout (`decompiled`): a directory of N entries `[addr u16 LE, size u16 LE]` (`addr` from buffer start, directory included), then records `[name_len u8][name][event × M]`. `name_len` counts UTF-16LE name bytes (max 30 chars / 60 bytes, no terminator); `size` includes the name. The directory holds at most 100 macros. `MacroBufferSize` defaults to `0x1000` (4096) and is unset in every F75 row (`data`), so the F75 budget is 4096 bytes; no footer magic is written.

Each event is 4 bytes (`decompiled`): byte 0 = `(kind<<4) | (release<<7) | ((delay>>16)&0xf)`, bytes 1–2 = delay big-endian (20-bit, clamped to `0xfffff`; units inferred milliseconds), byte 3 = code. Kinds: 0 key, 1 modifier, 2 mouse button, 3 mouse move X, 4 mouse move Y, 5 mouse wheel. The release bit is never set for kinds 3–5.

Matrix binding is a type-`0x03` entry `03 <mode> <count> <buffer ID−1>` (see Keymap matrix below). Loop modes on the wire are 1 (count = N), 2 (count written 1) and 4 (count written 1); the text assignment (until released / until any key pressed) is `inferred` — confirm by capture.

Dongle write: cmd `0x03`, sub-mode = 512-byte block number, each block cut into 14-byte packets with echo ack per packet, 100 ms sleep between blocks (`decompiled`). A 4096-byte buffer is 8 blocks. Dongle read: one `0x43` request packet (`13 43 01 00 00 …`), replies reassembled by index for the caller-supplied length, 3 request retries on timeout (`decompiled`). Only macros bound to a key in some layer enter the buffer; with nothing bound the OEM sends no macro write at all, so clearing behaviour on the device is unproven. (The binary holds a second, identical copy of the macro builder — same mapping, not a second format — and a genuinely different macro format for a sibling class; neither changes the bytes above. `decompiled`, [oem/macros.md](oem/macros.md).)

## DANGER — factory reset (`0x06`)

**DANGER — never send `0x06` on the dongle.** The OEM uses cmd `0x06` (sub 0, 1 payload byte, reply wait skipped) for `CDev3632::ResetDevice`, vtable slot 32 — a whole-device factory reset (`decompiled`, [oem/handshake.md](oem/handshake.md), [oem/settings.md](oem/settings.md)). The payload byte value is caller-supplied and was not resolved. Its wired twin is cmd `0x11` in [wired.md](wired.md). This matches the earlier `related` claim for dongle `0x06`, now `decompiled`. Firmware/bootloader/update commands are likewise never sent (AGENTS.md).

## Multi-packet transfer

Blocks are up to 504 bytes, so most reads and writes span several packets. Packets carry 14 payload bytes each.

### Reads

`third-party`, framing `confirmed` on a real F75:

1. The host sends one request packet: `total = 1`, `index = 0`, byte 4 = `sub << 4` (payload length 0).
2. The keyboard replies with `total` packets. Each reply packet has byte 4 = `sub << 4 | len`, where `len` is that packet's payload length (14 except, possibly, the last).
3. The host reassembles by packet index: concatenate `payload[0..len]` for index `0..total-1`. The transfer is complete when the packet with `index + 1 >= total` arrives and every index is present.
4. A reply whose command byte has bit 7 set, or whose `total` byte has bit 7 set, fails the attempt. A timeout (1000 ms in the source) fails the attempt.
5. Up to 3 attempts. The pending queue is cleared before each attempt, and 100 ms passes between attempts.

Reply command bytes on the wire are the get command itself (`0x41`, `0x42`, `0x44`, `0x49`, `0x4a`), confirmed. Block sizes read from a real F75:

| Block | Get | Sub | Size | Packets |
|---|---|---|---|---|
| Keymap, normal layer | `0x41` | 0 | 504 | 36 |
| Keymap, Fn layer | `0x41` | 1 | 504 | 36 |
| LED settings | `0x44` | 0 | 128 | 10 |
| RGB palette table | `0x49` | 0 | 490 | 35 |
| Per-key colors | `0x42` | 0 | 378 | 27 |

### Writes

`third-party`. The data is cut into 14-byte packets. For each packet the host sends `total`, `index`, and byte 4 = `sub << 4 | chunk length`, then waits for an acknowledgement packet with the same command (matched on the low 7 bits). The current packet is accepted when the ack's `total` byte has bit 7 clear and its `index` byte equals the packet's index. Up to 5 tries per packet, 100 ms between tries — but see the correction below. After a whole block is written, the source waits 60 ms and reads the block back to verify it. No write was sent while working on the readback below.

`decompiled` correction ([oem/handshake.md](oem/handshake.md)): the OEM dongle writer (`AccessData`) sends each packet **up to 6 times** (initial send + 5 resends) on echo timeout/CRC, with 15 ms pacing before each packet (10 ms for realtime `0x88`/music); a wrong echo index aborts the whole transfer. Cmd `0x06` and cmds with bit 7 set skip the echo wait. The `decompiled` count wins over the `third-party` "up to 5 tries" summary.

The F99 captures confirm the per-packet wait for `0x04` and `0x02`: the keyboard echoes each written packet back byte-identical, usually within about 9 ms (median). Some packets are slow. Packet 2 of the `0x04` write took 192 ms in one capture and 991 ms in another; in the handshake capture the host resends packet 2 every about 1.01 s (six sends) and the echo arrives only at the last frame of the capture. Packet 17 of the `0x02` write took 81 ms and 106 ms in its two rounds. Evidence: `capture` (`F99-handshake.pcapng` frames 135-171; `F99-7-keys-red.pcapng` frames 157-195 and 197-309).

### Realtime (`0x88`)

`third-party`. Fire-and-forget: no acknowledgement is awaited, and the host waits 10 ms before each packet. Two sub-modes:

| Sub | Payload | Meaning |
|---|---|---|
| `0x1` | Color groups: `R G B count led*count`, repeated | Per-LED colors, by LED index (see keymap) |
| `0x2` | `R G B` | One color on every key |
| `0x0` | Planar whole frame: all R, then G, then B planes, 378 bytes | Sibling-device branch only (`decompiled`, [oem/lighting.md](oem/lighting.md)): taken when a device-impl flag the F75 subclass constructors do not set equals 1. Not the F75 path |

A realtime frame's encoded groups must not exceed 200 bytes (`RT_MAX` in the source). Black keys may be omitted from the groups. `decompiled`: the OEM music renderer truncates a built frame to 200 bytes if it exceeds that (which can cut a group short), and emits groups in first-appearance colour order over key-record order.

The F99 captures use the same stream. Sub-mode `0x1` cuts the group stream into 14-byte packets, and the key bytes are LED indexes, `0x00` to `0x70` on the F99, not HID usage IDs. In the one-key capture the only key byte ever sent is `0x2c`, and the capture is named for the letter U; the F99 layout puts U at LED index 44 (`0x2c`), as does the F75 layout in [keycodes.md](keycodes.md). A group with count 0 also appears, as one `ff0000` group with no keys: the handshake capture sends it 16 times in a row, and the sound-wave capture sends it once just before its first real frame.

`decompiled` confirms the key-byte reading for the F75 path ([oem/lighting.md](oem/lighting.md)): sub-`0x1` key bytes are the key record's LED index, not HID usage IDs and not key-record ordinals. Any reading of byte `0x2c` as the HID Space usage is wrong for this stream — on the F75, Space is LED 35 and U is LED 44 = `0x2c`, which fits the capture's name. Sub-`0x2` is a plain 3-byte `R G B` (channel-permuted by `RGBIndex`), also used as a 3-zero-byte keepalive/clear when a frame builds no groups. The sub-mode nibble is a wireless-transport feature: wired realtime is cmd `0x08` sub 0 always (see [wired.md](wired.md)).

```
13 88 01 00 23 ff 00 00 .. be      solid red
13 88 02 00 1e 00 1c e7 06 2b 31 26 32 27 2d 00 9f ff 01 6b
13 88 02 01 11 2c 00 .. db
```

Evidence: `capture` from the F99 captures; `aula-proto` rebuilds these bytes exactly. Realtime frames are live only. The source restores the firmware effect afterwards by writing the LED settings block back. Evidence: `third-party`. `decompiled` ([oem/lighting.md](oem/lighting.md)): the OEM's ApplySetting sets a pause flag (while set, `0x88` sends are no-op successes), sleeps 200 ms, re-reads/patches/rewrites the LED block, sleeps 50 ms, then clears the flag.

In the F99 captures, while an effect runs the OEM software streams `0x88` messages back to back and sends nothing else on the vendor channel between them. Rates seen, median time between message starts:

| Capture | Mode | Interval | Packets in a message |
|---|---|---|---|
| `F99-1-key-letter-u-rainbow` | per-key, 1 key | 31.5 ms | 1 |
| `F99-red-full-keyboard-breathing` | solid | 33.4 ms | 1 |
| `F99-red-sound-waves` | per-key | 47.4 ms | 1-2 |
| `F99-7-keys-colorful-starts-with-blue` | per-key | 62.5 ms | mostly 3 |

Packets inside one message go out about 10.5 ms apart. The sound-wave stream is about 21 messages, or 37 packets, per second. When no effect is running but a frame has been sent, the OEM software resends that same frame about every 990 ms: solid black 31 times in the colorful capture, the count-0 red packet 49 times in the seven-keys-red capture. Merge requests !3026 and !3027 say direct mode needs this steady stream or the keyboard reverts to its built-in lighting; the captures show the resend pattern but not the timeout.

Evidence: `capture`. Rates and repeats per capture are in `research/captures/openrgb-f99/README.md`.

`decompiled` contradiction, kept beside the captures ([oem/lighting.md](oem/lighting.md)): in the F75 (`CDevG5KB`/`CDev3632`) code there is **no `0x88` sender for plain firmware effects** — effect preview is screen-only (no `SetRealData` call in the preview builder) and effect selection writes the firmware block via ApplySetting. The only `SetRealData` caller on the F75 path is the music renderer. So the F99 breathing/effect streams above must come from a different device class in the same binary (e.g. `CDev916KB`); unresolved. Do not read the F99 capture stream as F75 OEM behaviour for plain effects.

Music modes `tc_music_mode1..11` are app-side animation styles, not firmware modes: no mode byte, slot or palette is involved (`decompiled`). The music renderer loads host-side ET movement groups, maps audio bands onto key groups, and streams per-key colours as `0x88` sub-1 groups (LED-index key bytes) or a sub-2 solid colour (`decompiled`). The name loader loads modes 1–10; mode 11 ("Paoma") is defined in the strings but not loaded by it.

## LED settings block (`0x44` get / `0x04` set)

128 bytes. Layout `confirmed` on a real F75 for the named fields. The OEM builder (`decompiled`, [oem/settings.md](oem/settings.md) and [oem/lighting.md](oem/lighting.md)) is a read-modify-write client: it reads the block, checks the `5a a5` footer (retrying up to 5 times), rewrites only the named fields below, and writes the whole 128-byte block back — every other byte is preserved from the read-back. The third-party source does the same read/write-whole-block flow. Named-field meanings that follow are `decompiled` unless marked `confirmed`/`related`.

| Offset | Size | Meaning |
|---|---|---|
| `0x00`–`0x02` | 3 | Not named by the OEM builder; preserved. (`related` claims polling rate at `0x01` from a sibling model — unconfirmed for the F75; the OEM keyboard parser has no polling setting. Do not write byte `0x01` to change polling.) |
| `0x03` | 1 | Debounce value, written when `ShowDebounce != 0` (`decompiled`). Stored byte is a zero-based stage index; the dialog displays value + 1. All F75 rows set `ShowDebounce=0x04000101` (`data`), but no bit inside that dword is tested in the code searched |
| `0x04`–`0x08` | 5 | Not named; preserved |
| `0x09` | 1 | Custom flag: `1` iff the selected UI index equals `GaoshouIndex` (18 on the F75, `data`), else `0` (`decompiled`, [oem/lighting.md](oem/lighting.md)). The third-party rule (flag = mode byte 21) gives the same bytes on the F75, because UI 19's hardware byte is 21 — same result, different mechanism |
| `0x0a` | 1 | Lighting mode (effect ID table below): the `LedOpt` hardware byte for the selected UI entry (`decompiled`) |
| `0x0b` | 1 | `StartGp + GaoshouGroupIndex` (char addition): the Gaoshou group base, **not** a direction byte (`decompiled`, [oem/lighting.md](oem/lighting.md)). `StartGp` defaults to `0x20` and no F75 row sets it (`data`); group 0 therefore writes `0x20`, matching the `confirmed` readback value |
| `0x0c`–`0x0e` | 3 | Not named; preserved |
| `0x0f` | 1 | Not named; preserved. (`related` claims Windows-key lock here — the OEM builder does not write it for the F75; Lock Win is an assignable key function, not a config byte. Unconfirmed.) |
| `0x10`–`0x11` | 2 | Not named; preserved |
| `0x12`–`0x15` | 4 | Side-light fields, written only under the `ShowSideLED` gate (default 0, absent on F75 rows — preserved) (`decompiled`) |
| `0x16` | 1 | Value byte of the check+combo settings pair; written always. Its UI label was not resolved (`decompiled`) |
| `0x17` | 1 | Inverted checkbox byte, written only if `ShowAutoDetect == 1`; absent on F75 rows, so preserved (`ff` in the real block reads as "unset", `inferred`) (`decompiled`) |
| `0x18` | 1 | Sleep timer, raw value (seconds / 30; table below). Raw `0` = off (`decompiled`) |
| `0x19` | 1 | Not named; preserved |
| `0x1a` | 1 | Wheel/knob mode byte, written only if `WheelMode != 0`; absent on F75 rows, so preserved (real value `01`, `confirmed`) (`decompiled`) |
| `0x1b` | 1 | Preserved, except by the one-byte `CfgVal` poke, which is commented out in all F75 rows (`;CfgVal=0x001b`, `data`) — as shipped it does nothing. (`related` claims OS mode here — unconfirmed for the F75.) |
| `0x1c`–`0x1f` | 4 | Not named; preserved |
| `0x20`–`0x31` | 18 | Not named; preserved |
| `0x32`–`0x35` | 4 | Second side-light block, written only under the side-LED gate (first branch); preserved on F75 (`decompiled`) |
| `0x36`–`0x37` | 2 | Not named; preserved |
| `0x38`–`0x39` | 2 | Always `ff ff`, written on every save immediately before the effect slots (`decompiled`, [oem/lighting.md](oem/lighting.md)) |
| `0x3a` | 38+ | Effect slots, 2 bytes each from `0x3a` (below). **The OEM writes only slots 0–15 on the F75** (`decompiled`): the count is a CLedDlg-init side effect — 20 non-empty `tc_kb_led` names minus the 4 `LedMask=0x22120`-hidden entries (UI 6, 9, 14, 18) = 16. Slots 16–19 (Blossoming, Storm, Self-define, OFF) are never written by this app on the F75; they keep whatever the preceding `0x44` read returned. Pairs at `0x60`+ in a real block are therefore preserved firmware values, not OEM-written slots |
| `0x7e` | 2 | Footer magic: `5a a5`. Checked on load, not written by the builder (`decompiled`) |

The source refuses a block whose footer is not `5a a5`. Setting the mode also sets the custom flag: the third-party source uses `1` for mode `21`, `0` otherwise, while the OEM builder compares the selected UI index against `GaoshouIndex` (see `0x09` above) — identical bytes on the F75. No direction field exists in the F75 block: `0x0b` is the Gaoshou group base, and the OEM F75 writer never reads the `LedOpt` direction column (a sibling device class does; that does not transfer). Brightness and speed live only in the slots.

In the F99 captures the `0x44` read is one empty packet, `13 44 01 00 00 ..00 58`. The reply is 10 packets carrying the same 128 bytes, the last packet carrying 2 bytes, `5a a5`. The OEM software then writes a 128-byte stream back under `0x04`, cut into packets the same way, and each packet is echoed (see Writes). The first write changes stream byte 10 from `12` (as read) to `15`; the next read returns `15`, and the second write sends it back unchanged. Byte 10 is the mode byte in the layout above. Evidence: `capture` (`F99-handshake.pcapng` frames 113-171; `F99-7-keys-red.pcapng` frames 135-195 and 311-371); the layout itself is `confirmed` on the F75, `third-party` for the write-back flow.

### Effect slots

At `0x3a`, two bytes per slot, in source effect order (slot table below):

| Byte | Meaning |
|---|---|
| 0 | Brightness (the source's slider runs 0–9) |
| 1 | High nibble: speed (the source's slider runs 0–4). Low nibble: color index, 0–6 for a palette color, 7 for multicolor |

Color index `7` means multicolor and has no palette entry of its own.

`decompiled` ([oem/settings.md](oem/settings.md), [oem/lighting.md](oem/lighting.md)): brightness and speed bytes are hardware values translated through the `LightHW`/`SpeedHW` tables, not UI slider positions (on the F75 both lists are the identity `0..9` / `0..4`, `data`, so index, UI value and hardware byte coincide); the colour nibble is masked to the low nibble, and when an effect entry's random-colour flag is set the nibble comes from the `RandomVal` device field (KB.ini default 7) instead of the entry. Only the first 16 slots are written by the OEM on the F75 (see `0x3a` above); slots 16–19 in a read-back block are firmware defaults the OEM preserved, not OEM values — e.g. the factory slot 14 read-back (brightness 2, speed 3) is not the OEM fresh-profile default (brightness index 9, speed index 4).

### Effects

| Mode | Slot | Name | Speed | Color | Multi | Notes |
|---|---|---|---|---|---|---|
| 0 | 19 | Off | – | – | – | OEM `LedOpt20` entry 19 sits at `0x60`, beyond the 16 slots the OEM writes — preserved from the device, never written by the OEM app on the F75 (`decompiled`, [oem/lighting.md](oem/lighting.md)) |
| 1 | 0 | Static | no | yes | yes | Fixed color |
| 2 | 1 | Breathing | yes | yes | yes | |
| 3 | 2 | Rainbow | yes | no | no | |
| 4 | 3 | Flash away | yes | yes | yes | |
| 5 | 4 | Raindrops | yes | yes | yes | |
| 6 | 5 | Rainbow wheel | yes | yes | yes | Offered by the third-party source, but the OEM masks UI 6 out (`LedMask` bit 5) while still writing slot 5 (`decompiled`) |
| 7 | 6 | Ripples | yes | yes | yes | |
| 8 | 7 | Twinkling stars | yes | yes | yes | |
| 9 | 8 | Shadow | unknown | unknown | unknown | Source marks it missing; it does not offer it. OEM also masks UI 9 (`LedMask` bit 9) but writes slot 8 |
| 10 | 9 | Snake | yes | yes | yes | |
| 11 | 10 | Neon stream | yes | yes | yes | |
| 12 | 11 | Reactive | yes | yes | yes | |
| 13 | 12 | Sine wave | yes | yes | yes | |
| 14 | 13 | Scanning | unknown | unknown | unknown | Source marks it missing; it does not offer it. OEM also masks UI 14 (`LedMask` bit 13) but writes slot 13 |
| 15 | 14 | Windmill | yes | no | no | Mode read back from a real F75 |
| 16 | 15 | Color waterfall | yes | no | no | Last slot the OEM writes on the F75 (slot 15 of 16) |
| 17 | 16 | Blossom | yes | no | no | Slot 16 is beyond the OEM's 16 written slots — preserved, never written on the F75 (`decompiled`) |
| 18 | 17 | Storm | unknown | unknown | unknown | Firmware-only in the source; it does not offer it. OEM masks UI 18 and does not write slot 17 |
| 21 | 18 | Custom | no | no | no | Uses the per-key colors block; sets the custom flag. Slot 18 is beyond the OEM's written range — preserved |

Evidence: `third-party` for the base table; the OEM masking and slot-write notes are `decompiled` ([oem/lighting.md](oem/lighting.md)). Modes 19, 20 and 22+ are not named by the source; the tail bytes at `0x60` look like further slot pairs and are preserved firmware values beyond the OEM's 16 written slots, and the RGB table holds more palettes than the source addresses. Custom is mode `21` here, matching the OEM `LedOpt19` hardware byte (`data`, [oem/device-data.md](oem/device-data.md)); one `related` source reports 32 = Custom from a hardware sweep — unresolved, and the wire value still needs a capture before any encoder relies on it.

### Sleep timer

Raw value at `0x18`. The source offers these values; for each, raw = seconds / 30:

| Seconds | 60 | 90 | 120 | 180 | 240 | 300 | 600 | 900 | 1200 |
|---|---|---|---|---|---|---|---|---|---|
| Raw | 2 | 3 | 4 | 6 | 8 | 10 | 20 | 30 | 40 |

A real F75 read back raw `2` (60 s). `decompiled` ([oem/settings.md](oem/settings.md)): raw `0` means sleep off (written when the settings off-flag is set; off is not an entry in either list). Raw `1` (30 s) exists only in the parser default list installed when a device row has no sleep lists — the F75 tri-mode/KR rows list 60 s upwards, and the wired row has no lists, so it falls back to the parser defaults. Whether the F75 firmware itself accepts raw `1` was not observed. The timer applies to wireless mode. Evidence: `third-party`, value `2` `confirmed`, off/default mapping `decompiled`.

## RGB palette table (`0x49` get / `0x09` set)

490 bytes: 23 palettes of 7 colors (21 bytes each = 483 bytes), then a 7-byte trailer. Each color is `R G B`.

The palette for effect slot `s` sits at offset `(s + 1) * 21`. So palette 0 (offset 0) is not addressed by the source's effects, and slots 19–22 (offsets 420+) exist in the block but belong to no effect the source offers. The 7 trailer bytes are preserved verbatim; a real F75 read back `03 00 00 00 00 cd 01` there.

Evidence: `third-party` for addressing; size, count and trailer `confirmed`.

`decompiled` contradiction, kept beside the above ([oem/lighting.md](oem/lighting.md)): the OEM builds entry 0's palette at buffer offset 0 and sends `(count+1)*21` bytes (357 on the F75, count = 16) — or, when the device `CRC` flag is non-zero (F75 `CRC=1`), a 512-byte framed buffer with `5a a5` written at offset 506 and the rest zero. Either the firmware discards/shifts palette 0, or the third-party addressing describes the device's internal layout rather than the OEM wire buffer. Unresolved; do not overwrite the `confirmed` 490-byte read size with either write shape.

## Keymap matrix (`0x41` get / `0x01` set)

504 bytes per layer read back from a real F75: 126 entries of 4 bytes (`confirmed`). Entry `i` is the action for LED index `i`. Sub-mode 0 is the normal layer, sub-mode 1 is the Fn layer. LED indices, entry encoding and the keycode tables are in [keycodes.md](keycodes.md).

`decompiled` vs `confirmed` — both facts kept ([oem/keymap.md](oem/keymap.md), [oem/device-data.md](oem/device-data.md)): `MatrixLen=128` is the OEM's internal matrix capacity (loader byte, default `0x80`), so its layer buffers are 512 bytes, and with `CRC=1` it writes a `00 00 5a a5` footer at bytes 508–511 (entries 126–127), which would be 37 wireless packets with the last carrying 8 bytes. The wire matrix block is 126 entries / 504 bytes (`confirmed`): the real-F75 get returned 504 bytes (36 packets), so entries 126–127 are outside the observed device reply; whether the device stores or ignores the OEM's extra 8 bytes is unresolved. No LED index in the F75 data exceeds 89. Do not overwrite the `confirmed` 504-byte wire size with the `decompiled` 512-byte-capacity buffer.

Entry layout:

| Byte | Meaning |
|---|---|
| 0 | Type: `0x00` keyboard, `0x01` mouse, `0x02` media, `0x03` macro, `0x07`/`0x08` special function, `0x0d` Fn |
| 1 | Modifiers (type `0x00`), or function-specific |
| 2 | First HID usage (type `0x00`), or media usage high byte |
| 3 | Second HID usage (type `0x00`), or media usage low byte |

Evidence: `third-party`, and the factory normal layer read back from a real F75 matches it entry for entry (see the readback in `research/f75-readback.md`). The Fn entry itself reads `0d 00 00 00` at LED index 53 in both layers; the third-party source refuses to edit an entry of type `0x0d`, but that refusal is the source's, not the device's or the OEM app's: the F75 rows set `FnNotToSet=0` (`data`), so the OEM gate allows remapping the Fn position, and a new Fn assignment propagates to layers 0–2 (`decompiled`, [oem/keymap.md](oem/keymap.md)). Type-`0x03` entries are macro bindings `03 <mode> <count> <buffer ID−1>` (`decompiled`; see Macros above) — the format is no longer unknown. The OEM writes whole layers, never single entries, and writes the matrix before the macro buffer (`decompiled`). Writing the matrix is presumed persistent: the source writes it, waits, and verifies by reading it back. Evidence for persistence: `inferred` from that write-then-verify flow.

## Per-key colors (`0x42` get / `0x02` set)

378 bytes read back: 126 entries, stored planar — all red bytes first, then all green, then all blue. Entry `i` is the color of LED index `i`. Size and planarity `confirmed` on a real F75; the source derives the count as `length / 3` and reads `color[i] = (bytes[i], bytes[N+i], bytes[2N+i])`. Writing per-key colors while a firmware effect other than Custom is selected makes the source switch the mode to Custom (`21`) first. Writing is presumed persistent (write-then-verify), `inferred`.

`decompiled` write shape, kept beside the confirmed read size ([oem/lighting.md](oem/lighting.md)): the OEM's Gaoshou/Self-define path is the only per-key-colour writer in ApplySetting. For each dirty group it builds a planar buffer (plane stride 126) and calls SetGame with cmd `0x02`, sub-mode = group index, length **384** bytes (`MatrixLen=128 × 3`; 378 of those bytes are key data). On the F75 `GaoshouGroupNum=1` (`data`), so there is one group. This 384-byte write length does not replace the `confirmed` 378-byte read.

The F99 captures show a `0x02` write of the same 384-byte shape: after each `0x04` write in the seven-keys-red capture, the OEM software writes a 384-byte stream under `0x02` — 28 packets, the last carrying 6 bytes — and each packet is echoed back byte-identical (median 9 ms; packet 17 took 81 ms and 106 ms in the two rounds). The first round's bytes are `00` and `ff` only; the second adds `be`. A `0x0a` event with payload `07 00 00 00` follows. The `decompiled` F75 Gaoshou write above (cmd `0x02`, sub = group, 384 bytes = 378 key bytes) matches this stream's size and shape, which explains the length; what the F99 stream holds byte-for-byte, and whether its sub-mode semantics match, remains `capture`-level only for the F99. Evidence: `capture` (`F99-7-keys-red.pcapng` frames 197-309 and 373-489).

## Persistence

Evidence: `third-party`, from the source's save flow (write each dirty block, then read it back and compare):

| Command | Persists |
|---|---|
| `0x01` matrix, `0x02` colors, `0x04` LED settings, `0x09` RGB table | Yes (flash), verified by readback in the source |
| `0x03` macro buffer | OEM writes it after the matrix, only when at least one macro is bound (`decompiled`); persistence on a real F75 not `confirmed` (no macro bytes in the readback) |
| `0x88` realtime | No, live only |
| `0x06` reset | **DANGER — never send** (`decompiled` factory reset) |

## Observed on a real F75

Evidence: `confirmed`, over the 2.4G dongle, using the vendor hidraw node found through sysfs (`aula-hid` discovery and the `aula` CLI).

Read-only readback (full hex in `research/f75-readback.md`):

- `0x07` online reply payload `01`; `0x4a` status payload `55 01` (battery 85%).
- LED block: 128 bytes, footer `5a a5`, mode `15` (Windmill, slot 14: brightness 2, speed 3, color index 7), sleep raw `2`, custom flag `0`.
- Matrix blocks: 504 bytes each. Normal layer entries match the factory layout in [keycodes.md](keycodes.md) at every physical LED index, including LED 84 (the knob/wheel entry `07 00 00 1d`, normal layer only).
- Colors: 378 bytes, 126 entries; nine entries are pure blue, the rest black.
- RGB table: 490 bytes; every palette read back identical (`ff0000 00ff00 0000ff ffff00 ff00ff 00ffff ffffff`), trailer `03 00 00 00 00 cd 01`.

Write replies, from an `aula` session that sent `0x88` packets:

- `0x05` model ID: the reply to `model_query()` is `13 05 01 00 0a 03 00 00 00 00 cd 01 00 00 00 00 00 00 00 f4` (byte 10 `0xcd`, F75). Also seen as the reply to the same packet sent with `aula raw`.
- `0x88` solid color: `aula color ff0000` sent `13 88 01 00 23 ff 00 00 00 00 00 00 00 00 00 00 00 00 00 be` and exited 0. No reply packet arrived within 500 ms, and none within 3 s when the same packet shape was sent for white (`13 88 01 00 23 ff ff ff 00 ... 00 bc`).
- `0x88` per-key: `aula keys 00ff00 2c` sent `13 88 01 00 15 00 ff 00 01 2c 00 00 00 00 00 00 00 00 00 dd`, exited 0, and no reply arrived within 500 ms.
- No error or acknowledgement packet was observed for `0x88`; the dongle accepted every write. Whether the LEDs visibly changed could not be observed from the host side.
- `0x07` was not sent in that session. A final `aula color ffffff` left the board commanded to white. (The readback above did send `0x07` and got the `01` reply.)

## Throughput
Evidence: `confirmed` on a real F75 over the 2.4G dongle, measured
host-side with `aula play rainbow_wave` (alias `rainbow-wave`), 8 s per
run. `rainbow_wave` recolors every key every frame, so the planner
sends about 29 packets per frame throughout (deltas, with a keyframe
every 2 s). "Achieved fps" is frames rendered in the 8 s; the loop
drops missed intervals rather than bursting, so a shortfall means the
packet pacing, not the renderer, is the bottleneck.
| Target fps | Gap (ms) | Achieved fps | Packets/s sent | Avg packets/frame | Send errors |
|---|---|---|---|---|---|
| 15 | 0 | 15.0 | 434 | 28.9 | 0 |
| 15 | 2 | 15.0 | 433 | 28.8 | 0 |
| 15 | 5 | 6.9 | 196 | 28.5 | 0 |
| 15 | 10 | 3.5 | 101 | 28.7 | 0 |
| 30 | 0 | 29.9 | 863 | 28.9 | 0 |
| 30 | 2 | 13.8 | 395 | 28.7 | 0 |
| 30 | 5 | 6.3 | 180 | 28.8 | 0 |
| 30 | 10 | 3.5 | 100 | 28.6 | 0 |
| 60 | 0 | 59.8 | 1717 | 28.7 | 0 |
| 60 | 2 | 15.9 | 455 | 28.7 | 0 |
| 60 | 5 | 6.9 | 196 | 28.5 | 0 |
| 60 | 10 | 3.5 | 98 | 28.1 | 0 |
- The hidraw write never failed and never observably blocked: about
  41,000 packets across the matrix and not one write error. With a
  zero gap the loop sustained the full 60 fps target (about 1,717
  packets/s), so the host write path is not the bottleneck at any
  rate tried here.
- A nonzero gap caps the rate at roughly `1000 / gap` packets/s
  (about 455/s at 2 ms, 196/s at 5 ms, 100/s at 10 ms), which for a
  ~29-packet frame means about 16, 7 and 3.5 fps respectively.
- `aula play static` at 30 fps sent 4 packets in 8 s: the first frame
  as one solid packet, then nothing but the planner's 2 s keyframe
  resend (one solid packet each in seconds 1, 3, 5 and 7). Steady
  effects cost essentially no bandwidth.
- Caveat: `0x88` has no acknowledgement, so these numbers confirm
  the host and dongle accept writes at these rates, not that every
  packet reached the keyboard over RF or what the LEDs showed; the
  LEDs were not observable from the host side during the runs.
Defaults chosen from this table: 30 fps with a 0 ms gap (the
`aula-engine` `Config` default and the `aula play` defaults). It is
the only measured combination besides lower targets that holds its
frame rate for a full-frame effect, it sustains about 863
packets/s against a demonstrated ~1,717 packets/s with no errors —
roughly 2x headroom — and a 2 ms gap would halve a `rainbow_wave`
to about 14 fps. Raise the gap (`--gap-ms`) for a gentler stream;
the planner's 2 s keyframe bounds the visible damage from any
packet the RF link drops.

## Open questions

- The still-unnamed LED bytes the OEM builder preserves (`0x00`–`0x02`, `0x04`–`0x08`, `0x0c`–`0x0e`, `0x10`–`0x11`, `0x19`, `0x1c`–`0x1f`, `0x20`–`0x31`, `0x36`–`0x37`), what the preserved slot pairs at `0x60`+ (slots 16–19, beyond the OEM's 16 written slots) hold in firmware, and the UI label of byte `0x16` (`decompiled` for which bytes are written; meanings of the preserved bytes remain unknown).
- The RGB table trailer bytes and palettes 20–22, the palette-addressing contradiction (third-party `(s+1)*21` vs OEM entry 0 at offset 0 / 512-byte CRC frame), and the `0x05` reply's trailing payload[6..9] word (unread by the OEM; version, type marker or padding unknown).
- Status (`0x4a`) payload byte 1: unread by the OEM (it requests 1 byte); meaning unknown, and no charging flag exists in any OEM read.
- What the `0x05 <v> 01 00` event's `<v>` byte means (no consumer found in the traced OEM code; battery is `inferred` from captures only).
- Whether the device stores or ignores the OEM's extra matrix bytes 504–511 (the `00 00 5a a5` footer / entries 126–127), and what raw sleep value `1` does on the F75 firmware.
- Loop-mode text assignment for macro modes 2/4 (until released / until any key) — `inferred` from string order; confirm by capture. Also the macro read-back caller/length and clearing behaviour.
- The exact contents/sub-mode semantics of the F99 384-byte `0x02` stream (the `decompiled` F75 Gaoshou write explains its size: cmd `0x02` sub = group, 384 bytes over 378 key bytes).
- How long `0x88` direct mode survives without a resend.
- The knob: no separate knob command was found — it is matrix entry 84 with a factory value, plus a gated `WheelMode` config byte (`0x1a`) that is absent/unused on the F75 (see [oem/status-and-knob.md](oem/status-and-knob.md)). Polling rate has no F75 setting in the OEM app at all (`decompiled`, [oem/settings.md](oem/settings.md)).
- The meaning of the `0xFF04` feature report `0x06`.
- Firmware version is not in any vendor packet traced here; the OEM displays the dongle's USB `bcdDevice` word. Whether any other packet carries it is unknown.

## Sources

- OpenRGB issue #5166 (F99, with the captures) and #4232 (F75, no captures), merge requests !3026, !3027 and !3062: https://gitlab.com/CalcProgrammer1/OpenRGB
- Unofficial WebHID configurator for the F75 (protocol facts): https://github.com/TrueIG/AULA-F75-configurator
- The captures decoded for this page, with frame-level notes per file: `research/captures/openrgb-f99/README.md`. Reproduce the decoding with `tools/decode_capture.py`.
- OEM decompilation notes folded into this page: [oem/handshake.md](oem/handshake.md), [oem/keymap.md](oem/keymap.md), [oem/macros.md](oem/macros.md), [oem/settings.md](oem/settings.md), [oem/status-and-knob.md](oem/status-and-knob.md), [oem/lighting.md](oem/lighting.md), [oem/device-data.md](oem/device-data.md).
