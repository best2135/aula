# AULA F75 physical layout (ANSI)

Typed data: `F75_ANSI` in `crates/aula-proto/src/layout.rs`. Positions are
in key units (`1u` = one standard key pitch), origin top-left. Cluster
gaps are empty space. The board is `16.25u` wide and `6.25u` high,
including gaps, the `0.25u` step between the F-row and the number row,
and the knob.

Key count: **80 keys, plus one knob** (`inferred` from the sources
below; see the disagreement note).

## Drawing

```
[Esc]     [F1][F2][F3][F4] [F5][F6][F7][F8] [F9][F10][F11][F12]   (knob)
[`~][1][2][3][4][5][6][7][8][9][0][-][=][Backspace  ][Delete]
[Tab  ][Q][W][E][R][T][Y][U][I][O][P][{][}][|\   ][PgUp]
[Caps   ][A][S][D][F][G][H][J][K][L][;][:][Enter     ][PgDn]
[Shift   ][Z][X][C][V][B][N][M][,][.][?][Shift  ][Up][End]
[Ctrl][Win][Alt][Space        ][Fn][Ctrl]   [Left][Down][Right]
```

Rows, top to bottom:

- F-row: Esc, F1-F12 in groups of four separated by `0.25u`, knob in the
  top-right corner over the right-hand column. No key between F12 and
  the knob.
- Number row: Grave to Equal, 2u Backspace, then (after a `0.25u` gap)
  the Delete key.
- Q row: 1.5u Tab, Q-P, `[`, `]`, 1.5u Backslash, then PageUp.
- A row: 1.75u Caps Lock, A-L, `;`, `'`, 2.25u Enter, then PageDown.
- Shift row: 2.25u left Shift, Z-M, `,`, `.`, `/`, 1.75u right Shift,
  then Up Arrow and End side by side.
- Bottom row: 1.25u Ctrl, Win, Alt, 6.25u Space, Fn, Ctrl, then —
  after a `0.75u` gap — Left, Down, Right arrows. **There is no Right
  Alt key**: Fn sits where Right Alt would be on a standard board.

The right-hand column is Delete, PageUp, PageDown, End, Right Arrow.
Up Arrow sits over Down Arrow, left of End.

## HID usages

Each key carries its USB HID usage ID, keyboard page `0x07` (Space is
`0x2C`, as seen in the `0x88` per-key color capture in
`docs/protocol/wireless.md`). Modifiers carry `0xE0`-`0xE5`.

Fn has no usage on that page — it is a firmware layer key — so its
usage is `0` and `Key::is_addressable()` returns `false` for it. It
still has an LED, but no usage names it in a per-key color packet.
Whether the keyboard accepts modifier usages (`0xE0`-`0xE5`) in those
packets is unconfirmed (see open questions).

## Sources and disagreement

- AULA's official F75 product page: "80-key streamlined layout", with
  photos showing Delete/PgUp/PgDn/End in the right column, no Right
  Alt (Fn after the spacebar), Up left of End, and the knob top-right.
  https://aulastar.com/mechanical-keyboard/176.html
- AULA Gear's F75 product spec: "Number of Keys: 80 Keys".
  https://aulagear.com/products/aula-f75
- An unofficial F75 web configurator's key-position table: 80 named
  keys whose measured pixel positions and widths this layout
  normalizes into key units (cluster gaps and knob diameter are
  rounded to clean `0.25u` steps, so coordinates are approximate).
  https://github.com/TrueIG/AULA-F75-configurator/blob/main/src/layout.js
- The ISO-FR F75 manual summary: "80 Keys + 1 Knob (ANSI);
  81 Keys + 1 Knob (ISO)".
  https://manuals.plus/uk/ae/3256810076243019

Disagreement, resolved as follows:

- Some retail listings call the F75 an "81-key" keyboard. That count
  appears to include the knob, or to describe the ISO variant. The
  official page, the spec sheet above, and the manual summary agree
  on 80 keys for ANSI, so this layout uses 80.
- Another F75 configurator lists Delete in the F-row, a Print Screen
  key where End is, and a Right Alt key before Fn (81 keys). That
  contradicts AULA's own product photos, which show the layout drawn
  above, so it was not followed.
  https://github.com/not-ayan/openaula/blob/main/src/types/hid.ts

## ISO variants (not modeled)

ISO-DE/ES/FR versions have 81 keys plus the knob. The extra key is the
usual ISO one, with a wider Enter and a narrower left Shift; the exact
positions and legends per language variant were not verified, so only
the ANSI layout is modeled here.

## Open questions

- Which LED index each key has on the wired protocol is unknown; the
  wireless per-key packet addresses keys by HID usage instead.
- Whether modifier usages and the Fn position are accepted by the
  wireless per-key lighting command (`0x88`, captured on the F99, not
  yet confirmed on an F75).
- Exact cluster gaps and the knob diameter: normalized from photos,
  not measured on a real unit.
- The knob's protocol identity (volume/media codes, press behavior)
  and its LED, if any.
- Exact ISO key positions and shapes.
