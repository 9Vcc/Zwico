//! 日志面板：分级着色、自动吸底、右键菜单、可折叠。

use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, MouseButton, ScrollHandle, div, px, relative};

use logic::ops::LogLevel;
use state::app::AppState;
use ui::icons;
use ui::metrics::{FONT_MONO, FONT_UI};
use ui::tooltip::{self, Tip};
use ui::{ActiveTheme as _, Button};

use crate::eid;

/// 整块日志面板
pub fn render(
    app: &Entity<AppState>,
    scroll: &ScrollHandle,
    viewport_height: f32,
    cx: &App,
) -> AnyElement {
    let theme = *cx.theme();
    let state = app.read(cx);
    let collapsed = state.config.log_collapsed;
    let log_height = state.config.log_height;
    let log_len = state.log.len();

    // ---------- 头部 ----------
    let toggle = {
        let app_toggle = app.clone();
        tooltip::attach(
            div()
                .id("log-toggle")
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(5.0))
                .py(px(3.0))
                .rounded(px(5.0))
                .text_color(theme.text_dim)
                .cursor_pointer()
                .hover(move |style| style.bg(theme.bg_hover).text_color(theme.text))
                .on_click(move |_, _, cx| {
                    app_toggle.update(cx, |app, cx| app.toggle_log_collapsed(cx));
                })
                .child(
                    gpui::svg()
                        .path(if collapsed {
                            icons::CHEVRON_RIGHT
                        } else {
                            icons::CHEVRON_DOWN
                        })
                        .size(px(13.0))
                        .flex_none()
                        .text_color(theme.text_dim),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(relative(1.33))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(i18n::t("log.title")),
                ),
            Tip::text(if collapsed {
                i18n::t("log.expand")
            } else {
                i18n::t("log.collapse")
            }),
        )
    };

    let copy_button = {
        let app_copy = app.clone();
        Button::new("log-copy", i18n::t("log.copy"))
            .mini()
            .icon(icons::COPY)
            .icon_size(12.0)
            .tooltip(Tip::text(i18n::t("log.copy.tip")))
            .on_click(move |_, _, cx| {
                app_copy.update(cx, |app, cx| app.copy_logs(cx));
            })
    };
    let clear_button = {
        let app_clear = app.clone();
        Button::new("log-clear", i18n::t("log.clear"))
            .mini()
            .icon(icons::TRASH)
            .icon_size(12.0)
            .tooltip(Tip::text(i18n::t("log.clear.tip")))
            .on_click(move |_, _, cx| {
                app_clear.update(cx, |app, cx| {
                    app.clear_logs();
                    cx.notify();
                });
            })
    };

    let head = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(5.0))
        .when(!collapsed, |head| {
            head.border_b_1().border_color(theme.stroke)
        })
        .child(toggle)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .line_height(relative(1.33))
                        .text_color(theme.text_weak)
                        .child(i18n::tf("log.count", &[log_len.to_string()])),
                )
                .child(copy_button)
                .child(clear_button),
        );

    let mut panel = div()
        .flex()
        .flex_col()
        .flex_none()
        .bg(theme.bg_elevated)
        .border_t_1()
        .border_color(theme.stroke)
        .font_family(FONT_UI)
        .when(collapsed, |panel| panel)
        .when(!collapsed, |panel| {
            panel
                .h(px(log_height))
                .max_h(px(viewport_height * 0.62))
        })
        .child(head);

    // ---------- 内容 ----------
    if !collapsed {
        let mut body = div()
            .id("log-body")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .on_scroll(|_, _, cx| cx.refresh_windows())
            .px(px(12.0))
            .pt(px(6.0))
            .pb(px(10.0))
            .font_family(FONT_MONO)
            .text_size(px(11.5))
            .line_height(relative(1.8));

        if state.log.is_empty() {
            body = body.child(
                div()
                    .px(px(2.0))
                    .rounded(px(3.0))
                    .text_color(theme.text_weak)
                    .child(i18n::t("log.empty")),
            );
        } else {
            let line_tip = Tip::text(i18n::t("log.line.tip"));
            for (index, line) in state.log.iter().enumerate() {
                let color = match line.level {
                    LogLevel::Info => theme.text_dim,
                    LogLevel::Warn => theme.warn,
                    LogLevel::Error => theme.danger,
                };
                let text = i18n::render(&line.key, &line.params);
                let app_line = app.clone();
                let element = div()
                    .id(eid(format!("log-line-{index}")))
                    .px(px(2.0))
                    .rounded(px(3.0))
                    .text_color(color)
                    .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                        let x = event.position.x.as_f32();
                        let y = event.position.y.as_f32();
                        app_line.update(cx, |app, cx| app.open_log_menu(index, x, y, cx));
                    })
                    .child(text);
                body = body.child(tooltip::attach(element, line_tip.clone()));
            }
        }
        panel = panel.child(
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(body)
                .child(ui::scrollbar::overlay(scroll, theme.stroke_strong)),
        );
    }

    panel.into_any_element()
}
