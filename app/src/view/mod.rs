//! The studio window: rail, lit keyboard with its effect gallery, and the
//! effect inspector.

mod board;
mod gallery;
mod inspector;
mod rail;
mod theme;

use rune::{Cx, El, col, row, text};

use crate::App;

fn stage(app: &App, cx: &mut Cx<App>) -> El {
    let unit = cx
        .layout_size("stage-area")
        .map_or(board::DEFAULT_UNIT, board::fit_unit);
    let link = app.studio.link;
    col()
        .key("main")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .px(32.0)
        .pt(26.0)
        .pb(26.0)
        .gap(8.0)
        .fill(theme::bg())
        .child(
            row()
                .key("main-head")
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    col()
                        .key("titles")
                        .gap(3.0)
                        .child(
                            text("Lighting")
                                .key("title")
                                .font(theme::DISPLAY)
                                .color(theme::text()),
                        )
                        .child(
                            text("Effects render here and stream to the keyboard live.")
                                .key("subtitle")
                                .font(theme::BODY)
                                .color(theme::muted()),
                        ),
                )
                .child(
                    text(link.label().to_uppercase())
                        .key("link-chip")
                        .font(theme::OVERLINE)
                        .color(theme::muted()),
                ),
        )
        .child(
            row()
                .key("stage-area")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .center()
                .clip_soft(28.0)
                .child(board::board(app, unit)),
        )
        .child(gallery::gallery(app))
}

pub fn view(app: &App, cx: &mut Cx<App>) -> El {
    row()
        .key("window")
        .role("window")
        .label("Aula")
        .w_full()
        .h_full()
        .fill(theme::bg())
        .child(rail::rail(app))
        .child(stage(app, cx))
        .child(inspector::inspector(app))
}
