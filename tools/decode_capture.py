#!/usr/bin/env python3
"""Decode HID packets for the AULA dongle and wired keyboard from a capture.

Reads a pcap/pcapng with tshark and prints one row per HID packet to or
from the 2.4G dongle (USB 3554:fa09) or the wired keyboard (USB
258a:010c): frame number, relative time, direction, transfer type,
report ID, hex bytes, and for report 0x13 packets the decoded header
(command, packet total, packet index, sub-mode nibble, payload length)
plus a checksum flag. Control transfers (SET_REPORT/GET_REPORT) and
interrupt transfers are included; empty polls with no data are skipped.

Usage:
    tools/decode_capture.py CAPTURE.pcapng
    tools/decode_capture.py --summary CAPTURE.pcapng

Requires tshark on PATH. Capture files are treated as untrusted data:
tshark only reads them, nothing in a capture is executed.
"""

import argparse
import shutil
import subprocess
import sys

# USB vendor/product pairs this project cares about:
# the 2.4G dongle and the wired keyboard.
TARGETS = {(0x3554, 0xFA09), (0x258A, 0x010C)}

FIELDS = [
    "frame.number",
    "frame.time_relative",
    "usb.src",
    "usb.dst",
    "usb.bus_id",
    "usb.device_address",
    "usb.transfer_type",
    "usb.endpoint_address",
    "usb.data_len",
    "usb.control_stage",
    "usb.idVendor",
    "usb.idProduct",
    "usb.setup.bRequest",
    "usbhid.setup.bRequest",
    "usb.setup.wValue",
    "usbhid.setup.wValue",
    "usbhid.setup.wIndex",
    "usbhid.setup.wIndex",
    "usbhid.data.report_id",
    "usbhid.data",
    "usb.data_fragment",
    "usb.control.Response",
    "data",
]

TRANSFER_NAMES = {
    0x00: "isochronous",
    0x01: "interrupt",
    0x02: "control",
    0x03: "bulk",
}

# HID class requests carried in control transfers.
GET_REPORT = 1
SET_REPORT = 9


def parse_int(text):
    text = (text or "").strip()
    if not text:
        return None
    try:
        return int(text, 0)
    except ValueError:
        return None


def parse_hex(text):
    cleaned = "".join(ch for ch in (text or "") if ch not in ",: \t")
    if not cleaned or len(cleaned) % 2:
        return None
    try:
        return bytes.fromhex(cleaned)
    except ValueError:
        return None


def load_rows(path):
    tshark = shutil.which("tshark")
    if tshark is None:
        raise SystemExit("tshark not found on PATH")
    cmd = [tshark, "-r", path, "-T", "fields", "-E", "separator=\t"]
    for field in FIELDS:
        cmd += ["-e", field]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        detail = (proc.stderr or proc.stdout or "").strip().splitlines()
        raise SystemExit(f"tshark failed on {path}: {detail[0] if detail else 'unknown error'}")
    rows = []
    for line in proc.stdout.splitlines():
        parts = line.split("\t")
        parts += [""] * (len(FIELDS) - len(parts))
        rows.append(dict(zip(FIELDS, parts)))
    return rows


def device_map(rows):
    """Map (bus, device address) and bare address to (vid, pid)."""
    by_key = {}
    by_addr = {}
    for row in rows:
        vid = parse_int(row["usb.idVendor"])
        pid = parse_int(row["usb.idProduct"])
        if vid is None or pid is None:
            continue
        addr = row["usb.device_address"].strip()
        by_key[(row["usb.bus_id"].strip(), addr)] = (vid, pid)
        by_addr.setdefault(addr, (vid, pid))
    return by_key, by_addr


def looks_like_target_packet(data):
    """Fallback for captures that start after enumeration.

    A 20-byte report 0x13 packet with a valid checksum, or a 520-byte
    wired feature report, is treated as belonging to a target device
    when no device descriptor was captured to prove it.
    """
    if data is None:
        return False
    if len(data) == 20 and data[0] == 0x13:
        return (sum(data[:19]) & 0xFF) == data[19]
    if len(data) in (520, 521) and data[0] == 0x06:
        return True
    return False


def hid_packets(rows):
    by_key, by_addr = device_map(rows)
    packets = []
    for row in rows:
        data = None
        for field in ("usbhid.data", "usb.data_fragment", "usb.control.Response", "data"):
            data = parse_hex(row[field])
            if data:
                break
        if not data:
            continue

        transfer = parse_int(row["usb.transfer_type"])
        b_request = parse_int(row["usbhid.setup.bRequest"])
        if b_request is None:
            b_request = parse_int(row["usb.setup.bRequest"])
        w_value = parse_int(row["usbhid.setup.wValue"])
        if w_value is None:
            w_value = parse_int(row["usb.setup.wValue"])
        stage = parse_int(row["usb.control_stage"])

        is_hid_report_request = transfer == 0x02 and b_request in (GET_REPORT, SET_REPORT)
        if transfer == 0x02 and not is_hid_report_request and not row["usbhid.data"].strip():
            continue
        if is_hid_report_request and b_request == GET_REPORT and stage == 0:
            continue  # setup packet only; the data arrives in a later frame
        if len(data) == 8 and transfer == 0x02 and b_request is not None and not is_hid_report_request:
            continue  # a bare control setup packet, not HID data

        addr = row["usb.device_address"].strip()
        device = by_key.get((row["usb.bus_id"].strip(), addr)) or by_addr.get(addr)
        if device is not None and device not in TARGETS:
            continue
        if device is None and not looks_like_target_packet(data):
            continue

        ep_dir = parse_int(row["usb.endpoint_address"])
        if ep_dir is not None:
            direction = "device->host" if ep_dir & 0x80 else "host->device"
        elif row["usb.src"].strip() == "host":
            direction = "host->device"
        else:
            direction = "device->host"

        transfer_name = TRANSFER_NAMES.get(transfer, f"0x{transfer:02x}" if transfer is not None else "?")
        if is_hid_report_request:
            transfer_name += " SET_REPORT" if b_request == SET_REPORT else " GET_REPORT"

        report_id = None
        if is_hid_report_request and w_value is not None:
            report_id = w_value & 0xFF
        else:
            report_id = parse_int(row["usbhid.data.report_id"])
            if report_id is None and len(data) == 20 and data[0] == 0x13:
                report_id = 0x13

        packets.append(
            {
                "frame": parse_int(row["frame.number"]),
                "time": row["frame.time_relative"].strip(),
                "direction": direction,
                "transfer": transfer_name,
                "report_id": report_id,
                "device": device,
                "data": data,
                "endpoint": row["usb.endpoint_address"].strip(),
            }
        )
    return packets


def decode_13(data):
    if len(data) != 20 or data[0] != 0x13:
        return None
    ok = (sum(data[:19]) & 0xFF) == data[19]
    return {
        "command": data[1],
        "total": data[2],
        "index": data[3],
        "sub": data[4] >> 4,
        "plen": data[4] & 0x0F,
        "raw_sub": data[4],
        "checksum_ok": ok,
    }


def format_row(pkt):
    data = pkt["data"]
    report = f"0x{pkt['report_id']:02x}" if pkt["report_id"] is not None else "-"
    decoded = decode_13(data)
    if decoded is None:
        tail = "-"
    else:
        tail = (
            f"cmd=0x{decoded['command']:02x} total={decoded['total']} index={decoded['index']} "
            f"sub=0x{decoded['sub']:x} plen={decoded['plen']} "
            f"csum={'OK' if decoded['checksum_ok'] else 'FAIL'}"
        )
    device = f"{pkt['device'][0]:04x}:{pkt['device'][1]:04x}" if pkt["device"] else "unknown"
    return (
        f"{pkt['frame']} {pkt['time']} {pkt['direction']} {pkt['transfer']} "
        f"report={report} dev={device} ep={pkt['endpoint'] or '-'} "
        f"len={len(data)} {' '.join(f'{b:02x}' for b in data)} | {tail}"
    )


def print_packets(packets):
    print("frame time(s) direction transfer report dev ep len hex | 0x13 decode")
    for pkt in packets:
        print(format_row(pkt))


def print_summary(packets):
    groups = {}
    other = 0
    for pkt in packets:
        decoded = decode_13(pkt["data"])
        if decoded is None:
            other += 1
            continue
        key = (decoded["command"], decoded["sub"], pkt["direction"])
        groups.setdefault(key, []).append(pkt)
    print("command sub-mode direction count example")
    for (command, sub, direction), members in sorted(groups.items()):
        example = members[0]
        hexbytes = " ".join(f"{b:02x}" for b in example["data"])
        print(
            f"0x{command:02x} 0x{sub:x} {direction} {len(members)} "
            f"frame={example['frame']} {hexbytes}"
        )
    bad = sum(
        1
        for pkt in packets
        if (d := decode_13(pkt["data"])) is not None and not d["checksum_ok"]
    )
    print(f"non-0x13 HID packets: {other}")
    print(f"0x13 packets with bad checksum: {bad}")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("capture", help="pcap/pcapng capture to decode")
    parser.add_argument(
        "--summary",
        action="store_true",
        help="group 0x13 packets by command byte and sub-mode nibble",
    )
    args = parser.parse_args(argv)
    packets = hid_packets(load_rows(args.capture))
    if args.summary:
        print_summary(packets)
    else:
        print_packets(packets)
    return 0


if __name__ == "__main__":
    sys.exit(main())
