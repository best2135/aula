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

## Commands

| Byte | Name | Direction | Evidence |
|---|---|---|---|
| `0x05` | Model ID | host to keyboard, reply | `confirmed` |
| `0x07` | First command the OEM software sends | host to keyboard | `capture` (F99), meaning unknown |
| `0x88` | LED colors | host to keyboard | `capture` (F99) |

### `0x05` model ID

Request: `13 05 01 00 00 ..00 19`.

Reply from a real F75: `13 05 01 00 0a 03 00 00 00 00 cd 01 00 .. 00 f4`. Byte 10 is the model ID. `0xCD` is the F75 and `0xA4` is the F99. Bytes 4, 5 and 11 (`0a`, `03`, `01`) are unexplained.

### `0x88` LED colors

Sub-mode `0x2` sets one color on every key. Payload `R G B`.

```
13 88 01 00 23 ff 00 00 .. be      solid red
```

Sub-mode `0x1` sets per-key colors. The payload is a stream of groups, `R G B count key*count`, cut into 14-byte packets. Keys are USB HID usage IDs (`0x2C` is Space).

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

- What `0x07` does, and whether the OEM software needs it before `0x88`.
- Whether `0x88` colors persist across power cycles or act as a live mode.
- Commands for built-in effects, brightness, speed, key remapping, macros, polling rate, sleep timer, battery level, and the knob.
- The meaning of the `0xFF04` feature report `0x06`.

## Sources

- OpenRGB issue #5166 (F99) and #4232 (F75), and merge request !3062: https://gitlab.com/CalcProgrammer1/OpenRGB
