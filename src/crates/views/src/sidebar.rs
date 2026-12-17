//! 左侧关联列表：搜索、关注筛选、虚拟化列表行、空状态与底部选择动作。

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Entity, FontWeight, MouseButton, ScrollHandle, SharedString, Window, div, img,
    px, relative, svg,
};

use logic::association::FileAssociation;
use logic::icon_info::{channel_exe_name, describe_icon};
use state::app::AppState;
use ui::icons;
use ui::metrics::{FONT_MONO, FONT_UI, RADIUS_SM};
use ui::tooltip::{self, Tip};
use ui::{ActiveTheme as _, Button, Spinner, Tag, Theme, Tone};

use crate::{eid, tipped, tone};

/// 整块侧栏
pub fn render(
    app: &Entity<AppState>,
    scroll: &ScrollHandle,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let theme = *cx.theme();
    let (
        busy,
        loaded,
        total,
        selected_count,
        search_text,
        watched_len,
        watched_only,
        search_focused,
        visible_exts,
    ) = {
        let state = app.read(cx);
        let visible_exts: Vec<String> = state
            .visible()
            .into_iter()
            .map(|assoc| assoc.extension.clone())
            .collect();
        (
            state.busy,
            state.loaded,
            state.associations.len(),
            state.selected.len(),
            state.search.clone(),
            state.config.watched.len(),
            state.config.watched_only,
            state.search_input.read(cx).is_focused(window),
            visible_exts,
        )
    };

    // ---------- 搜索框 ----------
    let search_icon_color = if search_focused { theme.accent } else { theme.text_dim };
    let search_box = div()
        .flex()
        .items_center()
        .gap(px(7.0))
        .mx(px(10.0))
        .mt(px(10.0))
        .mb(px(4.0))
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(RADIUS_SM))
        .bg(theme.bg_input)
        .border_1()
        .border_color(if search_focused { theme.accent } else { theme.stroke })
        .text_color(search_icon_color)
        .child(svg().path(icons::SEARCH).size(px(14.0)).flex_none().text_color(search_icon_color))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .child(app.read(cx).search_input.clone()),
        )
        .when(!search_text.is_empty(), |row| {
            let app_clear = app.clone();
            row.child(ui::tooltip::attach(
                div()
                    .id("search-clear")
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(1.0))
                    .rounded(px(4.0))
                    .text_color(theme.text_weak)
                    .cursor_pointer()
                    .hover(move |style| style.text_color(theme.text).bg(theme.bg_hover))
                    .on_click(move |_, _, cx| {
                        app_clear.update(cx, |app, cx| app.clear_search(cx));
                    })
                    .child(svg().path(icons::CLOSE).size(px(12.0)).text_color(theme.text_weak)),
                Tip::text(i18n::t("list.search.clear")),
            ))
        });

    // ---------- 关注筛选 ----------
    let filter_chip = {
        let app_toggle = app.clone();
        ui::tooltip::attach(
            div()
                .id("watched-filter")
                .flex()
                .items_center()
                .gap(px(4.0))
                .px(px(9.0))
                .py(px(2.0))
                .rounded_full()
                .border_1()
                .border_color(if watched_only {
                    theme.accent
                } else {
                    theme.stroke_strong
                })
                .bg(if watched_only {
                    theme.accent_soft
                } else {
                    theme.bg_input
                })
                .text_color(if watched_only { theme.accent } else { theme.text_dim })
                .font_family(FONT_UI)
                .text_size(px(11.0))
                .line_height(relative(1.33))
                .cursor_pointer()
                .hover(move |style| style.border_color(theme.accent_border).text_color(theme.text))
                .on_click(move |_, _, cx| {
                    let next = app_toggle.read(cx).config.watched_only;
                    app_toggle.update(cx, |app, cx| app.set_watched_only(!next, cx));
                })
                .child(
                    svg()
                        .path(icons::STAR)
                        .size(px(11.0))
                        .flex_none()
                        .text_color(if watched_only { theme.accent } else { theme.text_dim }),
                )
                .child(i18n::t("watch.mark")),
            Tip::text(i18n::t("watch.only")),
        )
    };
    let filter_row = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(10.0))
        .pb(px(4.0))
        .child(filter_chip)
        .when(watched_len > 0, |row| {
            row.child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.text_weak)
                    .child(watched_len.to_string()),
            )
        });

    // ---------- 列表 ----------
    let list_area: AnyElement = if !visible_exts.is_empty() {
        let state = app.read(cx);
        let mut list = div()
            .id("association-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .px(px(6.0))
            .pt(px(4.0))
            .pb(px(10.0));
        list = list.on_scroll(|_, _, cx| cx.refresh_windows());
        for ext in &visible_exts {
            if let Some(assoc) = state
                .associations
                .iter()
                .find(|assoc| &assoc.extension == ext)
            {
                list = list.child(render_row(app, state, &theme, assoc));
            }
        }
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(list)
            .child(ui::scrollbar::overlay(scroll, theme.stroke_strong))
            .into_any_element()
    } else if !loaded || busy {
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(7.0))
            .px(px(10.0))
            .py(px(22.0))
            .text_size(px(12.0))
            .text_color(theme.text_weak)
            .child(Spinner::new("list-loading").size(px(13.0)).color(theme.text_weak))
            .child(i18n::t("list.loading"))
            .into_any_element()
    } else {
        render_empty(total > 0, &theme).into_any_element()
    };

    // ---------- 底部动作 ----------
    let seg = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(Button::new("select-all-visible", i18n::t("list.selectAll")).mini().tooltip(Tip::text(i18n::t("list.selectAll.tip"))).on_click({
            let app = app.clone();
            move |_, _, cx| app.update(cx, |app, cx| app.select_all_visible(cx))
        }))
        .child(Button::new("invert-visible", i18n::t("list.invert")).mini().tooltip(Tip::text(i18n::t("list.invert.tip"))).on_click({
            let app = app.clone();
            move |_, _, cx| app.update(cx, |app, cx| app.invert_visible(cx))
        }))
        .child(Button::new("clear-selection", i18n::t("list.clear")).mini().tooltip(Tip::text(i18n::t("list.clear.tip"))).on_click({
            let app = app.clone();
            move |_, _, cx| app.update(cx, |app, cx| app.clear_selection(cx))
        }))
        .child({
            let mut button = Button::new("reload-list", i18n::t("list.reload"))
                .mini()
                .disabled(busy)
                .tooltip(Tip::text(i18n::t("list.reload.tip")));
            if busy {
                button = button.spinner(true);
            } else {
                button = button.icon(icons::REFRESH).icon_size(11.0);
            }
            button.on_click({
                let app = app.clone();
                move |_, _, cx| app.update(cx, |app, cx| app.reload(cx))
            })
        });

    let footer = div()
        .flex()
        .items_center()
        .justify_between()
        .flex_wrap()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(8.0))
        .border_t_1()
        .border_color(theme.stroke)
        .child(seg)
        .child(
            div()
                .text_size(px(11.5))
                .line_height(relative(1.33))
                .text_color(theme.text_dim)
                .child(i18n::tf(
                    "list.counter",
                    &[selected_count.to_string(), total.to_string()],
                )),
        );

    div()
        .flex()
        .flex_col()
        .w_full()
        .h_full()
        .min_h_0()
        .bg(theme.bg_panel)
        .border_r_1()
        .border_color(theme.stroke)
        .child(search_box)
        .child(filter_row)
        .child(list_area)
        .child(footer)
        .into_any_element()
}

/// 单行：勾选框 / 图标预览 / 扩展名 / 标签 / 悬停动作
fn render_row(
    app: &Entity<AppState>,
    state: &AppState,
    theme: &Theme,
    assoc: &FileAssociation,
) -> AnyElement {
    let ext = assoc.extension.clone();
    let assoc_for_menu = assoc.clone();
    let selected = state.selected.contains(&ext);
    let exe_name = channel_exe_name(state.channel);
    let desc = describe_icon(assoc, exe_name);
    let detail = desc.detail();
    let label = desc.label();
    let shared_count = assoc.shared_with.len();
    let watched = state.config.watched.iter().any(|item| item == &ext);
    let per_icon = state.config.per_extension.get(&ext).cloned();
    let preview = assoc
        .current_icon
        .as_ref()
        .and_then(|value| state.previews.get(value))
        .and_then(|image| image.clone());

    let source_key = logic::icon_info::source_kind_key(assoc.prog_id_source);
    let mut tip_lines = vec![
        i18n::tf("row.tip", std::slice::from_ref(&assoc.prog_id)),
        i18n::tf("row.tip.icon", std::slice::from_ref(&detail)),
        i18n::tf("row.tip.source", &[i18n::t(source_key)]),
    ];
    if shared_count > 0 {
        tip_lines.push(i18n::tf("row.tip.shared", &[assoc.shared_with.join(", ")]));
    }
    let row_tip = tip_lines.join("\n");

    // 勾选框
    let check = div()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .w(px(15.0))
        .h(px(15.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(if selected { theme.accent } else { theme.stroke_strong })
        .bg(if selected { theme.accent } else { gpui::rgba(0x00000000) })
        .when(selected, |check| {
            check.child(svg().path(icons::CHECK).size(px(11.0)).text_color(theme.white))
        });

    // 图标预览（悬停放大显示）
    let icon_tip = Tip {
        icon: preview.clone(),
        title: Some(SharedString::from(format!(".{ext}"))),
        text: Some(SharedString::from(detail.clone())),
    };
    let icon_element = {
        tooltip::attach(
            div()
                .id(eid(format!("row-icon-{ext}")))
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .w(px(18.0))
                .h(px(18.0))
                .when_some(preview.clone(), |el, image| {
                    el.child(img(image).w(px(16.0)).h(px(16.0)).flex_none())
                })
                .when(preview.is_none(), |el| {
                    el.child(
                        div()
                            .w(px(13.0))
                            .h(px(13.0))
                            .border_1()
                            .border_dashed()
                            .border_color(theme.stroke_strong)
                            .rounded(px(3.0)),
                    )
                }),
            icon_tip,
        )
    };

    // 标签组
    let mut tags = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .ml_auto()
        .pl(px(8.0))
        .min_w_0()
        .overflow_hidden();
    if watched {
        tags = tags.child(tipped(
            eid(format!("tag-watch-{ext}")),
            Tip::text(i18n::t("watch.mark.tip")),
            Tag::new("").tone(Tone::Info).icon(icons::STAR, 9.0),
        ));
    }
    if assoc.icon_state == logic::icon::IconState::Missing {
        tags = tags.child(tipped(
            eid(format!("tag-missing-{ext}")),
            Tip::text(detail.clone()),
            Tag::new(i18n::t("row.tag.missing")).tone(Tone::Danger),
        ));
    }
    tags = tags.child(tipped(
        eid(format!("tag-tone-{ext}")),
        Tip::text(detail.clone()),
        Tag::new(label).tone(tone(desc.tone)),
    ));
    if shared_count > 0 {
        tags = tags.child(tipped(
            eid(format!("tag-shared-{ext}")),
            Tip::text(i18n::tf(
                "row.tag.shared.tip",
                &[(shared_count + 1).to_string(), assoc.shared_with.join(", ")],
            )),
            Tag::new(i18n::tf("row.tag.shared", &[shared_count.to_string()]))
                .tone(Tone::Warn)
                .icon(icons::SHARE, 10.0),
        ));
    }

    // 行主体（点击切换选中）
    let row_main = {
        let ext_for_click = ext.clone();
        let app_for_click = app.clone();
        tooltip::attach(
            div()
                .id(eid(format!("row-main-{ext}")))
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(8.0))
                .px(px(7.0))
                .py(px(6.0))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    app_for_click.update(cx, |app, cx| app.toggle(&ext_for_click, cx));
                })
                .child(check)
                .child(icon_element)
                .child(
                    div()
                        .flex_none()
                        .font_family(FONT_MONO)
                        .text_size(px(12.5))
                        .line_height(relative(1.33))
                        .text_color(theme.text)
                        .child(format!(".{ext}")),
                )
                .child(tags),
            Tip::text(row_tip),
        )
    };

    // 悬停动作按钮（仅悬停整行时显示）
    let actions = div()
        .flex()
        .items_center()
        .gap(px(2.0))
        .pr(px(5.0))
        .opacity(0.0)
        .group_hover("row", |style| style.opacity(1.0))
        .child({
            let tip_text = match &per_icon {
                Some(path) => i18n::tf("row.pickIcon.replace", std::slice::from_ref(path)),
                None => i18n::t("row.pickIcon"),
            };
            Button::icon_only(eid(format!("row-pick-{ext}")), icons::PLUS)
                .tiny()
                .icon_size(13.0)
                .tooltip(Tip::text(tip_text))
                .on_click({
                    let app = app.clone();
                    let ext = ext.clone();
                    move |_, _, cx| app.update(cx, |app, cx| app.pick_icon_for(&ext, cx))
                })
        })
        .when(per_icon.is_some(), |actions| {
            actions.child(
                Button::icon_only(eid(format!("row-clear-{ext}")), icons::CLOSE)
                    .tiny()
                    .icon_size(12.0)
                    .tooltip(Tip::text(i18n::t("row.clearIcon")))
                    .on_click({
                        let app = app.clone();
                        let ext = ext.clone();
                        move |_, _, cx| app.update(cx, |app, cx| app.clear_icon_for(&ext, cx))
                    }),
            )
        });

    div()
        .group("row")
        .relative()
        .flex()
        .items_center()
        .w_full()
        .h(px(30.0))
        .rounded(px(RADIUS_SM))
        .bg(if selected {
            theme.accent_soft
        } else {
            gpui::rgba(0x00000000)
        })
        .hover(move |style| style.bg(theme.bg_hover))
        .when(selected, |row| {
            row.child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(3.0))
                    .rounded(px(2.0))
                    .bg(theme.accent),
            )
        })
        .child(row_main)
        .child(actions)
        .on_mouse_down(MouseButton::Right, {
            let app = app.clone();
            move |event, _, cx| {
                let x = event.position.x.as_f32();
                let y = event.position.y.as_f32();
                let assoc = assoc_for_menu.clone();
                app.update(cx, |app, cx| app.open_row_menu(&assoc, x, y, cx));
            }
        })
        .into_any_element()
}

/// 空状态：无匹配项 / 未发现关联
fn render_empty(has_any: bool, theme: &Theme) -> impl IntoElement {
    let holder = div().flex().flex_col().items_center().px(px(16.0)).py(px(28.0));
    if has_any {
        holder
            .child(
                div()
                    .mb(px(6.0))
                    .text_size(px(13.0))
                    .line_height(relative(1.33))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(i18n::t("list.searchEmpty.title")),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(relative(1.33))
                    .text_color(theme.text_dim)
                    .child(i18n::t("list.searchEmpty.sub")),
            )
    } else {
        holder
            .child(
                div()
                    .mb(px(6.0))
                    .text_size(px(13.0))
                    .line_height(relative(1.33))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(i18n::t("list.empty.title")),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(relative(1.33))
                    .text_color(theme.text_dim)
                    .child(i18n::t("list.empty.sub")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .mt(px(14.0))
                    .max_w(px(268.0))
                    .pl(px(18.0))
                    .text_size(px(11.5))
                    .line_height(relative(1.9))
                    .text_color(theme.text_dim)
                    .child(format!("1. {}", i18n::t("list.empty.step1")))
                    .child(format!("2. {}", i18n::t("list.empty.step2")))
                    .child(format!("3. {}", i18n::t("list.empty.step3"))),
            )
            .child(
                div()
                    .mt(px(14.0))
                    .text_size(px(11.0))
                    .line_height(relative(1.33))
                    .text_color(theme.text_weak)
                    .child(i18n::t("list.empty.foot")),
            )
    }
}
