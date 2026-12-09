//! The first screen: sidebar, keyboard stage, and control panel.

pub mod keyboard;
pub mod panel;
pub mod sidebar;

use rune::tok::{Theme, type_};
use rune::{Cx, El, col, el, row, text};

use crate::state::Studio;

pub fn view(s: &Studio, _cx: &mut Cx<Studio>) -> El {
    let t = rune::tok::theme(true);
    let body = row()
        .key("body")
        .w_full()
        .h_full()
        .child(sidebar::sidebar(s, t))
        .child(main_stage(s, t))
        .child(panel::panel(s, t));

    col()
        .key("window")
        .role("window")
        .label("Aula")
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(body)
}

fn main_stage(s: &Studio, t: Theme) -> El {
    let mut notes = row().key("notes").w_full().gap(12.0);
    for (title, body) in [
        (
            "Rainbow wave",
            "A hue wave sweeps the keycaps. Pick Solid color to stop it.",
        ),
        (
            "Solid color",
            "Every key takes the accent color chosen on the right.",
        ),
        (
            "Not connected",
            "Edits stay a preview until an F75 is plugged in.",
        ),
    ] {
        notes = notes.child(
            col()
                .key(format!("note-{}", title.to_lowercase().replace(' ', "-")))
                .grow(1.0)
                .padding(12.0)
                .gap(4.0)
                .radius(12.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .child(
                    text(title)
                        .key("note-title")
                        .font(type_::LABEL)
                        .color(t.text),
                )
                .child(
                    text(body)
                        .key("note-body")
                        .w_full()
                        .wrap()
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        );
    }

    col()
        .key("main")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .px(24.0)
        .pt(20.0)
        .pb(16.0)
        .gap(16.0)
        .child(
            col()
                .key("main-head")
                .gap(2.0)
                .child(
                    text("Lighting")
                        .key("main-title")
                        .font(type_::TITLE)
                        .color(t.text),
                )
                .child(
                    text("Preview the F75 backlight on a placeholder keyboard.")
                        .key("main-sub")
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        )
        .child(keyboard::keyboard(s, t))
        .child(notes)
        .child(el().key("main-spacer").grow(1.0))
}
