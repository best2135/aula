# 2.4G dongle protocol

The F75's 2.4G dongle enumerates as USB `3554:fa09` ("Compx 2.4G Wireless Receiver").

Evidence labels in this file: `confirmed` (seen on a real F75), `capture` (seen in a USB capture of the OEM software), `third-party` (read from the public WebHID configurator at https://github.com/TrueIG/AULA-F75-configurator; protocol facts only — that project carries no license file, so none of its code or text is reproduced here), or `inferred`.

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

Byte 4 reads the same way for every command seen: the low nibble is the
number of meaningful payload bytes in this packet, and the high nibble
is zero except for `0x88`, where it is the sub-mode. Host-to-keyboard
packets go as control transfers (SET_REPORT, output report `0x13`,
interface 1). Keyboard-to-host packets arrive as interrupt transfers
on endpoint 2. No GET_REPORT transfer appears in any capture, and
no interrupt output transfer appears either.

Evidence: `capture`, all six captures in `research/captures/openrgb-f99/`.

## Commands

| Byte | Name | Direction | Evidence |
|---|---|---|---|
| `0x01` | Set keymap matrix | host to keyboard | `third-party` |
| `0x02` | Set per-key colors | host to keyboard | `third-party` |
| `0x04` | Set LED settings | host to keyboard | `third-party` |
| `0x05` | Model ID | host to keyboard, reply | `confirmed` |
| `0x07` | Online (awake?) query | host to keyboard, reply | `third-party`, reply `confirmed` |
| `0x09` | Set RGB palette table | host to keyboard | `third-party` |
| `0x0a` | Event | keyboard to host | `third-party` |
| `0x41` | Get keymap matrix | host to keyboard, reply | `third-party`, framing `confirmed` |
| `0x42` | Get per-key colors | host to keyboard, reply | `third-party`, framing `confirmed` |
| `0x44` | Get LED settings | host to keyboard, reply | `third-party`, layout `confirmed` |
| `0x49` | Get RGB palette table | host to keyboard, reply | `third-party`, framing `confirmed` |
| `0x4a` | Get status (battery) | host to keyboard, reply | `third-party`, reply `confirmed` |
| `0x88` | Realtime LED colors | host to keyboard | `third-party`; earlier F99 form `capture` |

A get command is its set command with bit 6 set: `0x01|0x40 = 0x41`, `0x02|0x40 = 0x42`, `0x04|0x40 = 0x44`, `0x09|0x40 = 0x49`. Evidence: `third-party`, and the pairing of replies below is `confirmed`. `0x07` and `0x4a` have no set partner in the source. `0x05` is the older model query.

Sub-mode (byte 4 high nibble) selects the block for the matrix commands: `0` is the normal layer, `1` is the Fn layer. All other blocks use sub-mode `0`. Evidence: `third-party`; the matrix-get reply echoes sub-mode `1` in byte 4's high nibble for the Fn layer, `confirmed`.

<!-- merge: F99 capture facts below, to consolidate -->
| `0x02` | 384-byte stream write, echoed per packet | host to keyboard, echo | `capture` (F99) |
| `0x04` | Configuration write, echoed per packet | host to keyboard, echo | `capture` (F99) |
| `0x05` | Model ID | host to keyboard, reply | `confirmed` |
| `0x07` | Hello, first command the OEM software sends | host to keyboard, reply | `capture` (F99) |
| `0x0a` | Notification | keyboard to host only | `capture` (F99) |
| `0x44` | Configuration read | host to keyboard, multi-packet reply | `capture` (F99) |
| `0x88` | LED colors | host to keyboard | `capture` (F99) |

### `0x05` model ID

Request: `13 05 01 00 00 ..00 19`.

Reply from a real F75: `13 05 01 00 0a 03 00 00 00 00 cd 01 00 .. 00 f4`. Byte 10 is the model ID. `0xCD` is the F75 and `0xA4` is the F99. Bytes 4, 5 and 11 (`0a`, `03`, `01`) are unexplained. Byte 4 is a payload length of 10.

### `0x07` hello

Request: `13 07 01 00 00 ..00 1b`. The reply comes about 1 ms later:
`13 07 01 00 01 <v> ..`, one payload byte. `v` is `01` in four
captures and `00` in two. In the two `00` captures the `0x0a`
notification below had not yet arrived when the hello was answered,
it arrives seconds later, and the OEM software sends the model query
only after it. In the four `01` captures the notification had
already arrived and the model query follows about 30 ms after the
hello reply. What the byte means beyond that correlation is unknown.

Evidence: `capture`. `F99-handshake.pcapng` frames 71 and 73 (reply
`01`); `F99-red-sound-waves.pcapng` frames 37 and 39 (reply `00`),
notification at frame 41, model query at frame 59.

### `0x0a` notifications

The keyboard only ever sends this command. It is a single packet
with a 4-byte payload. Three payloads appear:

| Payload | When |
|---|---|
| `02 01 00 00` | Unsolicited, once per capture, before or after the hello |
| `05 <v> 01 00` | About 2 ms after each model ID reply; `<v>` is `53` to `5d` across captures |
| `07 00 00 00` | After each `0x02` write, sometimes repeated seconds later |

In the breathing capture a second `05` notification arrives
mid-stream with `<v>` one less than the first (`5d` to `5c`). The
fields are unexplained.

Evidence: `capture`. `F99-handshake.pcapng` frames 37 and 79;
`F99-red-full-keyboard-breathing.pcapng` frames 47 and 189;
`F99-7-keys-red.pcapng` frame 309 and following.

### `0x07` online

Request: one packet, byte 4 = `0x00`. Reply payload is one byte: `01` means the keyboard is awake. Anything else (or no reply) is treated as asleep by the source. `confirmed`: a real F75 replied `13 07 01 00 01 01 00 .. 1d`, payload `01`.

### `0x4a` status

Request as for `0x07`. Reply payload byte 0 is the battery percentage, taken as valid when at most 100. Evidence: `third-party`. `confirmed`: a real F75 replied `13 4a 01 00 02 55 01 00 .. b6`, payload `55 01` — battery 85%, second byte `01` unexplained.

### `0x0a` event

Keyboard to host, unsolicited. In the source's input handler, byte 5 equal to `2` is an online-change event and byte 6 is the new online flag (`1` awake). Other byte-5 values are ignored by the source. Evidence: `third-party`. Not observed in our readback session.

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

`third-party`. The data is cut into 14-byte packets. For each packet the host sends `total`, `index`, and byte 4 = `sub << 4 | chunk length`, then waits for an acknowledgement packet with the same command (matched on the low 7 bits). The current packet is accepted when the ack's `total` byte has bit 7 clear and its `index` byte equals the packet's index. Up to 5 tries per packet, 100 ms between tries. After a whole block is written, the source waits 60 ms and reads the block back to verify it. No write was sent while working on this document.

### Realtime (`0x88`)

`third-party`. Fire-and-forget: no acknowledgement is awaited, and the host waits 10 ms before each packet. Two sub-modes:

| Sub | Payload | Meaning |
|---|---|---|
| `0x1` | Color groups: `R G B count led*count`, repeated | Per-LED colors, by LED index (see keymap) |
| `0x2` | `R G B` | One color on every key |

A realtime frame's encoded groups must not exceed 200 bytes (`RT_MAX` in the source). Black keys may be omitted from the groups.

The older F99 capture form of `0x88` remains valid as far as we know, but it is a different stream: sub-mode `0x2` sets one color on every key, sub-mode `0x1` carries groups whose keys are USB HID usage IDs (`0x2C` is Space).

```
13 88 01 00 23 ff 00 00 .. be      solid red
```


<!-- merge: F99 capture facts below, to consolidate -->
Sub-mode `0x1` sets per-key colors. The payload is a stream of groups, `R G B count key*count`, cut into 14-byte packets. Key bytes are LED indexes, `0x00` to `0x70` on the F99, not HID usage IDs. In the one-key capture the only key byte ever sent is `0x2c`, and the capture is named for the letter U; merge request !3027's F99 layout puts U at index 44 and Space at index 35.

```
13 88 02 00 1e 00 1c e7 06 2b 31 26 32 27 2d 00 9f ff 01 6b
13 88 02 01 11 2c 00 .. db
```

Evidence: `capture` from F99 USB captures in OpenRGB issue #5166. `aula-proto` rebuilds these bytes exactly. Not yet sent to an F75. Note the F75 source addresses realtime groups by LED index, not by HID usage.

Realtime frames are live only. The source restores the firmware effect afterwards by writing the LED settings block back. Evidence: `third-party`.

## LED settings block (`0x44` get / `0x04` set)

128 bytes. Layout `confirmed` on a real F75 for the named fields; the source reads and writes the whole block, preserving bytes it does not name.

| Offset | Size | Meaning |
|---|---|---|
| `0x00` | 9 | Unknown header bytes. Preserved verbatim |
| `0x09` | 1 | Custom flag: `1` when the mode is Custom (`21`), else `0` |
| `0x0a` | 1 | Lighting mode (effect ID table below) |
| `0x0b` | 13 | Unknown. Preserved verbatim |
| `0x18` | 1 | Sleep timer, raw value (seconds / 30; table below) |
| `0x19` | 33 | Unknown. Preserved verbatim |
| `0x3a` | 38 | Effect slots, 19 × 2 bytes (below) |
| `0x60` | 30 | Unknown tail. Preserved verbatim |
| `0x7e` | 2 | Footer magic: `5a a5` |

The source refuses a block whose footer is not `5a a5`. Setting the mode also sets the custom flag: `1` for mode `21`, `0` otherwise. No direction field exists in the source's block; brightness and speed live only in the slots.

### Effect slots

At `0x3a`, two bytes per slot, in source effect order (slot table below):

| Byte | Meaning |
|---|---|
| 0 | Brightness (the source's slider runs 0–9) |
| 1 | High nibble: speed (the source's slider runs 0–4). Low nibble: color index, 0–6 for a palette color, 7 for multicolor |

Color index `7` means multicolor and has no palette entry of its own.

### Effects

| Mode | Slot | Name | Speed | Color | Multi | Notes |
|---|---|---|---|---|---|---|
| 0 | – | Off | – | – | – | No slot |
| 1 | 0 | Static | no | yes | yes | Fixed color |
| 2 | 1 | Breathing | yes | yes | yes | |
| 3 | 2 | Rainbow | yes | no | no | |
| 4 | 3 | Flash away | yes | yes | yes | |
| 5 | 4 | Raindrops | yes | yes | yes | |
| 6 | 5 | Rainbow wheel | yes | yes | yes | |
| 7 | 6 | Ripples | yes | yes | yes | |
| 8 | 7 | Twinkling stars | yes | yes | yes | |
| 9 | 8 | Shadow | unknown | unknown | unknown | Source marks it missing; it does not offer it |
| 10 | 9 | Snake | yes | yes | yes | |
| 11 | 10 | Neon stream | yes | yes | yes | |
| 12 | 11 | Reactive | yes | yes | yes | |
| 13 | 12 | Sine wave | yes | yes | yes | |
| 14 | 13 | Scanning | unknown | unknown | unknown | Source marks it missing; it does not offer it |
| 15 | 14 | Windmill | yes | no | no | Mode read back from a real F75 |
| 16 | 15 | Color waterfall | yes | no | no | |
| 17 | 16 | Blossom | yes | no | no | |
| 18 | 17 | Storm | unknown | unknown | unknown | Firmware-only in the source; it does not offer it |
| 21 | 18 | Custom | no | no | no | Uses the per-key colors block; sets the custom flag |

Evidence: `third-party` for the table. Modes 19, 20 and 22+ are not named by the source; the unknown tail bytes at `0x60` look like further slot pairs, and the RGB table holds more palettes than the source addresses. Both are preserved verbatim here.

### Sleep timer

Raw value at `0x18`. The source offers these values; for each, raw = seconds / 30:

| Seconds | 60 | 90 | 120 | 180 | 240 | 300 | 600 | 900 | 1200 |
|---|---|---|---|---|---|---|---|---|---|
| Raw | 2 | 3 | 4 | 6 | 8 | 10 | 20 | 30 | 40 |

A real F75 read back raw `2` (60 s). Whether raw `0` or `1` means off or a shorter time is not established. The timer applies to wireless mode. Evidence: `third-party`, value `2` `confirmed`.

## RGB palette table (`0x49` get / `0x09` set)

490 bytes: 23 palettes of 7 colors (21 bytes each = 483 bytes), then a 7-byte trailer. Each color is `R G B`.

The palette for effect slot `s` sits at offset `(s + 1) * 21`. So palette 0 (offset 0) is not addressed by the source's effects, and slots 19–22 (offsets 420+) exist in the block but belong to no effect the source offers. The 7 trailer bytes are preserved verbatim; a real F75 read back `03 00 00 00 00 cd 01` there.

Evidence: `third-party` for addressing; size, count and trailer `confirmed`.

## Keymap matrix (`0x41` get / `0x01` set)

504 bytes per layer: 126 entries of 4 bytes. Entry `i` is the action for LED index `i`. Sub-mode 0 is the normal layer, sub-mode 1 is the Fn layer. LED indices, entry encoding and the keycode tables are in [keycodes.md](keycodes.md).

Entry layout:

| Byte | Meaning |
|---|---|
| 0 | Type: `0x00` keyboard, `0x01` mouse, `0x02` media, `0x03` macro, `0x07`/`0x08` special function, `0x0d` Fn |
| 1 | Modifiers (type `0x00`), or function-specific |
| 2 | First HID usage (type `0x00`), or media usage high byte |
| 3 | Second HID usage (type `0x00`), or media usage low byte |

Evidence: `third-party`, and the factory normal layer read back from a real F75 matches it entry for entry (see the readback in `research/f75-readback.md`). The Fn entry itself reads `0d 00 00 00` at LED index 53 in both layers; the source refuses to edit an entry of type `0x0d`. Writing the matrix is presumed persistent: the source writes it, waits, and verifies by reading it back. Evidence for persistence: `inferred` from that write-then-verify flow.

## Per-key colors (`0x42` get / `0x02` set)

378 bytes: 126 entries, stored planar — all red bytes first, then all green, then all blue. Entry `i` is the color of LED index `i`. Size and planarity `confirmed` on a real F75; the source derives the count as `length / 3` and reads `color[i] = (bytes[i], bytes[N+i], bytes[2N+i])`. Writing per-key colors while a firmware effect other than Custom is selected makes the source switch the mode to Custom (`21`) first. Writing is presumed persistent (write-then-verify), `inferred`.

## Persistence

Evidence: `third-party`, from the source's save flow (write each dirty block, then read it back and compare):

| Command | Persists |
|---|---|
| `0x01` matrix, `0x02` colors, `0x04` LED settings, `0x09` RGB table | Yes (flash), verified by readback in the source |
| `0x88` realtime | No, live only |

## Confirmed readback

Read-only, from a real F75 over the dongle (full hex in `research/f75-readback.md`):

- `0x07` online reply payload `01`; `0x4a` status payload `55 01` (battery 85%).
- LED block: 128 bytes, footer `5a a5`, mode `15` (Windmill, slot 14: brightness 2, speed 3, color index 7), sleep raw `2`, custom flag `0`.
- Matrix blocks: 504 bytes each. Normal layer entries match the factory layout in [keycodes.md](keycodes.md) at every physical LED index.
- Colors: 378 bytes, 126 entries; nine entries are pure blue, the rest black.
- RGB table: 490 bytes; every palette read back identical (`ff0000 00ff00 0000ff ffff00 ff00ff 00ffff ffffff`), trailer `03 00 00 00 00 cd 01`.

## Open questions

- The unnamed LED header (`0x00`–`0x08`), middle (`0x0b`–`0x17`, `0x19`–`0x39`) and tail (`0x60`–`0x7d`) bytes, and whether the tail holds slots for modes 19, 20, 22+.
- The RGB table trailer bytes and palettes 20–22.
- Status payload byte 1, and event (`0x0a`) byte-5 values other than `2`.
- The macro entry format (type `0x03`); the source displays it but cannot edit it.
- Whether raw sleep values 0 and 1 are meaningful.

<!-- merge: F99 capture facts below, to consolidate -->
Evidence: `capture` from F99 USB captures in OpenRGB issue #5166. `aula-proto` rebuilds these bytes exactly. Sent to a real F75; see Replies below.

## Replies

Evidence: `confirmed` on a real F75 over the 2.4G dongle, using the
vendor hidraw node found through sysfs (`aula-hid` discovery and the
`aula` CLI).

- `0x05` model ID: the reply to `model_query()` is
  `13 05 01 00 0a 03 00 00 00 00 cd 01 00 00 00 00 00 00 00 f4` (byte 10
  `0xcd`, F75). Also seen as the reply to the same packet sent with
  `aula raw`.
- `0x88` solid color: `aula color ff0000` sent
  `13 88 01 00 23 ff 00 00 00 00 00 00 00 00 00 00 00 00 00 be` and
  exited 0. No reply packet arrived within 500 ms, and none within 3 s
  when the same packet shape was sent for white
  (`13 88 01 00 23 ff ff ff 00 ... 00 bc`).
- `0x88` per-key: `aula keys 00ff00 2c` sent
  `13 88 01 00 15 00 ff 00 01 2c 00 00 00 00 00 00 00 00 00 dd`, exited
  0, and no reply arrived within 500 ms.
- No error or acknowledgement packet was observed for `0x88`; the
  dongle accepted every write. Whether the LEDs visibly changed could
  not be observed from the host side.
- `0x07` was not sent: this file documents the command byte but no
  exact packet bytes for it, so there was nothing verified to send.
  A final `aula color ffffff` left the board commanded to white.

The keyboard never replies to `0x88`. A group with count 0 also
appears, as one `ff0000` group with no keys: the handshake capture
sends it 16 times in a row, and the sound-wave capture sends it
once just before its first real frame.

While an effect runs, the OEM software streams `0x88` messages
back to back and sends nothing else on the vendor channel between
them. Rates seen, median time between message starts:
| Capture | Mode | Interval | Packets in a message |
|---|---|---|---|
| `F99-1-key-letter-u-rainbow` | per-key, 1 key | 31.5 ms | 1 |
| `F99-red-full-keyboard-breathing` | solid | 33.4 ms | 1 |
| `F99-red-sound-waves` | per-key | 47.4 ms | 1-2 |
| `F99-7-keys-colorful-starts-with-blue` | per-key | 62.5 ms | mostly 3 |
Packets inside one message go out about 10.5 ms apart. The
sound-wave stream is about 21 messages, or 37 packets, per second.
When no effect is running but a frame has been sent, the OEM
software resends that same frame about every 990 ms: solid black
31 times in the colorful capture, the count-0 red packet 49 times
in the seven-keys-red capture. Merge requests !3026 and !3027 say
direct mode needs this steady stream or the keyboard reverts to
its built-in lighting; the captures show the resend pattern but
not the timeout.
Evidence: `capture`. Rates and repeats per capture are in
`research/captures/openrgb-f99/README.md`.
### `0x44` configuration read and `0x04` write
The read is one empty packet, `13 44 01 00 00 ..00 58`. The reply
is a stream under the same command: 10 packets, 128 payload
bytes, the last packet carrying 2 bytes, `5a a5`. The OEM
software then writes a 128-byte stream back under `0x04`, cut
into packets the same way. The keyboard echoes each written
packet back byte-identical, usually within 9 ms. Packet 2 is
slow: its echo takes 192 ms in one capture and 991 ms in
another, and in the handshake capture the host resends
packet 2 every about 1.01 s (six sends) and the echo arrives
only at the last frame of the capture. The first write changes
stream byte 10 from `12` (as read) to `15`; the next read
returns `15`, and the second write sends it back unchanged.
The rest of the stream layout is unexplained.
Evidence: `capture`. `F99-handshake.pcapng` frames 113-171;
`F99-7-keys-red.pcapng` frames 135-195 and 311-371.
### `0x02` stream write
After each `0x04` write in the seven-keys-red capture, the OEM
software writes a 384-byte stream under `0x02`: 28 packets, the
last carrying 6 bytes. Each packet is echoed back byte-identical
(median 9 ms; packet 17 took 81 ms and 106 ms in the two rounds).
The first round's bytes are `00` and `ff` only, the second adds
`be`. A `0x0a` notification with payload `07 00 00 00` follows.
What the stream holds is unknown.
Evidence: `capture`. `F99-7-keys-red.pcapng` frames 197-309 and
373-489.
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

- What the `0x07` reply byte and the `0x0a` payload fields mean.
- The layouts of the `0x04` and `0x02` streams, and whether `0x02` has a read side like `0x44`.
- Whether `0x88` colors persist across power cycles or act as a live mode, and how long direct mode survives without a resend.
- Commands for built-in effects, brightness, speed, key remapping, macros, polling rate, sleep timer, battery level, and the knob.
- The meaning of the `0xFF04` feature report `0x06`.

## Sources

- OpenRGB issue #5166 (F99) and #4232 (F75), and merge request !3062: https://gitlab.com/CalcProgrammer1/OpenRGB
- Unofficial WebHID configurator for the F75 (protocol facts): https://github.com/TrueIG/AULA-F75-configurator

<!-- merge: F99 capture facts below, to consolidate -->
- OpenRGB issue #5166 (F99, with the captures) and #4232 (F75, no
  captures), merge requests !3026, !3027 and !3062:
  https://gitlab.com/CalcProgrammer1/OpenRGB
- The captures decoded for this page, with frame-level notes per
  file: `research/captures/openrgb-f99/README.md`. Reproduce the
  decoding with `tools/decode_capture.py`.
