# Macros (OEM decompiled)

How the OEM configurator (`OemDrv.exe`, tri-mode F75 build) stores macros
on the keyboard: the in-app structs, the hardware buffer, the loop modes,
the write/read sequences on both transports, and the matrix binding.

Evidence labels: `decompiled` (read from `OemDrv.exe`, function address
cited), `data` (read from `KB.ini` / `text.xml`), `related` (public
sibling source, see `research/related-protocols.md`). Nothing here was
sent to a keyboard. No macro bytes from a real F75 exist in this repo:
the factory readback in `research/f75-readback.md` has no type-`0x03`
matrix entries, so every byte below is `decompiled` or `inferred`.

## 1. In-app structures

### 1.1 Macro object

Macros live in a tree (folders and macros share the node type;
`tc_macro_msg1` "New folder" — `data`). The macro object fields the
protocol code uses:

| Offset | Size | Meaning | Evidence |
|---|---|---|---|
| `+0x04` | u32 | Macro ID (`dwMacroID`), unique per macro | `decompiled` FUN_0046d0a0 (find by ID), FUN_0048d2d0 log |
| `+0x0e`/`+0x0f` | u8 each | Not the loop settings — see §1.3. The loop count/type live in the key entry, not here | `decompiled` assembly at 0x48ca5c |
| `+0x14` | wchar[30] | Name, inline UTF-16LE, max 30 chars | `decompiled` FUN_0048cf00 (`lea 0x14(%edi)` at 0x48cf5c, `_wcsnlen(src,0x1e)`) |
| `+0x50` | i32 | Hardware buffer ID scratch: 0 = unassigned, else 1-based index assigned during the save build | `decompiled` FUN_0048d2d0 |
| `+0x58` | i32 | Item count (`nItemNum`) | `decompiled` FUN_0048cf00, FUN_004028a0 |
| `+0x5c` | item[] | Items, stride 12 bytes (§1.2) | `decompiled` FUN_0048cf00 |

The special ID `0xffff0100` means the root/folder node
(FUN_0046d350, FUN_0048d2d0). A key entry pointing at a missing macro
does not stop the build: the entry still converts, and the buffer
skips that macro (`Key[%d][%d] Set To Macro NULL`, FUN_0048d2d0).

### 1.2 Macro item (12 bytes, in memory)

| Offset | Size | Meaning | Evidence |
|---|---|---|---|
| `+0` | u16 | Action code: Windows VK for keys, or `0xf0`–`0xf9` specials (§2.4) | `decompiled` FUN_0048cf00 switch |
| `+2` | u16 | Down/up: nonzero = press, 0 = release. The recorder and validator test bit 0 | `decompiled` FUN_0048cf00 (`puVar7[1]==0` → release), FUN_004028a0 (`(item[1]&1)==0` → release) |
| `+4` | i32 | Delay before this item, clamped to `0xFFFFF` at build | `decompiled` FUN_0048cf00 |
| `+8` | u16 | Parameter: signed byte used by mouse-move/wheel items (low byte) | `decompiled` FUN_0048cf00 cases `0xf5`/`0xf6`/`0xf8`/`0xf9` |
| `+10` | u16 | Unused by the builder | `decompiled` FUN_0048cf00 (never read) |

A code of 0 terminates the item list early (the builder breaks).
Every press of a key/mouse-button item needs a matching release item
or `InitByMacro` rejects the macro (`key(vk=0x%x) has no release
action`, FUN_004028a0). Delay units are milliseconds (`inferred`):
the field is copied to the wire unscaled, the recorder is
`GetTickCount`-based (FUN_0043c150), and the UI field is "Delay"
(`tc_macro_msg22` — `data`). The 20-bit clamp caps one delay at
1,048,575 (`decompiled`, FUN_0048cf00).

### 1.3 Key entry (KeyInfo, 16 bytes per key, per layer)

The app-side matrix entry. Macro binding uses three fields:

| Offset | Size | Meaning |
|---|---|---|
| `+0` | u32 | `dwFunID`: byte 3 (`+3`) is the major type; `0x05` = macro |
| `+4` | u32 | `dwMacroID` when major is 5 |
| `+0xe` | u8 | Loop count (only read when loop type is 0) |
| `+0xf` | u8 | Loop type: 0 = cycle N times, 1 = until released, 2 = until any key pressed (`inferred` text mapping, §3) |

Evidence: `decompiled` FUN_0048c820 macro branch (assembly at
0x48ca5c–0x48ca7a reads bytes `+0xe`/`+0xf` from the entry pointer in
EDX, not from the macro object), FUN_0048d2d0.
`CKeyDlg::OnButtonSet` copies a whole 16-byte entry (FUN_00425d40).

## 2. Hardware macro buffer

One flat buffer, sent whole. Layout (`decompiled` FUN_0048d2d0 build,
FUN_0048dbc0 log dump):

```
+0x00  directory: N entries × [addr u16 LE, size u16 LE]
+N*4   record 0
       record 1
       ...
```

| Part | Layout |
|---|---|
| Directory entry i | `addr` = offset of record i from buffer start (includes the directory itself: first record is at `N*4`), `size` = record size in bytes including the name |
| Record | `[name_len u8][name][event × M]` where `name_len` is the name length in **bytes** (UTF-16LE, no terminator), max 60 |
| Event | 4 bytes (§2.2) |

The log line in FUN_0048dbc0 reads exactly this: `Macro[%d]: addr=…,
size=…(%d include name size)`, then `name_len` at `addr`, name, then
`size-name_len-1` bytes of events. The buffer is zero-filled past the
used length in the app's stack copy, but only the used length is sent
(§5). No footer magic is written by the builder (`decompiled`
FUN_0048d2d0) — unlike the LED block's `5a a5`.

Counts: the builder's directory array holds 200 u16 = 100 macros
(`decompiled` FUN_0048d2d0), and its data area holds the records.
Assignment order is layer 0→3, then key order; a macro gets its
1-based buffer ID (`+0x50`) at first encounter, and later keys bound
to the same macro reuse it. The matrix index written is ID−1
(`decompiled` FUN_0048d2d0: byte 3 = `buffer_id*0x1000000-0x1000000`).

### 2.1 Limits and defaults

| Key (`[OPT]` in `KB.ini`) | Default when absent | F75 rows |
|---|---|---|
| `MacroBufferSize` | `0x1000` (4096) | not set in any F75 row — `data` |
| `MaxLoopCnt` | 0 | not set — `data` |
| `MaxDelay` | 0 | not set — `data` |
| `MaxAction` | 0 | not set — `data` |

Evidence: `decompiled` FUN_00410a70 (defaults), `data` (all three
F75 `KB.ini` files lack every key). So the F75 buffer budget is
4096 bytes. The builder refuses a macro when the running record
data already reaches the budget (`!!!!Macro buffer too small`,
FUN_0048d2d0); the check happens before each macro is appended, and
the directory bytes are added afterwards. `ApplySetting` also warns
when the configured size exceeds its 0x2800-byte stack buffer
(FUN_0048dbc0). What `MaxLoopCnt`/`MaxDelay`/`MaxAction` = 0 mean in
the UI (unlimited vs. defaulted) was not traced in this pass.

### 2.2 Event encoding (4 bytes)

`decompiled` FUN_0048cf00 (and its duplicate FUN_0048cf48):

| Byte | Bits | Meaning |
|---|---|---|
| 0 | 7 | Release flag: 1 = key/button up. Set only for kinds 0, 1, 2 when the item is a release; never set for kinds 3, 4, 5 |
| 0 | 6–4 | Kind (§2.3) |
| 0 | 3–0 | Delay bits 19–16 |
| 1 | | Delay bits 15–8 |
| 2 | | Delay bits 7–0 |
| 3 | | Code (§2.4) |

So byte 0 = `(kind<<4) | (release<<7) | ((delay>>16)&0xf)`, bytes
1–2 are the delay big-endian, byte 3 is the code. Delay is clamped
to `0xfffff` before packing; negative delays are not sanitized
(`decompiled`). This confirms the `related` format in
`research/related-protocols.md` §1–2 byte for byte (§9).

### 2.3 Kinds

| Kind | Meaning | App codes |
|---|---|---|
| 0 | Key press/release (HID keyboard usage) | VK via table (§2.4) |
| 1 | Modifier press/release (HID keyboard usage `0xe0`–`0xe7`) | VK `0x10`/`0xa0`–`0xa5`, `0x5b`, `0x5c` via switch |
| 2 | Mouse button | `0xf0`–`0xf4` |
| 3 | Mouse move X | `0xf8`, code = signed param byte |
| 4 | Mouse move Y | `0xf9`, code = signed param byte |
| 5 | Mouse wheel | `0xf5` (up, positive param) / `0xf6` (down, negated param) |

Evidence: `decompiled` FUN_0048cf00; X/Y assignment from the string
keys `tc_macro_msg20`/`tc_macro_msg21` loaded for codes `0xf8`/`0xf9`
(`data`, `decompiled` FUN_00450730 loader + FUN_004392a0 name table);
mouse names `tc_click`/`tc_menu`/`tc_middle`/`tc_forward`/`tc_back`
for `0xf0`–`0xf4`, `tc_scrollup`/`tc_scrolldown` for `0xf5`/`0xf6`
(`data`).

### 2.4 Codes

**Keys (kind 0).** VK → HID usage through a 115-entry `[HID, VK]`
byte table at `0x607290` (`decompiled` FUN_00475330 lookup,
FUN_0048cf00 fallback). Examples: VK `0x41`→`0x04` (A), `0x42`→`0x05`
(B), `0x43`→`0x06` (C), `0x70`→`0x3a` (F1) — the same usages as
`docs/protocol/keycodes.md`. A code with no table entry logs
`StMacro_To_HdMacro: get wrong hid` and the event is skipped
(`decompiled` FUN_0048cf00).

**Modifiers (kind 1)** bypass the table (`decompiled` FUN_0048cf00):

| App VK | HID code | Key |
|---|---|---|
| `0x10`, `0xa0` | `0xe1` | Shift / Left Shift |
| `0x11`, `0xa2` | `0xe0` | Control / Left Control |
| `0x12`, `0xa4` | `0xe2` | Menu (Alt) / Left Alt |
| `0x5b` | `0xe3` | Left Win |
| `0x5c` | `0xe7` | Right Win |
| `0xa1` | `0xe5` | Right Shift |
| `0xa3` | `0xe4` | Right Control |
| `0xa5` | `0xe6` | Right Alt |

**Mouse buttons (kind 2)** (`decompiled` FUN_0048cf00): `0xf0`→1
(left), `0xf1`→2 (right), `0xf2`→4 (middle), `0xf3`→8 (forward),
`0xf4`→16 (back). One conditional swap exists: when the device-info
type word at `device+0x10` equals 1, `0xf3`/`0xf4` exchange codes
8↔16. That word is a construction-time device enum, not a `KB.ini`
key (`decompiled` FUN_004107b0); the F75 keyboard rows use the
unswapped mapping (`inferred` — the enum value for the F75 rows was
not read in this pass).

**Wheel (kind 5).** `0xf5` (scroll up) writes the parameter byte
as-is; `0xf6` (scroll down) writes its negation. A zero parameter
falls through to the VK table, misses, and the event is skipped
(`decompiled`). **Move (kinds 3/4).** Code is the parameter byte
(signed).

## 3. Loop modes

Loop settings are per key binding (§1.3), converted by
`keyinfo_to_hardware_code` (FUN_0048c820, assembly-verified):

| KeyInfo `+0xf` | KeyInfo `+0xe` | Hardware mode byte | Hardware count byte | Meaning |
|---|---|---|---|---|
| 0 | count | 1 | count | Cycle N times (`tc_macro_msg17`) |
| 1 | ignored (written 1) | 2 | 1 | Cycle until the key is released (`tc_macro_msg18`) |
| 2 | ignored (written 1) | 4 | 1 | Cycle until any key is pressed (`tc_macro_msg19`) |
| other | ignored | 0 | 1 | Unset/invalid (`decompiled` fallthrough) |

Encoding: `decompiled`. Text names: `inferred` — the three
`tc_macro_msg17/18/19` strings (`data`) appear in dialog order, and
only type 0 consumes a count, which pins "cycle times"; modes 2/4
as release/any-key follows the app enum order matching the texts.
No `related` source states these meanings; treat the 1↔released /
4↔any-key assignment as the open point to confirm by capture.

## 4. Matrix binding

A key bound to a macro is a type-`0x03` matrix entry
(`decompiled` FUN_0048c820 return `(count<<16)|(mode<<8)|3`, then
FUN_0048d2d0 patches byte 3):

| Byte | Meaning |
|---|---|
| 0 | `0x03` |
| 1 | Loop mode (§3) |
| 2 | Loop count (1 unless mode 1) |
| 3 | Macro index = buffer ID − 1 (§2) |

This resolves the "format unknown" noted in
`docs/protocol/keycodes.md` and `docs/protocol/wireless.md`. The
matrix block itself is unchanged: 504 bytes per layer over dongle
`0x01`/`0x41`, entry `i` at offset `4i` (§7 example). Only macros
actually bound to a key in some layer enter the buffer; unbound
macros are not uploaded (`decompiled` FUN_0048d2d0).
`ApplySetting` uploads the buffer only when at least one macro is
bound and at least one layer is dirty (FUN_0048dbc0, flag bit 0);
it writes the matrix first, then the macro buffer
(`decompiled`). Whether clearing all macros clears the device store
is unproven — with nothing bound, the OEM app sends no macro write
at all in that path (`decompiled`, absence noted).

Sibling warning: a different device class in the same binary
(FUN_00488370) uses type byte `0x10` with the mode in byte 2 and no
count. That is not the F75 encoding.

## 5. Write sequence

### 5.1 Dongle (2.4G) — `CDev3632::SetMacro` FUN_00486940 → FUN_004868a0 → FUN_004862f0

`decompiled` throughout:

1. Cut the buffer into 512-byte blocks. For block `b` (0-based):
   dongle cmd `0x03`, sub-mode (byte 4 high nibble) = `b`.
2. Cut each block into 14-byte packets: byte 2 = packets in this
   block, byte 3 = packet index, byte 4 = `(b<<4)|chunk_len`,
   payload at bytes 5–18, sum checksum at byte 19 (framing as in
   `docs/protocol/wireless.md`).
3. Wait for the echo ack per packet (cmd match, index match).
   Retry on timeout/CRC, up to 5 retries per packet; 15 ms pacing
   before each packet (FUN_004862f0). Log `WriteMacroData %d` per
   block; 100 ms sleep between blocks (FUN_004868a0).
4. A 4096-byte buffer is therefore 8 blocks (sub 0–7), 37 packets
   per full block (`ceil(512/14)`).

The `CDevG5KB::SetMacro` wrapper (FUN_0048b960) delegates here when
a wireless object exists; otherwise it uses the wired path (§5.2).
A third form, FUN_0048fb30 → FUN_0048f540 (cmd `0x03` in a 520-byte
report-`0x09` frame), belongs to the other device class in the
binary, not the F75 dongle — see §9.

### 5.2 Wired — `CDevG5KB::SetMacro` FUN_0048b960 → FUN_0048b4d0

Write cmd `0x05`, sub 0, in the 520-byte feature-report frame
(report `0x06` for Fw=24): `[0]=06 [1]=05 [2]=00 [3]=00
[4]=pages [5]=index [6..8]=len LE [8..]=data`, 512 bytes per page,
no ack. `HidD_SetFeature` retry ×3 on failure, 20 ms before each
chunk, 70 ms between retries. `decompiled`.

## 6. Read sequence

| Transport | Entry | Request | Reply |
|---|---|---|---|
| Dongle | FUN_00486980 → FUN_004865d0 (`SendCMD`) | One packet `13 43 01 00 00 …` (cmd `0x43`, total 1, index 0, sub 0, len 0) + checksum | Cmd-`0x43` packets reassembled by index until all `total` arrive or the caller-supplied length fills; 3 request retries on timeout. `decompiled` |
| Wired | FUN_0048b9b0 (`GetMacro`, cmd `0x85`) | Per 512-byte page: SetFeature `06 85 00 00 pages index len_lo len_hi`, then GetFeature | Payload copied from offset 8 per page. `decompiled` |
| Report-`0x09` class | FUN_0048fb80 (cmd `0x43` at byte 2, checksum at byte 1) | 520-byte feature report, same page shape | Not the F75 dongle path. `decompiled` |

Both wrappers take `(buffer, length)`. The dongle wrapper forwards
the caller's length to `SendCMD` (assembly at 0x486980); the OEM
caller that picks the read length (presumably
`MacroBufferSize`) was not located in this pass, and no code was
found that parses a read-back buffer into editable macros — the
read path's caller and its use are open questions.

## 7. Worked example

Macro "a, b, c", single tap of each key with 50 ms before B and C,
loop = cycle 1 time, bound to **F12** (matrix index 78 —
`docs/protocol/keycodes.md`).

App items (delay = before the item, §1.2):

| # | Code | Down/up | Delay |
|---|---|---|---|
| 1 | A (`0x41`→HID `0x04`) | down | 0 |
| 2 | A | up | 0 |
| 3 | B (`0x42`→`0x05`) | down | 50 |
| 4 | B | up | 0 |
| 5 | C (`0x43`→`0x06`) | down | 50 |
| 6 | C | up | 0 |

Record: name `"a, b, c"` = 7 chars → `name_len` 14 (`0x0e`),
UTF-16LE. Events: `00 00 00 04`, `80 00 00 04`, `00 00 32 05`,
`80 00 00 05`, `00 00 32 06`, `80 00 00 06`. Record size
1+14+24 = 39 (`0x27`). One macro ⇒ directory is one entry:
addr 4, size 39. Buffer (43 bytes):

```
04 00 27 00 0e 61 00 2c 00 20 00 62 00 2c 00 20 00 63 00
00 00 00 04 80 00 00 04 00 00 32 05 80 00 00 05 00 00 32 06 80 00 00 06
```

Dongle write (cmd `0x03`, block 0 = sub 0, 4 packets):

```
13 03 04 00 0e 04 00 27 00 0e 61 00 2c 00 20 00 62 00 2c 9c
13 03 04 01 0e 00 20 00 63 00 00 00 00 04 80 00 00 04 00 34
13 03 04 02 0e 00 32 05 80 00 00 05 00 00 32 06 80 00 00 9e
13 03 04 03 01 06 00 00 00 00 00 00 00 00 00 00 00 00 00 24
```

Dongle read-back request:

```
13 43 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 57
```

Wired write header (one page): `06 05 00 00 01 00 2b 00` + the
43 buffer bytes. Wired read: `06 85 00 00 01 00 2b 00` request,
same shape back.

Matrix entry for F12 (normal layer, offset 78×4 = 312), loop type 0
count 1, macro index 0:

```
03 01 01 00
```

## 8. Verdict on `research/related-protocols.md` §1–2

| Claim (`related`) | Verdict |
|---|---|
| Store header `[addr u16 LE, size u16 LE]` per macro, then `[name_len][name][events]` | **Confirmed** (`decompiled` FUN_0048d2d0, FUN_0048dbc0) |
| Event `[(kind<<4)\|(delay>>16)\|0x80 if release, delay>>8, delay, code]`, kinds 0 key / 1 modifier / 2 mouse / 3,4 move / 5 wheel | **Confirmed**, with refinements: delay is 20-bit (clamped), release bit never set for kinds 3–5, kind 3 = X and kind 4 = Y, wheel sign from the `0xf5`/`0xf6` items |
| Dongle write `0x03` / read `0x43`, 512-byte blocks, sub = block number | **Confirmed** for writes (FUN_004868a0); read is one `SendCMD` for a caller length, not a per-block read (FUN_004865d0) |
| Wired macro `0x05` write / `0x85` read | **Confirmed** (FUN_0048b960, FUN_0048b9b0) |
| Matrix macro entry `[03, mode, count, index]` | **Confirmed** (FUN_0048c820 + FUN_0048d2d0); count is written as 1 for loop modes 2 and 4 |
| Name encoding | **Refined**: UTF-16LE, `name_len` counts bytes, max 30 chars (the survey left the encoding open) |

## 9. Contradictions and clarifications

- `docs/protocol/wireless.md` lists no `0x03`/`0x43` commands and
  calls the macro entry format unknown. Both are now resolved
  (`decompiled`, §4–§6); the doc's `third-party` source simply
  cannot edit macros.
- `docs/protocol/keycodes.md` says the macro entry format is
  unknown. Resolved in §4.
- The inventory (§4.4) presents FUN_0048fb80 (cmd `0x43`) as the
  wireless macro read. Decompiled, it is a 520-byte report-`0x09`
  accessor for the other device class; the F75 dongle path is
  FUN_00486980 → FUN_004865d0 with the same cmd byte `0x43` in the
  20-byte frame. Same for writes: FUN_0048fb30/FUN_0048f540 vs. the
  dongle's FUN_00486940/FUN_004868a0.
- FUN_0048cf48 is a second copy of the StMacro→HdMacro builder in
  the same binary (same mapping, same swap condition). It changes
  nothing vector-wise; cited here so a later reader does not treat
  the pair as two formats. A genuinely different macro format
  exists for a sibling class (FUN_00488930: 128-byte record,
  delay/100 packing) — not used by the F75 classes.
- Loop-text assignment (mode 2 = until released, mode 4 = until
  any key) is `inferred` (§3), the one place this description is
  not `decompiled`.

## 10. Open questions

- Read-back caller and length: who calls `GetMacro` (vtable slot
  `+0x5c`) on connect, with what length, and is the buffer parsed
  into editable macros or only displayed?
- Loop mode text↔value mapping (§3) — needs a capture or a UI-code
  read of the radio buttons in `CPickMacroDlg`.
- Device-type word (`device+0x10`) value for the F75 rows, i.e.
  whether the F3/F4 swap can ever trigger on this keyboard.
- What `MaxLoopCnt`/`MaxDelay`/`MaxAction` = 0 (the F75 defaults)
  do in the editor.
- Clearing behaviour: with no keys bound, the OEM app sends no
  macro write — does the firmware store survive until the next
  save with macros, and is an all-zero directory ever sent?
- Delay unit confirmation: `inferred` ms (§1.2). A capture of a
  timed macro would settle it.
