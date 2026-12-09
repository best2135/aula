# OpenRGB F99 dongle captures

USB captures made by rodrigost23 with USBPcap on Windows, running the
OEM software against an AULA F99 in wireless (dongle) mode only.
Attached to OpenRGB issue #5166, which also contains the author's
protocol notes. Issue #4232 (AULA F75) has no captures attached,
only screenshots. Merge requests !3026 (generic solid-color PoC)
and !3027 (F99 wireless) implement against these captures; !3062
later superseded them with a wired Sinowealth driver.

Source upload URLs (issue #5166 attachments):

- `https://gitlab.com/CalcProgrammer1/OpenRGB/-/uploads/d28bf41daeb539e9a9e8cfe490081c3e/F99-7-keys-colorful-starts-with-blue.pcapng`
- `https://gitlab.com/CalcProgrammer1/OpenRGB/-/uploads/1cd429fe0e2598ae24a118dd220d4013/F99-7-keys-red.pcapng`
- `https://gitlab.com/CalcProgrammer1/OpenRGB/-/uploads/4ed8cb8125ce16a30b4a68c0101fdfa1/F99-handshake.pcapng`
- `https://gitlab.com/CalcProgrammer1/OpenRGB/-/uploads/362029f58d4de9245fb9f311a3e18d8e/F99-red-full-keyboard-breathing.pcapng`
- `https://gitlab.com/CalcProgrammer1/OpenRGB/-/uploads/e9c446c978870625e7e065b4b310f8f2/F99-red-sound-waves.pcapng`
- `https://gitlab.com/CalcProgrammer1/OpenRGB/-/uploads/0e0b392696a266505897a671c39d965d/F99-1-key-letter-u-rainbow.pcapng`

Decode any of these with `tools/decode_capture.py`:

```
python3 tools/decode_capture.py research/captures/openrgb-f99/F99-handshake.pcapng
python3 tools/decode_capture.py --summary research/captures/openrgb-f99/F99-red-sound-waves.pcapng
```

Every capture starts with USB enumeration of the dongle (3554:fa09),
then the same opening on the vendor channel (report 0x13, host to
device as control SET_REPORT, device to host as interrupt_in on
endpoint 2):

1. `0x0a` notification, payload `02 01 00 00`, device to host,
   unsolicited. In two captures it arrives seconds after the hello
   reply (see below); in the other four it precedes the hello.
2. `0x07` hello: `13 07 01 00 00 .. 1b`, answered in about 1 ms by
   `13 07 01 00 01 <00|01> ..`. The byte is `01` in four captures
   and `00` in `F99-red-sound-waves` and `F99-7-keys-red`, the two
   where the `0x0a` above arrives after the hello.
3. `0x05` model query, once the link notification has been seen.
   The reply carries model `a4` at byte 10, and a second `0x0a`
   notification follows it about 2 ms later, payload `05 <v> 01 00`
   with `v` between `0x53` and `0x5d` depending on the capture.

No GET_REPORT transfer appears in any capture. The device never
replies to `0x88`. Between `0x88` frames the OEM software sends
nothing else on the vendor channel, apart from one extra `0x0a` in
the breathing capture. Keyboard reports on endpoint 1 continue
throughout and are not listed per capture below.

## F99-handshake.pcapng

12,488 bytes, 172 frames, 33.92 s, USBPcap1.
SHA-256 `3e68f991ad39035b5a830013c74a41f3967a2ae09d2968d375ade313180ac8a8`.

The opening above (hello reply `01` at frame 73), then at frame 81
the OEM software sends the per-key packet
`13 88 01 00 14 ff 00 00 00 .. af` (sub-mode 1, color `ff0000`,
key count 0) 16 times, about 32 ms apart. It then reads the
configuration: `0x44` query at frame 113, ten reply packets at
frames 115-133. It writes a stream back with `0x04` from frame
135: packets 0 and 1 are echoed back byte-identical within about
10-19 ms. Packet 2 gets no echo; the host resends it every
about 1.01 s (frames 143-153, six sends in all) and the echo
arrives only at frame 171, t=33.920 s, the last frame of the
capture. No `0x88` color streaming follows.

## F99-1-key-letter-u-rainbow.pcapng

65,168 bytes, 876 frames, 19.89 s, USBPcap2.
SHA-256 `67823a76d4b32bed798236244d55cfbdce6c55e21d4f0fea8af024a29187b1b4`.

Hello reply `01` (frame 41). From frame 49 (t=5.671 s) the OEM
software streams single-packet `0x88` sub-mode 1 messages, 414 in
all, median interval 31.5 ms. Every message colors exactly one
key, byte `2c`, with a cycling color; no other key byte appears.
`2c` is 44 decimal, the U position in the F99 LED layout used by
merge request !3027, matching the file name.

## F99-7-keys-colorful-starts-with-blue.pcapng

185,480 bytes, 2,504 frames, 60.52 s, USBPcap2.
SHA-256 `feaad18a3b2ca8b5b09671f04ed2e3c61fffcbdc83a09eb714446b3b6fe68205`.

Hello reply `01` (frame 41). From frame 49 (t=6.545 s) the solid
packet `13 88 01 00 23 00 00 00 .. bf` (solid black) repeats every
about 990 ms, 31 times, until t=36.071 s. Streaming starts at
frame 127 (t=37.049 s): 353 further messages, 1,189 packets,
median message interval 62.5 ms with packets of a message about
10.5 ms apart. Group key bytes cover 34 distinct LED indexes
over the segment.

## F99-7-keys-red.pcapng

435,300 bytes, 5,948 frames, 243.00 s, USBPcap2.
SHA-256 `f05a04c9a3df3d14f535d03736e1d9af987a2f90f4a61b64d00f8fc966680d77`.

Hello reply `00` (frame 39); the `0x0a` link notification follows
at frame 41 (t=5.841 s) and the model query only after it, at
frame 59. From frame 65 (t=10.641 s) the count-0 red packet of
the handshake capture repeats every about 990 ms. Two
configuration rounds follow, at t=45 s and t=111 s: `0x44` query,
128-byte reply stream, `0x04` write of a 128-byte stream with
each packet echoed back (median echo delay 9 ms; packet 2 of
each round takes 192 ms and 991 ms), then a 384-byte `0x02`
write, 28 packets, each echoed back (median 9 ms). The first
`0x04` stream differs from the reply it follows at stream
offset 10 (`12` read, `15` written); the second round reads
`15` and writes it back unchanged. A `0x0a` packet with payload
`07 00 00 00` follows the first `0x02` write and repeats after
the second. Streaming segments run at t=163.6-173.4 s (206
messages, median interval 45.9 ms) and t=181.2-243.0 s (1,205
messages, median interval 41.4 ms), with the same ~990 ms
repeats between them.

## F99-red-full-keyboard-breathing.pcapng

51,396 bytes, 690 frames, 16.43 s, USBPcap1.
SHA-256 `cad5110e0de3516096649f28ff9100e1c7cbc72d06d4fb863b39d8e5ab396603`.

Hello reply `01` (frame 41). From frame 49 (t=5.694 s) the OEM
software sends 320 solid `0x88` sub-mode 2 packets, median
interval 33.4 ms, the red byte rising and falling (breathing).
Mid-stream, at frame 189 (t=8.064 s), a further `0x0a`
notification arrives with payload `05 5c 01 00`; the one after
the model reply at frame 47 carried `5d`.

## F99-red-sound-waves.pcapng

60,864 bytes, 820 frames, 20.48 s, USBPcap1.
SHA-256 `8b86f19211f0a36793facb224efd9320ae41932474e93afa714485938fccd5c3`.

Hello reply `00` (frame 39), link notification at frame 41
(t=6.063 s), model query at frame 59. The first `0x88` packet
(frame 65, t=10.367 s) is the count-0 red packet. Streaming
follows immediately: 230 messages, 378 packets (1-2 packets per
message), median message interval 47.4 ms, packets of a message
about 10.5 ms apart, about 37 packets per second. Key bytes
cover 99 distinct LED indexes. The device sends nothing back
during the stream.
