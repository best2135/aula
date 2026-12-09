<img src="assets/icon.svg" width="64" height="64" alt="">

# Aula

A Linux configurator for the AULA F75 keyboard, written in Rust with [Rune](https://github.com/anomalyco/rune).

The OEM software is Windows-only. This project maps the keyboard's USB protocol and documents it in [`docs/protocol/`](docs/protocol/).

## Status

- Model detection over the 2.4G dongle works on a real F75.
- Solid and per-key color packets are encoded and tested against captures. They have not been sent to an F75 yet.
- Built-in effects, key remapping and macros are being mapped.

## Setup

Give your user access to the keyboard's HID nodes:

```sh
sudo install -m 644 packaging/70-aula-f75.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=hidraw
```

## Build

```sh
cargo test --workspace
```
