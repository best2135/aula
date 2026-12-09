<img src="assets/icon.svg" width="64" height="64" alt="">

# Aula

A Linux configurator for the AULA F75 keyboard, written in Rust with [Rune](https://github.com/anomalyco/rune).

The OEM software is Windows-only. This project maps the keyboard's USB protocol and documents it in [`docs/protocol/`](docs/protocol/).

## Status

- Model detection over the 2.4G dongle works on a real F75.
- Solid and per-key color packets are encoded and tested against captures. They have not been sent to an F75 yet.
- Built-in effects, key remapping and macros are being mapped.

## Setup

Give your user access to the keyboard's HID nodes and, for
`aula-input`, its keyinput nodes. The rule matches only the
F75's USB IDs, so no other keyboard is exposed:

```sh
sudo install -m 644 packaging/70-aula-f75.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=hidraw
sudo udevadm trigger --subsystem-match=input
```

Reinstall the rule the same way after updating it, then replug
the dongle (or reboot) so the input nodes pick up the new ACL.
Without it, `aula-input` fails with a permission error naming
this file.

## Build

```sh
cargo test --workspace
```

## Run the app

Aula Studio is the Rune desktop app in [`app/`](app/) (package `aula-studio`):

```sh
cargo run -p aula-studio
```

On Linux it needs the runtime libraries Rune loads at startup
(`libxkbcommon`, `libwayland-client`; see Rune's Linux notes). The Lighting
screen draws the F75 from its real layout, lit by the running effect. It
streams the effect to the keyboard when the receiver is plugged in and
previews it locally when it is not. Pick an effect from the gallery and
tune it in the inspector on the right.

![Aula Studio Lighting screen: the F75 lit by a rainbow wave, the effect gallery, and the effect inspector](docs/images/studio.png)

Rune apps render headlessly too, which is how the screenshot above was
made and checked:

```sh
cargo run -p aula-studio -- --snap docs/images/studio.png --at 2 --scene rainbow
cargo run -p aula-studio -- --tree tree.json --at 2
cargo run -p aula-studio -- --snap static.png --scene static
```
