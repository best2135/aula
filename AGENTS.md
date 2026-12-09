# Aula

Linux configurator for the AULA F75 keyboard, in Rust. The UI is built on Rune (github.com/anomalyco/rune), pinned to a `dev` rev.

## Layout

- `crates/aula-proto`: the wire protocol. Packet framing, checksums, commands, typed models. No I/O, no allocation in hot paths beyond what a message needs. Every byte layout here has a test built from a real capture.
- `crates/aula-hid`: Linux transport. Finds the keyboard through sysfs `hidraw` nodes by VID, PID and HID usage page, and sends and receives `aula-proto` packets.
- `crates/aula-cli`: the `aula` command for probing and scripting the keyboard.
- `crates/aula-input`: reads F75 key presses from its evdev nodes (matched by parent USB VID/PID in sysfs) and reports them as HID usage IDs. Read-only, never grabs the device, and never opens another keyboard's nodes.
- `crates/aula-audio`: captures the default sink's monitor (through pipewire-pulse) and reports 16 smoothed frequency bands for lighting effects that react to output audio. Pure analysis (`Spectrum`) is separate from capture (`AudioSource`).
- `app/` (`aula-studio`): the Rune desktop app. Views in `app/src/view/`, one explicit `step(state, event)` in `app/src/state.rs`. Render headlessly with `cargo run -p aula-studio -- --snap <png>` to check a change.
- `crates/aula-engine`: the runtime loop. Renders `aula-fx` effects, plans `0x88` packets with `aula-proto`'s planner and streams them over `aula-hid`, feeding key presses (`aula-input`) and audio bands (`aula-audio`) into the effect each tick. One loop thread behind a pure `step` state machine; `EngineHandle` is the UI-facing API.
- `docs/protocol/`: the protocol spec. One file per transport or feature. Each claim carries its evidence label: `confirmed` (seen on a real F75), `capture` (seen in a USB capture of the OEM software), `decompiled` (read from the OEM software) or `inferred`.
- `research/`: notes behind decisions, reverse-engineering logs, tool scripts. Raw captures live in `research/captures/` with a README per capture saying what was clicked.
- `tools/`: scripts that do or prove a step (capture decoders, packet diffing).

Layering: `aula-proto` and `aula-input` depend on nothing in this repo. `aula-hid` depends on `aula-proto`. `aula-cli` and `app` depend on both.
Layering: `aula-proto` depends on nothing in this repo. `aula-hid` depends on `aula-proto`. `aula-cli` and `app` depend on both. `aula-audio` depends on nothing in this repo.

## Devices

- 2.4G dongle: USB `3554:fa09`. Interface 1, usage page `0xFF02`, report `0x13`, 20-byte packets with an 8-bit sum checksum.
- Wired: USB `258a:010c` (Sinowealth), interface 1, usage page `0xFF00`, feature report `0x06`, 520 bytes. Unconfirmed on the F75.
- Model IDs: `0xCD` F75, `0xA4` F99.
- `packaging/70-aula-f75.rules` gives the logged-in user access to both hidraw nodes.

## Commands

- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo fmt --all --check`

## Checks

- `scripts/check-local.sh` is the full local gate: `cargo fmt --all --check`, clippy with warnings denied, the test suite, `scripts/file-size.sh`, `scripts/folder-shape.sh` and `scripts/check-private.sh`, in that order, stopping at the first failure. `--fast` skips the tests; `--all` makes the hygiene scan cover the whole tree instead of only staged changes. CI runs `scripts/check-local.sh --all`.
- `scripts/install-hooks.sh` installs the `pre-commit` hook (hygiene scan plus format check) and the `commit-msg` hook (`scripts/check-commit-msg.sh`) into this checkout's `.git/hooks`. Run it once per checkout.
- `scripts/file-size.sh` enforces the 800/1,500 non-test line limits and the 1,000-line test-file limit below; `scripts/folder-shape.sh` enforces the `x.rs` beside two or more `x_*.rs` rule.
- `scripts/check-private.sh` scans staged changes, or the whole tree with `--all`, for the private-data leaks listed under "This repo may become public" below, and fails on OEM-binary-looking staged files or files over 5 MB.
- `scripts/check-commit-msg.sh <file>` validates a commit message against the format below.
- Cargo aliases: `cargo lint` (clippy with warnings denied) and `cargo check-all` (the test suite). See `.cargo/config.toml`.

## Changes

- Work on `master`. It is fast-forward-only: never force-push or rewrite it.
- Commit messages follow Conventional Commits, as Rune does: `type(scope): subject` in the imperative, under 72 characters. Types: `feat`, `fix`, `perf`, `refactor`, `test`, `docs`, `build`, `chore`, `research`. Scope is the crate or area (`proto`, `hid`, `cli`, `app`, `protocol`, `re`). The body is a bullet list of what changed and why, wrapped at 72.
- One logical change per commit. A commit builds and passes tests on its own.
- Keep Rust files under 800 non-test lines; 1,500 is a hard cap.
- Keep folders shaped by capability: `x.rs` beside two or more `x_*.rs` means move them into `x/`.
- Put tests in a sibling `*_tests.rs` (wired with `#[cfg(test)] #[path = "x_tests.rs"] mod tests;`), and keep any test file under 1,000 lines.
- In `lib.rs`, keep `mod` and `pub use` lists one item per line, sorted.

## State

- Behaviour with modes or phases (connection, handshake, multi-packet transfers, retries, effect playback) is an explicit state machine: one `enum State` whose variants carry only the data valid in them, and one `fn step(state, event) -> effects` that returns effects instead of performing them. No clusters of booleans and `Option`s whose combinations encode the mode.
- Parse device bytes once at the boundary (`Packet::parse`) into typed values. Code past the boundary trusts the types.

## Protocol work

- Never send a write command whose meaning is unknown to a real keyboard. Reads (model ID) are safe. Writes must be ones the OEM software was seen sending, with the same framing.
- Never flash firmware or send anything resembling a bootloader or firmware-update command.
- A new protocol fact lands as three things together: the doc line in `docs/protocol/`, the encoder or parser in `aula-proto`, and a test built from captured bytes.

## This repo may become public

Before committing, run `git diff --cached | rg -n '/home/|/tmp/|\.ts\.net'` and keep these out:

- secrets, tokens, passwords;
- home folder and temp paths, machine names. Write repo-relative paths;
- session IDs, chat links, agent handoff notes;
- OEM binaries and decompiled OEM source. Commit the facts learned, the offsets and the scripts that extract them, not the vendor's code.
