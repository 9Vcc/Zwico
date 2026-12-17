//! 顶层浮层：浮层提示条（Toast）、右键菜单、自绘下拉菜单。

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, MouseButton, SharedString, div, px, relative,
};

use state::app::{AppState, CHANNELS, LANG_KEYS, LANGS, MenuItem, SelectKind};
use ui::tooltip::{self, Tip};
use ui::{ActiveTheme as _, ToastItem};

/// 浮层提示条栈（右上角，宽 min(340, vw-32)）
pub fn render_toasts(app: &Entity<AppState>, vw: f32, cx: &App) -> Vec<AnyElement> {
    let state = app.read(cx);
    if state.toasts.is_empty() {
        return Vec::new();
    }
    let width = 340.0f32.min(vw - 32.0);
    let mut stack = div()
        .absolute()
        .top(px(54.0))
        .right(px(16.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .w(px(width));
    for toast in &state.toasts {
        let id = toast.id;
        let tone = toast.tone;
        let text = toast.text.clone();
        let app_dismiss = app.clone();
        let item = div()
            .id(gpui::ElementId::NamedInteger("toast".into(), id))
            .occlude()
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                app_dismiss.update(cx, |app, cx| app.dismiss_toast(id, cx));
            })
            .child(ToastItem::new(tone, text));
        stack = stack.child(tooltip::attach(
            item,
            Tip::text(i18n::t("toast.dismiss")),
        ));
    }
    vec![stack.into_any_element()]
}

/// 右键菜单（含点击外部关闭的透明遮罩）
pub fn render_menu(app: &Entity<AppState>, vw: f32, vh: f32, cx: &App) -> Vec<AnyElement> {
    let state = app.read(cx);
    let Some(menu) = state.menu.clone() else {
        return Vec::new();
    };
    let t = *cx.theme();
    let rows = menu.items.iter().filter(|item| !item.separator).count();
    let separators = menu.items.len() - rows;
    let height = rows as f32 * 30.0 + separators as f32 * 9.0 + 8.0;
    let width = 236.0f32;
    let x = menu.x.max(4.0).min((vw - width - 4.0).max(4.0));
    let y = menu.y.max(4.0).min((vh - height - 4.0).max(4.0));

    let backdrop = {
        let app_close = app.clone();
        div()
            .id("menu-backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h_full()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                app_close.update(cx, |app, cx| app.close_menu(cx));
            })
    };

    let mut box_el = div()
        .id("context-menu")
        .occlude()
        .absolute()
        .top(px(y))
        .left(px(x))
        .w(px(width))
        .p(px(4.0))
        .rounded(px(7.0))
        .border_1()
        .border_color(t.stroke_strong)
        .bg(t.bg_panel)
        .shadow(t.pop_shadow())
        .text_size(px(12.5))
        .line_height(relative(1.33))
        .text_color(t.text);

    for (index, item) in menu.items.iter().enumerate() {
        box_el = box_el.child(render_menu_item(app, index, item, &t));
    }

    vec![backdrop.into_any_element(), box_el.into_any_element()]
}

fn render_menu_item(
    app: &Entity<AppState>,
    index: usize,
    item: &MenuItem,
    t: &ui::Theme,
) -> AnyElement {
    if item.separator {
        return div()
            .h(px(1.0))
            .mx(px(6.0))
            .my(px(4.0))
            .bg(t.stroke)
            .into_any_element();
    }
    let fg = if item.disabled {
        t.disabled_fg
    } else if item.danger {
        t.danger
    } else {
        t.text
    };
    let hover_bg = if item.danger {
        t.danger_soft
    } else {
        t.accent_soft
    };
    let app_click = app.clone();
    let action = item.action.clone();
    let disabled = item.disabled;
    let mut el = div()
        .id(gpui::ElementId::Name(SharedString::from(format!(
            "menu-item-{index}"
        ))))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .w_full()
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(5.0))
        .text_color(fg)
        .text_size(px(12.5))
        .line_height(relative(1.33))
        .child(div().flex_none().child(item.label.clone()))
        .when_some(item.hint.clone(), |el, hint| {
            el.child(
                div()
                    .flex_none()
                    .max_w(px(132.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(ui::metrics::FONT_MONO)
                    .text_size(px(10.5))
                    .line_height(relative(1.33))
                    .text_color(t.text_weak)
                    .child(hint),
            )
        });
    if !disabled {
        el = el
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .on_click(move |_, _, cx| {
                if let Some(action) = action.clone() {
                    app_click.update(cx, |app, cx| app.handle_menu_action(action, cx));
                }
            });
    }
    el.into_any_element()
}

/// 下拉菜单浮层（通道 / 语言）
pub fn render_select(app: &Entity<AppState>, vw: f32, cx: &App) -> Vec<AnyElement> {
    let state = app.read(cx);
    let Some(kind) = state.open_select else {
        return Vec::new();
    };
    let bounds = match kind {
        SelectKind::Channel => *state.channel_select_bounds.borrow(),
        SelectKind::Lang => *state.lang_select_bounds.borrow(),
    };
    let Some(bounds) = bounds else {
        return Vec::new();
    };
    let t = *cx.theme();
    let active = state.select_active;

    let backdrop = {
        let app_close = app.clone();
        div()
            .id("select-backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h_full()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                app_close.update(cx, |app, cx| app.close_select(cx));
            })
    };

    let top = bounds.bottom().as_f32() + 4.0;
    let right = (vw - bounds.right().as_f32()).max(0.0);

    let mut menu = div()
        .id("select-menu")
        .occlude()
        .absolute()
        .top(px(top))
        .right(px(right))
        .min_w(px(180.0))
        .max_w(px(288.0))
        .p(px(4.0))
        .rounded(px(7.0))
        .border_1()
        .border_color(t.stroke_strong)
        .bg(t.bg_panel)
        .shadow(t.pop_shadow());

    match kind {
        SelectKind::Channel => {
            for (index, channel) in CHANNELS.iter().enumerate() {
                let on = *channel == state.channel;
                let label = i18n::t(&format!("channel.{}", channel.as_key()));
                let hint = i18n::t(&format!("channel.{}.hint", channel.as_key()));
                let app_pick = app.clone();
                let channel = *channel;
                menu = menu.child(render_select_option(
                    index,
                    label,
                    Some(hint),
                    on,
                    index == active,
                    &t,
                    move |app, cx| app.select_choose_channel(channel, cx),
                    app_pick,
                ));
            }
        }
        SelectKind::Lang => {
            for (index, pref) in LANGS.iter().enumerate() {
                let on = *pref == state.config.lang;
                let label = i18n::t(LANG_KEYS[index]);
                let app_pick = app.clone();
                let pref = *pref;
                menu = menu.child(render_select_option(
                    index,
                    label,
                    None,
                    on,
                    index == active,
                    &t,
                    move |app, cx| app.select_choose_lang(pref, cx),
                    app_pick,
                ));
            }
        }
    }

    vec![backdrop.into_any_element(), menu.into_any_element()]
}

#[allow(clippy::too_many_arguments)]
fn render_select_option(
    index: usize,
    label: String,
    hint: Option<String>,
    on: bool,
    active: bool,
    t: &ui::Theme,
    pick: impl Fn(&mut AppState, &mut Context<AppState>) + 'static,
    app: Entity<AppState>,
) -> AnyElement {
    let (item_bg, label_color) = if on {
        (t.accent_soft, t.accent)
    } else if active {
        (t.bg_hover, t.text)
    } else {
        (gpui::rgba(0x00000000), t.text)
    };
    let hover_bg = if on { t.accent_soft } else { t.bg_hover };
    div()
        .id(gpui::ElementId::Name(SharedString::from(format!(
            "select-option-{index}"
        ))))
        .flex()
        .flex_col()
        .gap(px(1.0))
        .w_full()
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(5.0))
        .bg(item_bg)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .on_click(move |_, _, cx| {
            app.update(cx, |app, cx| pick(app, cx));
        })
        .child(
            div()
                .text_size(px(12.5))
                .line_height(relative(1.33))
                .text_color(label_color)
                .whitespace_nowrap()
                .child(label),
        )
        .when_some(hint, |el, hint| {
            el.child(
                div()
                    .text_size(px(10.5))
                    .line_height(relative(1.4))
                    .text_color(t.text_weak)
                    .child(hint),
            )
        })
        .into_any_element()
}
