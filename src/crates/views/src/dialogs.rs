//! 确认对话框与 SVG 转 ICO 对话框（`position: fixed` 遮罩 + 居中卡片）。

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, MouseButton, RenderImage, div, img, px,
    relative, svg,
};
use std::sync::Arc;

use state::app::{AppState, DialogKind, SvgIcoState};
use ui::icons;
use ui::metrics::{FONT_MONO, RADIUS_DIALOG, RADIUS_SM};
use ui::tooltip::{self, Tip};
use ui::{ActiveTheme as _, Button, Theme};

use crate::eid;

/// 渲染当前打开的对话框（确认框 / SVG 转 ICO）
pub fn render(app: &Entity<AppState>, cx: &App) -> Vec<AnyElement> {
    let mut layers = Vec::new();
    let theme = *cx.theme();
    let state = app.read(cx);
    if let Some(kind) = state.dialog {
        layers.push(render_confirm(app, kind, &theme));
    }
    if state.svg_ico.open {
        let svg = state.svg_ico.clone();
        let preview = state.svg_preview.clone();
        layers.push(render_svg_ico(app, &theme, &svg, preview));
    }
    layers
}

/// 遮罩层（点击遮罩关闭）
fn overlay(
    id: &'static str,
    theme: &Theme,
    app: Entity<AppState>,
    close: impl Fn(&mut AppState, &mut Context<AppState>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .occlude()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(20.0))
        .bg(theme.overlay)
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            app.update(cx, |app, cx| close(app, cx));
        })
}

/// 对话框卡片容器（阻止点击穿透到遮罩）
fn dialog_box(width: f32, theme: &Theme, child: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .w(px(width))
        .max_w(relative(1.0))
        .p(px(18.0))
        .rounded(px(RADIUS_DIALOG))
        .bg(theme.bg_panel)
        .border_1()
        .border_color(theme.stroke_strong)
        .shadow(theme.pop_shadow())
        .text_size(px(13.0))
        .line_height(relative(1.33))
        .text_color(theme.text)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(child)
        .into_any_element()
}

fn dialog_header(theme: &Theme, icon: Option<&'static str>, accent: bool, title: String) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .when_some(icon, |head, path| {
            head.child(
                svg()
                    .path(path)
                    .size(px(16.0))
                    .flex_none()
                    .text_color(if accent { theme.accent } else { theme.danger }),
            )
        })
        .child(
            div()
                .text_size(px(14.0))
                .line_height(relative(1.33))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(title),
        )
}

fn dialog_message(theme: &Theme, message: String) -> impl IntoElement {
    div()
        .mt(px(10.0))
        .mb(px(16.0))
        .text_size(px(12.5))
        .line_height(relative(1.7))
        .text_color(theme.text_dim)
        .child(message)
}

fn dialog_buttons(buttons: Vec<AnyElement>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.0))
        .children(buttons)
}

// ---------- 确认对话框 ----------

fn render_confirm(app: &Entity<AppState>, kind: DialogKind, theme: &Theme) -> AnyElement {
    let (title_key, message_key, confirm_key, danger) = match kind {
        DialogKind::Remove => (
            "dialog.remove.title",
            "dialog.remove.message",
            "dialog.remove.confirm",
            true,
        ),
        DialogKind::Refresh => (
            "dialog.refresh.title",
            "dialog.refresh.message",
            "dialog.refresh.confirm",
            false,
        ),
        DialogKind::Undo => (
            "dialog.undo.title",
            "dialog.undo.message",
            "dialog.undo.confirm",
            false,
        ),
    };

    let cancel = {
        let app = app.clone();
        Button::new("confirm-cancel", i18n::t("dialog.cancel"))
            .dialog()
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.set_dialog(None, cx));
            })
    };
    let confirm = {
        let app = app.clone();
        let mut button = Button::new("confirm-ok", i18n::t(confirm_key)).dialog();
        button = if danger {
            button.danger_solid()
        } else {
            button.primary()
        };
        button.on_click(move |_, _, cx| {
            app.update(cx, |app, cx| app.confirm_dialog(cx));
        })
    };

    let content = div()
        .flex()
        .flex_col()
        .child(dialog_header(
            theme,
            danger.then_some(icons::ALERT),
            false,
            i18n::t(title_key),
        ))
        .child(dialog_message(theme, i18n::t(message_key)))
        .child(dialog_buttons(vec![
            cancel.into_any_element(),
            confirm.into_any_element(),
        ]));

    overlay("confirm-overlay", theme, app.clone(), |app, cx| {
        app.set_dialog(None, cx)
    })
    .child(dialog_box(430.0, theme, content))
    .into_any_element()
}

// ---------- SVG 转 ICO 对话框 ----------

fn render_svg_ico(
    app: &Entity<AppState>,
    theme: &Theme,
    svg_state: &SvgIcoState,
    preview: Option<Arc<RenderImage>>,
) -> AnyElement {
    let has_file = !svg_state.svg_text.trim().is_empty();
    let has_bytes = svg_state.bytes.is_some();

    // 预览区
    let preview_box = div()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .w(px(132.0))
        .h(px(132.0))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(theme.stroke)
        .bg(theme.bg_input)
        .overflow_hidden()
        .when_some(preview, |el, image| el.child(img(image)))
        .when(!has_file, |el| {
            el.child(
                div()
                    .text_size(px(11.0))
                    .line_height(relative(1.33))
                    .text_color(theme.text_weak)
                    .child(i18n::t("svg.noFile")),
            )
        });

    let pick_button = {
        let app = app.clone();
        Button::new("svg-pick", i18n::t("svg.pick"))
            .mini()
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.pick_svg(cx));
            })
    };

    let file_label = if svg_state.svg_path.is_empty() {
        None
    } else {
        let name = logic::icon_info::base_name(&svg_state.svg_path);
        Some(tooltip::attach(
            div()
                .id("svg-file-name")
                .flex_none()
                .font_family(FONT_MONO)
                .text_size(px(11.0))
                .line_height(relative(1.33))
                .text_color(theme.text_dim)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .max_w(px(220.0))
                .child(name),
            Tip::text(svg_state.svg_path.clone()),
        ))
    };

    let mut size_grid = div().flex().flex_wrap().gap(px(6.0));
    for size in logic::svg_ico::ICO_SIZES {
        let on = svg_state.sizes.contains(&size);
        let app_size = app.clone();
        let chip = div()
            .id(eid(format!("size-chip-{size}")))
            .flex()
            .items_center()
            .gap(px(4.0))
            .px(px(9.0))
            .py(px(3.0))
            .rounded_full()
            .border_1()
            .border_color(if on { theme.accent } else { theme.stroke_strong })
            .bg(if on { theme.accent_soft } else { theme.bg_input })
            .text_size(px(11.5))
            .line_height(relative(1.33))
            .text_color(if on { theme.text } else { theme.text_dim })
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                app_size.update(cx, |app, cx| app.toggle_ico_size(size, cx));
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .w(px(13.0))
                    .h(px(13.0))
                    .rounded(px(3.0))
                    .border_1()
                    .border_color(if on { theme.accent } else { theme.stroke_strong })
                    .bg(if on { theme.accent } else { gpui::rgba(0x00000000) })
                    .when(on, |box_el| {
                        box_el.child(
                            svg()
                                .path(icons::CHECK)
                                .size(px(10.0))
                                .text_color(theme.white),
                        )
                    }),
            )
            .child(size.to_string());
        let chip = tooltip::attach(chip, Tip::text(i18n::tf("svg.size.tip", &[size.to_string()])));
        size_grid = size_grid.child(chip);
    }

    let side = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .flex_1()
        .min_w_0()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(pick_button)
                .when_some(file_label, |row, label| row.child(label)),
        )
        .child(
            div()
                .text_size(px(11.5))
                .line_height(relative(1.33))
                .text_color(theme.text_dim)
                .child(i18n::t("svg.sizes")),
        )
        .child(size_grid);

    let cancel = {
        let app = app.clone();
        Button::new("svg-cancel", i18n::t("dialog.cancel"))
            .dialog()
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.set_svg_ico_open(false, cx));
            })
    };
    let convert_disabled = svg_state.converting || svg_state.sizes.is_empty() || !has_file;
    let convert = {
        let app = app.clone();
        Button::new("svg-convert", i18n::t("svg.convert"))
            .dialog()
            .spinner(svg_state.converting)
            .disabled(convert_disabled)
            .tooltip(Tip::text(i18n::t("svg.convert.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.convert_svg(cx));
            })
    };
    let save = {
        let app = app.clone();
        Button::new("svg-save", i18n::t("svg.save"))
            .primary()
            .dialog()
            .icon(icons::DOWNLOAD)
            .icon_size(13.0)
            .disabled(!has_bytes)
            .tooltip(Tip::text(if has_bytes {
                i18n::t("svg.save.tip")
            } else {
                i18n::t("svg.save.needConvert")
            }))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.save_ico(cx));
            })
    };

    let content = div()
        .flex()
        .flex_col()
        .child(dialog_header(
            theme,
            Some(icons::SHAPES),
            true,
            i18n::t("svg.title"),
        ))
        .child(dialog_message(theme, i18n::t("svg.desc")))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(14.0))
                .mb(px(12.0))
                .child(preview_box)
                .child(side),
        )
        .when(!svg_state.error.is_empty(), |el| {
            el.child(
                div()
                    .mb(px(10.0))
                    .text_size(px(11.5))
                    .line_height(relative(1.33))
                    .text_color(theme.danger)
                    .child(svg_state.error.clone()),
            )
        })
        .when(!svg_state.message.is_empty(), |el| {
            el.child(
                div()
                    .mb(px(10.0))
                    .text_size(px(11.5))
                    .line_height(relative(1.33))
                    .text_color(theme.ok)
                    .child(svg_state.message.clone()),
            )
        })
        .child(dialog_buttons(vec![
            cancel.into_any_element(),
            convert.into_any_element(),
            save.into_any_element(),
        ]));

    overlay("svg-overlay", theme, app.clone(), |app, cx| {
        app.set_svg_ico_open(false, cx)
    })
    .child(dialog_box(580.0, theme, content))
    .into_any_element()
}
