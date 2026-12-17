//! 自定义标题栏：品牌区（拖拽 / 双击最大化）+ 通道下拉 + 主题 + 设置 + 窗口按钮。

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Entity, FontWeight, Window, WindowControlArea, canvas, div, px, relative,
    svg,
};

use state::app::{AppState, AppView, SelectKind};
use ui::icons;
use ui::metrics::{FONT_UI, RADIUS_SM};
use ui::tooltip::Tip;
use ui::{ActiveTheme as _, Button, Spinner, Theme};

/// 通道下拉按钮（标题栏右侧第一个控件）
pub fn channel_select(app: &Entity<AppState>, cx: &App) -> AnyElement {
    let state = app.read(cx);
    let t = *cx.theme();
    let busy = state.busy;
    let open = state.open_select == Some(SelectKind::Channel);
    let fg = if busy { t.disabled_fg } else { t.text };
    let bg = if busy { t.disabled_bg } else { t.bg_input };
    let label = i18n::t(&format!("channel.{}", state.channel.as_key()));
    let bounds_rc = state.channel_select_bounds.clone();

    let button = div()
        .id("channel-select")
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(t.stroke_strong)
        .bg(bg)
        .text_color(fg)
        .font_family(FONT_UI)
        .text_size(px(12.0))
        .line_height(relative(1.33))
        .whitespace_nowrap()
        .when(!busy, |el| {
            el.cursor_pointer()
                .hover(|style| style.bg(t.bg_hover).border_color(t.text_weak))
        })
        .child(label)
        .child(
            svg()
                .path(if open {
                    icons::CHEVRON_DOWN
                } else {
                    icons::CHEVRON_RIGHT
                })
                .size(px(12.0))
                .flex_none()
                .text_color(fg),
        )
        .when(!busy, |el| {
            let app = app.clone();
            el.on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.toggle_select(SelectKind::Channel, cx));
            })
        });
    let button = ui::tooltip::attach(button, Tip::text(i18n::t("titlebar.channel")));

    div()
        .relative()
        .child(button)
        .child(
            canvas(
                move |bounds, _, _| {
                    *bounds_rc.borrow_mut() = Some(bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .into_any_element()
}

/// 整条标题栏
pub fn render(app: &Entity<AppState>, narrow: bool, cx: &App) -> AnyElement {
    let state = app.read(cx);
    let t = *cx.theme();
    let busy = state.busy;
    let version = paths::version();

    // 左侧品牌区（整块为窗口拖拽区：系统 HTCAPTION 处理拖动；窗口已移除最大化样式，双击不会最大化）
    let brand = div()
        .id("titlebar-drag")
        .window_control_area(WindowControlArea::Drag)
        .flex()
        .items_center()
        .gap(px(9.0))
        .flex_1()
        .min_w_0()
        .px(px(6.0))
        .py(px(4.0))
        .rounded(px(RADIUS_SM))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .w(px(28.0))
                .h(px(28.0))
                .rounded(px(9.0))
                .bg(t.accent)
                .text_color(t.white)
                .font_family(FONT_UI)
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Z"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(relative(1.33))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text)
                        .whitespace_nowrap()
                        .child(i18n::t("app.title")),
                )
                .when(!narrow, |text| {
                    text.child(
                        div()
                            .mt(px(1.0))
                            .text_size(px(11.0))
                            .line_height(relative(1.33))
                            .text_color(t.text_weak)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(i18n::tf("app.subtitle", &[version.to_string()])),
                    )
                }),
        )
        .when(busy, |brand| {
            brand.child(ui::tooltip::attach(
                div()
                    .id("busy-chip")
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .flex_none()
                    .px(px(9.0))
                    .py(px(4.0))
                    .rounded_full()
                    .bg(t.accent_soft)
                    .text_color(t.accent)
                    .text_size(px(11.5))
                    .line_height(relative(1.33))
                    .whitespace_nowrap()
                    .child(Spinner::new("titlebar-spinner").size(px(12.0)).color(t.accent))
                    .child(i18n::t("titlebar.busy")),
                Tip::text(i18n::t("titlebar.busy.tip")),
            ))
        });

    // 右侧工具区
    let theme_tip = if t.kind == ui::ThemeKind::Dark {
        i18n::t("titlebar.theme.toLight")
    } else {
        i18n::t("titlebar.theme.toDark")
    };
    let theme_button = {
        let app = app.clone();
        Button::icon_only("theme-toggle", icons::PALETTE)
            .tooltip(Tip::text(theme_tip))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.toggle_theme(cx));
            })
    };
    let settings_tip = if state.view == AppView::Settings {
        i18n::t("titlebar.settings.back")
    } else {
        i18n::t("titlebar.settings.open")
    };
    let settings_button = {
        let app = app.clone();
        let mut button =
            Button::icon_only("settings-toggle", icons::GEAR).tooltip(Tip::text(settings_tip));
        if state.view == AppView::Settings {
            button = button.on();
        }
        button.on_click(move |_, _, cx| {
            app.update(cx, |app, cx| {
                let next = if app.view == AppView::Settings {
                    AppView::Main
                } else {
                    AppView::Settings
                };
                app.set_view(next, cx);
            });
        })
    };

    let minimize = win_button(
        "win-minimize",
        icons::MINIMIZE,
        14.0,
        i18n::t("win.minimize"),
        &t,
        |window, _| window.minimize_window(),
    );
    let close = win_button(
        "win-close",
        icons::CLOSE,
        14.0,
        i18n::t("win.close"),
        &t,
        |window, cx| state::window::hide_to_tray(window, cx),
    );

    let tools = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .flex_none()
        .child(channel_select(app, cx))
        .child(theme_button)
        .child(settings_button)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .ml(px(2.0))
                .child(minimize)
                .child(close),
        );

    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .flex_none()
        .pt(px(5.0))
        .pb(px(5.0))
        .pl(px(12.0))
        .pr(px(6.0))
        .bg(t.bg_elevated)
        .border_b_1()
        .border_color(t.stroke)
        .child(brand)
        .child(tools)
        .into_any_element()
}

/// 自绘窗口按钮（32×26；关闭按钮悬停为危险色）
fn win_button(
    id: &'static str,
    icon: &'static str,
    icon_size: f32,
    tip: String,
    t: &Theme,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let is_close = id == "win-close";
    let element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(32.0))
        .h(px(26.0))
        .rounded(px(6.0))
        .text_color(t.text_dim)
        .cursor_pointer()
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(
            svg()
                .path(icon)
                .size(px(icon_size))
                .flex_none()
                .text_color(t.text_dim),
        );
    let (hover_bg, hover_fg) = if is_close {
        (t.danger, t.white)
    } else {
        (t.bg_hover, t.text)
    };
    let element = element
        .hover(move |style| style.bg(hover_bg).text_color(hover_fg))
        // 悬停时图标颜色跟随按钮文字色：GPUI 的 svg 用元素自身 text_color 着色，
        // 这里让图标色与悬停态一致需要在 hover 里改 svg；改为父级 hover 透传不易，
        // 因此为图标单独包一层占位（见下）。
        ;
    let _ = hover_fg;
    ui::tooltip::attach(element, Tip::text(tip)).into_any_element()
}
