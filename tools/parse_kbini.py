#!/usr/bin/env python3
"""Print every key record and the [OPT] fields of an OEM KB.ini.

Usage: python3 -I tools/parse_kbini.py <path-to-KB.ini>

Reads a vendor KB.ini at runtime; the vendor file itself is never
committed. Stdlib only.

Record formats, from the OEM loader (decompiled, FUN_00412720 for the
key sections and FUN_004107b0 / FUN_00410a70 for [OPT]):

  [KEY]   Kn=x1,y1,x2,y2,type,code,extra,led_index
          x1,y1,x2,y2 are the key rectangle in the keyboard image
          (keyimg.png), in pixels. type 0x02: code is a Windows
          virtual-key code, extra is 0 on the F75. type 0x09: extra
          is a literal 4-byte matrix entry, big-endian as written.
  [FN1]   Kn=type,code,extra          (Fn-layer override for that Kn;
          rectangle and index are inherited from the [KEY] record)
  [OPT]   Kn-style header fields (see the printed list).

A ';' comment line directly above a Kn line names the key. Commented
lines (';' or '//') are reported separately at the end of [OPT].

The last [KEY] field is the single index the OEM matrix uses for a
key. On the F75 the LED index and the matrix index are that same
number (the per-key colour table and both matrix layers are indexed
by it), so both columns below print it. There is no second index
field in the file.
"""

import re
import sys
from pathlib import Path

# Windows virtual-key code -> (name, HID usage page 0x07 or None).
# Only the codes a keyboard KB.ini uses; unknown codes print raw.
VK = {
    0x08: ("Backspace", 0x2A), 0x09: ("Tab", 0x2B), 0x0D: ("Enter", 0x28),
    0x10: ("Shift", None), 0x11: ("Ctrl", None), 0x12: ("Alt", None),
    0x13: ("Pause", 0x48), 0x14: ("CapsLock", 0x39), 0x1B: ("Esc", 0x29),
    0x20: ("Space", 0x2C), 0x21: ("PageUp", 0x4B), 0x22: ("PageDown", 0x4E),
    0x23: ("End", 0x4D), 0x24: ("Home", 0x4A), 0x25: ("Left", 0x50),
    0x26: ("Up", 0x52), 0x27: ("Right", 0x4F), 0x28: ("Down", 0x51),
    0x2C: ("PrintScreen", 0x46), 0x2D: ("Insert", 0x49),
    0x2E: ("Delete", 0x4C), 0x5B: ("LeftWin", 0xE3), 0x5C: ("RightWin", 0xE7),
    0x5D: ("Menu", 0x65), 0x90: ("NumLock", 0x53), 0x91: ("ScrollLock", 0x47),
    0xA0: ("LeftShift", 0xE1), 0xA1: ("RightShift", 0xE5),
    0xA2: ("LeftCtrl", 0xE0), 0xA3: ("RightCtrl", 0xE4),
    0xA4: ("LeftAlt", 0xE2), 0xA5: ("RightAlt", 0xE6),
    0xBA: ("Semicolon", 0x33), 0xBB: ("Equals", 0x2E),
    0xBC: ("Comma", 0x36), 0xBD: ("Minus", 0x2D), 0xBE: ("Period", 0x37),
    0xBF: ("Slash", 0x38), 0xC0: ("Grave", 0x35),
    0xDB: ("LeftBracket", 0x2F), 0xDC: ("Backslash", 0x31),
    0xDD: ("RightBracket", 0x30), 0xDE: ("Apostrophe", 0x34),
    0xFA: ("Fn", None),
}
# Digit and letter VK codes are ASCII; HID usages follow the order in
# docs/protocol/keycodes.md (1..0, then Q W E R ... in QWERTY order).
for _i, _d in enumerate("1234567890"):
    # VK '1'..'9' are 0x31..0x39 and '0' is 0x30; HID 0x1E..0x26, then 0x27.
    VK[0x31 + _i if _d != "0" else 0x30] = (
        _d, [0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27][_i])
for _i, _c in enumerate("QWERTYUIOPASDFGHJKLZXCVBNM"):
    VK[0x41 + ord(_c) - 0x41] = (_c, [0x14, 0x1A, 0x08, 0x15, 0x17, 0x1C, 0x18, 0x0C, 0x12, 0x13,
                                     0x04, 0x16, 0x07, 0x09, 0x0A, 0x0B, 0x0D, 0x0E, 0x0F,
                                     0x1D, 0x1B, 0x06, 0x19, 0x05, 0x11, 0x10][_i])
for _i in range(12):
    VK[0x70 + _i] = (f"F{_i + 1}", 0x3A + _i)


def describe(type_, code, extra):
    """One-line default function for a (type, code, extra) triple."""
    if type_ == 0x02:
        name, hid = VK.get(code, (f"VK 0x{code:02X}", None))
        extra_s = "" if extra == 0 else f" extra=0x{extra:X}"
        hid_s = f"HID 0x{hid:02X}" if hid is not None else "no HID usage"
        return f"VK 0x{code:02X} {name} ({hid_s}){extra_s}"
    if type_ == 0x09:
        wire = extra.to_bytes(4, "big")
        return "wire " + " ".join(f"{b:02X}" for b in wire) + f" (code field 0x{code:X})"
    return f"type 0x{type_:02X} code 0x{code:X} extra 0x{extra:X}"


def parse_int(text):
    text = text.strip()
    return int(text, 16) if text.lower().startswith("0x") else int(text, 10)


def main(argv):
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    path = Path(argv[1])
    text = path.read_text(encoding="utf-8", errors="replace")
    opt, commented, keys, fn1, names = [], [], {}, {}, {}
    section, pending_name = None, None
    for raw in text.splitlines():
        line = raw.strip()
        if not line:
            continue
        if line.startswith("[") and line.endswith("]"):
            section = line[1:-1].strip().upper()
            pending_name = None
            continue
        if line.startswith(";") or line.startswith("//"):
            body = line[1:].strip() if line.startswith(";") else ""
            if "=" in body and section == "OPT":
                commented.append(body)
            elif body and ("=" not in body or section != "OPT"):
                # A key name may itself contain '=' (the Equals key).
                pending_name = body
            continue
        if "=" not in line:
            continue
        key, _, value = line.partition("=")
        key, value = key.strip(), value.strip()
        if section == "OPT":
            opt.append((key, value))
        elif section == "KEY" and re.fullmatch(r"K\d+", key):
            fields = [f.strip() for f in value.split(",")]
            if len(fields) != 8:
                print(f"warning: {key} has {len(fields)} fields, expected 8", file=sys.stderr)
                continue
            x1, y1, x2, y2, type_, code, extra, led = (parse_int(f) for f in fields)
            keys[int(key[1:])] = dict(rect=(x1, y1, x2, y2), type=type_, code=code,
                                       extra=extra, led=led)
            if pending_name is not None:
                names[int(key[1:])] = pending_name
            pending_name = None
        elif section in ("FN1", "FN2") and re.fullmatch(r"K\d+", key):
            fields = [f.strip() for f in value.split(",") if f.strip()]
            layer = fn1.setdefault(section, {})
            if len(fields) == 3:
                type_, code, extra = (parse_int(f) for f in fields)
                layer[int(key[1:])] = (type_, code, extra)
            else:
                print(f"warning: {section} {key} has {len(fields)} fields, expected 3",
                      file=sys.stderr)
            pending_name = None

    print(f"file: {path}")
    print("\n[OPT]")
    for key, value in opt:
        print(f"{key}={value}")
    if commented:
        print("\n[OPT] commented out in file:")
        for line in commented:
            print(f";{line}")
    print("\n[KEY]  (Kn order; led = matrix index, the one index field in the file)")
    print("K\tname\trect_px (x1,y1,x2,y2)\tled\tmatrix\ttype\tdefault function\tFN1 default")
    for n in sorted(keys):
        k = keys[n]
        name = names.get(n) or VK.get(k["code"], ("?", None))[0] if k["type"] == 0x02 else "?"
        if k["type"] == 0x09:
            name = names.get(n, "?")
        fn = fn1.get("FN1", {}).get(n)
        fn_s = describe(*fn) if fn else "-"
        x1, y1, x2, y2 = k["rect"]
        print(f"K{n}\t{name}\t{x1},{y1},{x2},{y2}\t{k['led']}\t{k['led']}\t"
              f"0x{k['type']:02X}\t{describe(k['type'], k['code'], k['extra'])}\t{fn_s}")
    for section in sorted(fn1):
        if section == "FN1":
            continue
        print(f"\n[{section}]")
        for n in sorted(fn1[section]):
            print(f"K{n}\t{describe(*fn1[section][n])}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
