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

## Open questions

- What `0x07` does, and whether the OEM software needs it before `0x88`.
- Whether `0x88` colors persist across power cycles or act as a live mode.
- Commands for built-in effects, brightness, speed, key remapping, macros, polling rate, sleep timer, battery level, and the knob.
- The meaning of the `0xFF04` feature report `0x06`.

## Sources

- OpenRGB issue #5166 (F99) and #4232 (F75), and merge request !3062: https://gitlab.com/CalcProgrammer1/OpenRGB
