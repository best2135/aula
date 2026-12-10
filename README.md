<div align="center">
  <img src="docs/images/logo.svg" alt="Aula logo" width="112" height="112">
  <h1>Aula</h1>

  <p>
    <img src="https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white" alt="Rust 2024">
    <img src="https://img.shields.io/badge/UI-Rune%20(wgpu)-C026D3" alt="Rune UI on wgpu">
    <img src="https://img.shields.io/badge/Platform-Linux-FCC624?logo=linux&logoColor=black" alt="Linux">
    <img src="https://img.shields.io/badge/Transport-hidraw-4B5563" alt="hidraw">
    <img src="https://img.shields.io/badge/Input-evdev-4B5563" alt="evdev">
    <img src="https://img.shields.io/badge/Audio-PipeWire-0E7490" alt="PipeWire">
    <img src="https://img.shields.io/badge/Device-AULA%20F75-7C3AED" alt="AULA F75">
  </p>

  <p>
    <a href="#install">Install</a> ·
    <a href="#run-the-app">App</a> ·
    <a href="#use-the-cli">CLI</a> ·
    <a href="#how-it-fits-together">Crates</a> ·
    <a href="#check-a-change">Checks</a> ·
    <a href="#documentation">Docs</a>
  </p>
</div>

Aula is a Linux configurator for the AULA F75 keyboard. The vendor app is
Windows-only, so Aula maps the keyboard's USB protocol from real captures and
readbacks and documents every byte in [`docs/protocol/`](docs/protocol/).
**Aula Studio**, the desktop app, draws the F75 from its real layout, streams
live lighting to it over the 2.4 GHz receiver or the USB cable, and edits what
each key does. The `aula` command covers the same ground from a shell.

<p align="center">
  <img src="docs/images/studio.png" alt="Aula Studio Lighting tab: the F75 lit by a rainbow wave beside the effect grid, brightness steps and motion sliders" width="860">
  <br>
  <em>Lighting: pick an effect and tune it; it streams to the keyboard live</em>
</p>

<table>
  <tr>
    <td width="33%"><img src="docs/images/studio-keys.png" alt="Keys tab: M remapped to P and Caps Lock to Esc, shown in orange on the board, with the action grid"></td>
    <td width="33%"><img src="docs/images/studio-macros.png" alt="Macros tab: a recorded macro with its taps and waits, bound to F5"></td>
    <td width="33%"><img src="docs/images/studio-device.png" alt="Device tab: model, cable connection and firmware, with a key test heatmap on the board"></td>
  </tr>
  <tr>
    <td align="center"><em>Keys: click a key, press its new one</em></td>
    <td align="center"><em>Macros: record, then bind to a key</em></td>
    <td align="center"><em>Device: facts and a key test</em></td>
  </tr>
</table>

Every screenshot is the real app, rendered headlessly by Rune from a snapshot
scene in [`app/src/main.rs`](app/src/main.rs). The key presses and remaps in
them are sample input.

## Status

| Area | State |
|---|---|
| Model, firmware version, battery | Works on a real F75 |
| Live per-key lighting (realtime stream) | Works on a real F75, receiver (`0x88`) and cable (`0x08`) |
| Effects: static, breathing, rainbow wave, ripple, heatmap, starlight, aurora, audio bars… | Work in the app and the CLI |
| Read keymap, settings, colors, palette, macros | Read-only commands work on a real F75 |
| Write keymap, on-board lighting, macros | Encoders are built and tested against readbacks; not yet sent to a keyboard |
| Studio: Lighting | Done: every effect, brightness and parameters, streamed live |
| Studio: Keys | Remap any key on either layer by pressing it or picking from every assignable action. Reads the keyboard's keymap on connect; edits stay in the app until a write is tested |
| Studio: Macros | Record taps with their timing, edit waits, bind to a key, set repeat. Kept in the app until a write is tested |
| Studio: Device | Model, connection, firmware, battery, and a key test fed by the F75's own key presses |

Aula never sends a write the vendor app was not seen sending, and never sends
firmware, bootloader or factory-reset commands.

## Install

You need Rust (edition 2024) and, for the app, the runtime libraries Rune loads
at startup (`libxkbcommon`, `libwayland-client`).

Give your user access to the keyboard. The udev rule matches only the F75's
USB IDs, so no other keyboard is exposed:

```bash
sudo install -m 644 packaging/70-aula-f75.rules /etc/udev/rules.d/
sudo udevadm control --reload
sudo udevadm trigger --subsystem-match=hidraw
sudo udevadm trigger --subsystem-match=input
```

Replug the receiver (or reboot) so the input nodes pick up the new access.

## Run the app

```bash
cargo run -p aula-studio
```

- **Lighting:** pick an effect, set brightness, tune its color and motion. With
  the receiver or cable plugged in, the effect streams to the keyboard; without
  it, Studio previews it on screen.
- **Keys:** click a key on the board, then press the key or shortcut it should
  send, or choose from keys, shortcuts, media, mouse and system actions. Esc
  cancels.
- **Macros:** make a macro, press Record and type (Esc stops), then choose the
  key that runs it.
- **Device:** check the connection and battery, and press keys on the F75 to
  see each one register.

Rune renders headlessly too, which is how the screenshots above are made:

```bash
cargo run -p aula-studio -- --snap docs/images/studio.png --at 2 --scene rainbow
cargo run -p aula-studio -- --snap docs/images/studio-keys.png --at 2 --scene keys-remapped
cargo run -p aula-studio -- --snap docs/images/studio-macros.png --at 2 --scene macros-recorded
cargo run -p aula-studio -- --snap docs/images/studio-device.png --at 2 --scene device-tested
cargo run -p aula-studio -- --tree tree.json --at 2
```

The checked-in images are those renders scaled to 1720 px wide.

## Use the CLI

```bash
cargo run -p aula-cli -- info                       # model, firmware version, battery
cargo run -p aula-cli -- play rainbow_wave          # stream an effect (see `effects`)
cargo run -p aula-cli -- keys ff0000 w a s d        # light keys by name
cargo run -p aula-cli -- identify                   # light each key in turn to check the map
cargo run -p aula-cli -- keymap --layer fn          # print the Fn layer (read-only)
cargo run -p aula-cli -- settings                   # print on-board lighting, sleep, debounce
cargo run -p aula-cli -- dump > f75.json            # back up every device block (read-only)
```

Every command takes `--transport auto|wired|dongle`. Run `aula --help` for the rest.

## How it fits together

| Crate | Role |
|---|---|
| [`aula-proto`](crates/aula-proto) | Wire protocol: packet framing, commands, typed keymap, settings, macros, layout. No I/O. |
| [`aula-hid`](crates/aula-hid) | Finds the keyboard through sysfs `hidraw` and moves packets over the receiver or the cable. |
| [`aula-fx`](crates/aula-fx) | Lighting effects as pure functions of layout, time, key presses and audio. |
| [`aula-input`](crates/aula-input) | Reads F75 key presses from evdev, read-only, F75 nodes only. |
| [`aula-audio`](crates/aula-audio) | 16 smoothed frequency bands from the PipeWire sink monitor. |
| [`aula-engine`](crates/aula-engine) | The runtime loop: renders effects, plans packets, streams them, polls battery. |
| [`aula-store`](crates/aula-store) | Local profiles and macros, with JSON import and export. |
| [`aula-cli`](crates/aula-cli) | The `aula` command. |
| [`app`](app) | Aula Studio, the Rune desktop app. |

## Check a change

```bash
scripts/check-local.sh          # fmt, clippy -D warnings, tests, file size, folder shape, privacy scan
scripts/check-local.sh --fast   # the same without tests
scripts/install-hooks.sh        # pre-commit and commit-msg hooks for this checkout
```

## Documentation

- [AGENTS.md](AGENTS.md): layout, conventions and the hard rules for changing this repo
- [docs/protocol/wireless.md](docs/protocol/wireless.md): the 2.4 GHz receiver protocol, with an evidence label on every claim
- [docs/protocol/wired.md](docs/protocol/wired.md): the USB cable protocol (520-byte feature reports)
- [docs/protocol/keycodes.md](docs/protocol/keycodes.md): keymap entry types and every assignable function
- [docs/protocol/oem/](docs/protocol/oem/): what the vendor app does, by feature: handshake, lighting, keymap, macros, settings, status and knob, device data
- [docs/oem-feature-parity.md](docs/oem-feature-parity.md): every vendor feature and whether Aula needs it
- [docs/layout.md](docs/layout.md): the F75 key layout and LED indexes
- [docs/capture-guide.md](docs/capture-guide.md): how to record a USB capture of the vendor app on Windows
- [research/](research/): readbacks from a real F75, related keyboards, and reverse-engineering notes
