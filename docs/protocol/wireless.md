# 2.4G dongle protocol

The F75's 2.4G dongle enumerates as USB `3554:fa09` ("Compx 2.4G Wireless Receiver").

## Interfaces

| Interface | Role | HID usage page | Reports |
|---|---|---|---|
| 0 | Boot keyboard | `0x01` / `0x07` | 8-byte boot report |
| 1 | Vendor, media, system, NKRO, mouse | `0xFF02`, `0x0C`, `0x01` | `0x13` vendor in/out (19 bytes after the ID), `0x05` consumer, `0x03` system, `0x04` NKRO bitmap, `0x07` mouse |
| 1 | Vendor feature | `0xFF04` | `0x06` feature, 7 bytes. Unused so far |

Evidence: `confirmed`, from the dongle's report descriptor.

## Packet

Every vendor message is 20 bytes on `hidraw`, report ID included.

| Byte | Meaning |
|---|---|
| 0 | Report ID `0x13` |
| 1 | Command |
| 2 | Packets in this message |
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

### `0x88` LED colors

Sub-mode `0x2` sets one color on every key. Payload `R G B`.

```
13 88 01 00 23 ff 00 00 .. be      solid red
```

Sub-mode `0x1` sets per-key colors. The payload is a stream of groups, `R G B count key*count`, cut into 14-byte packets. Key bytes are LED indexes, `0x00` to `0x70` on the F99, not HID usage IDs. In the one-key capture the only key byte ever sent is `0x2c`, and the capture is named for the letter U; merge request !3027's F99 layout puts U at index 44 and Space at index 35.

```
13 88 02 00 1e 00 1c e7 06 2b 31 26 32 27 2d 00 9f ff 01 6b
13 88 02 01 11 2c 00 .. db
```

Packet 0 holds color `001ce7` for six keys, then color `009fff` with count 1. Its key, `0x2c`, spills into packet 1.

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

## Open questions

- What the `0x07` reply byte and the `0x0a` payload fields mean.
- The layouts of the `0x04` and `0x02` streams, and whether `0x02` has a read side like `0x44`.
- Whether `0x88` colors persist across power cycles or act as a live mode, and how long direct mode survives without a resend.
- Commands for built-in effects, brightness, speed, key remapping, macros, polling rate, sleep timer, battery level, and the knob.
- The meaning of the `0xFF04` feature report `0x06`.

## Sources

- OpenRGB issue #5166 (F99, with the captures) and #4232 (F75, no
  captures), merge requests !3026, !3027 and !3062:
  https://gitlab.com/CalcProgrammer1/OpenRGB
- The captures decoded for this page, with frame-level notes per
  file: `research/captures/openrgb-f99/README.md`. Reproduce the
  decoding with `tools/decode_capture.py`.
