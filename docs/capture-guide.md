# Capturing the OEM software's USB traffic

These captures show which bytes the official AULA software sends for each setting. Each one maps one feature.

## Setup, once

1. Use a Windows PC, or a Windows VM with the dongle passed through as a USB device. With a VM, pass the whole dongle (`3554:fa09`) to the guest. Host-side capture of a passed-through device also works with `usbmon` on Linux.
2. Install Wireshark with the USBPcap option ticked. Reboot after installing.
3. Install the official AULA F75 software.
4. Plug in the 2.4G dongle and switch the keyboard to 2.4G mode. Do one session over the cable later. The wired protocol is different.

## Per session

1. Open Wireshark and start capturing on the USBPcap interface the dongle is on. If you're not sure which one, start all of them and stop the extras after you see traffic.
2. Open the AULA software.
3. Do one action at a time. After each action, wait about 3 seconds and write down the time and what you did. The pause separates the packets in the capture.
4. Stop the capture and save it as `.pcapng`.
5. Name it after the session (`01-startup.pcapng`) and save your notes next to it as `01-startup.txt`.

## Sessions

Start each session from a freshly opened app, except where noted.

| # | Name | Actions, with a 3-second pause between each |
|---|---|---|
| 01 | startup | Open the app. Wait 10 seconds. Close it. |
| 02 | effects | Select every built-in lighting effect in order, once each. |
| 03 | brightness | Set one effect. Move brightness through every step, min to max. |
| 04 | speed | Same effect. Move speed through every step. |
| 05 | direction-color | Change direction on an effect that has one. Change the effect color to red, green, blue, white, then rainbow or colorful mode. |
| 06 | custom-static | Custom or per-key mode. Set Esc red, apply. Set Space blue, apply. Set all keys green, apply. |
| 07 | remap | Remap Caps Lock to Ctrl, apply. Remap F1 to Play/Pause, apply. Restore defaults, apply. |
| 08 | macro | Record a macro "a, b, c" with delays. Assign it to F12. Apply. Delete it. |
| 09 | fn-layer | Change any Fn-layer or second-layer key, apply, then revert. |
| 10 | settings | Change every device setting one at a time: polling rate, sleep timer, key response or debounce, Windows key lock, knob function. Restore each afterwards. |
| 11 | status | Leave the app open 30 seconds without touching it. This shows battery and status polling. |
| 12 | profiles | Switch between every onboard profile. |
| 13 | reset | Skip this one unless asked. It resets the keyboard. |
| 14 | wired | Repeat sessions 01, 02 and 06 over the USB cable. |

Do not run firmware updates while capturing.

## Sending them

Put the `.pcapng` files and their `.txt` notes in `research/captures/oem-f75/` in this repo, or anywhere on this computer, and say where they are. `tools/decode_capture.py` turns each one into a packet table.
