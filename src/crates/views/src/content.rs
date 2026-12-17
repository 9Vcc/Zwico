//! 主界面内容区：进度条 / 失效提示条 + 两列卡片（图标设置 / 操作 / 刷新与修复）。

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Entity, FontWeight, Window, div, px, relative,
    svg,
};

use logic::icon::IconMode;
use logic::icon_info::base_name;
use state::app::{AppState, DialogKind};
use ui::icons;
use ui::metrics::RADIUS_SM;
use ui::tooltip::{self, Tip};
use ui::{ActiveTheme as _, Button, Card, Pill, Theme, Tone};

use crate::{eid, tipped};

/// 图标来源模式列表（与旧版 `MODES` 一致）
const MODES: [IconMode; 3] = [IconMode::System, IconMode::App, IconMode::Custom];

fn mode_key(mode: IconMode) -> &'static str {
    match mode {
        IconMode::System => "system",
        IconMode::App => "app",
        IconMode::Custom => "custom",
    }
}

/// 内容区（滚动容器 + 两列卡片）
#[allow(clippy::too_many_arguments)]
pub fn render(
    app: &Entity<AppState>,
    content_scroll: &gpui::ScrollHandle,
    _vw: f32,
    _vh: f32,
    narrow: bool,
    pad: f32,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let theme = *cx.theme();
    let state = app.read(cx);
    let busy = state.busy;
    let progress = state.progress.clone();
    let progress_text = state.progress_text();
    let invalid = state.stats().invalid;

    let mut column = div().flex().flex_col().flex_1().min_w_0().min_h_0();

    // ---------- 进度条 ----------
    if busy {
        let determinate = progress.as_ref().is_some_and(|progress| progress.total > 0);
        let percent = progress
            .as_ref()
            .map(|progress| progress.current as f32 / progress.total as f32)
            .unwrap_or(0.0);
        let bar = div()
            .relative()
            .flex()
            .items_center()
            .mx(px(12.0))
            .mt(px(12.0))
            .h(px(32.0))
            .overflow_hidden()
            .rounded(px(RADIUS_SM))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.stroke)
            .when(determinate, |bar| {
                bar.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left_0()
                        .w(relative(percent.clamp(0.0, 1.0)))
                        .bg(theme.accent_soft)
                        .border_r(px(2.0))
                        .border_color(theme.accent),
                )
            })
            .when(!determinate, |bar| {
                bar.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .w(relative(0.32))
                        .bg(theme.accent_soft)
                        .border_r(px(2.0))
                        .border_color(theme.accent)
                        .left(relative(-0.32))
                        .with_animation(
                            "progress-indeterminate",
                            Animation::new(std::time::Duration::from_millis(1200))
                                .repeat()
                                .with_easing(gpui::ease_in_out),
                            |el, delta| el.left(relative(-0.32 + delta * 1.32)),
                        ),
                )
            })
            .child(
                div()
                    .relative()
                    .pl(px(12.0))
                    .text_size(px(12.0))
                    .line_height(relative(1.33))
                    .text_color(theme.text_dim)
                    .child(progress_text),
            );
        column = column.child(bar);
    }

    // ---------- 失效提示条 ----------
    if invalid > 0 {
        let app_repair = app.clone();
        let banner = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .mx(px(12.0))
            .mt(px(12.0))
            .px(px(12.0))
            .py(px(9.0))
            .rounded(px(RADIUS_SM))
            .bg(theme.danger_soft)
            .border_1()
            .border_color(theme.danger_border)
            .text_size(px(12.5))
            .line_height(relative(1.33))
            .child(
                svg()
                    .path(icons::ALERT)
                    .size(px(14.0))
                    .flex_none()
                    .text_color(theme.danger),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .items_center()
                    .text_color(theme.text)
                    .child(i18n::t("banner.invalid.before"))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(invalid.to_string()),
                    )
                    .child(i18n::t("banner.invalid.after")),
            )
            .child(
                Button::new("repair-banner", i18n::t("banner.repair"))
                    .mini()
                    .attention()
                    .icon(icons::WAND)
                    .icon_size(12.0)
                    .disabled(busy)
                    .tooltip(Tip::text(i18n::t("banner.repair.tip")))
                    .on_click(move |_, _, cx| {
                        app_repair.update(cx, |app, cx| app.repair_invalid(cx));
                    }),
            );
        column = column.child(banner);
    }

    // ---------- 卡片区（滚动） ----------
    let icon_card = render_icon_card(app, state, &theme, busy, window, cx);
    let actions_card = render_actions_card(app, state, &theme, cx);
    let maintenance_card = render_maintenance_card(app, state, &theme, cx);

    let (left_col, right_col) = if narrow {
        (
            div()
                .flex()
                .flex_col()
                .flex_none()
                .w_full()
                .gap(px(10.0))
                .child(icon_card),
            div()
                .flex()
                .flex_col()
                .flex_none()
                .w_full()
                .gap(px(10.0))
                .child(actions_card)
                .child(maintenance_card),
        )
    } else {
        (
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(10.0))
                .child(icon_card),
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(10.0))
                .child(actions_card)
                .child(maintenance_card),
        )
    };

    let content = div()
        .flex()
        .items_start()
        .gap(px(10.0))
        .when(narrow, |el| el.flex_col())
        .child(left_col)
        .child(right_col);

    column
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("content-scroll")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(content_scroll)
                        .on_scroll(|_, _, cx| cx.refresh_windows())
                        .p(px(pad))
                        .child(content),
                )
                .child(ui::scrollbar::overlay(content_scroll, theme.stroke_strong)),
        )
        .into_any_element()
}

// ---------- 图标设置卡 ----------

fn render_icon_card(
    app: &Entity<AppState>,
    state: &AppState,
    theme: &Theme,
    busy: bool,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let zed_path = state.zed_path.clone();
    let mode = state.config.mode;
    let per_count = state.config.per_extension.len();

    // Zed 可执行文件状态行
    let path_row = {
        let app = app.clone();
        let path_for_tip = zed_path.clone().unwrap_or_default();
        let row = div()
            .id("icon-card-zed-path")
            .flex()
            .items_center()
            .gap(px(7.0))
            .px(px(8.0))
            .py(px(6.0))
            .rounded(px(RADIUS_SM))
            .bg(theme.bg_input)
            .border_1()
            .border_color(if zed_path.is_some() {
                theme.stroke
            } else {
                theme.warn_border
            })
            .text_size(px(12.0))
            .line_height(relative(1.33))
            .child(div().flex_none().w(px(7.0)).h(px(7.0)).rounded_full().bg(if zed_path.is_some() {
                theme.ok
            } else {
                theme.warn
            }))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(match &zed_path {
                        Some(path) => base_name(path),
                        None => i18n::t("zed.notFound"),
                    }),
            )
            .child(
                tooltip::attach(
                    div()
                        .id("zed-manage")
                        .ml_auto()
                        .flex_none()
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded_full()
                        .border_1()
                        .border_color(theme.stroke_strong)
                        .text_size(px(11.0))
                        .line_height(relative(1.33))
                        .text_color(theme.text_dim)
                        .cursor_pointer()
                        .hover(move |style| {
                            style
                                .text_color(theme.accent)
                                .border_color(theme.accent_border)
                                .bg(theme.accent_soft)
                        })
                        .on_click(move |_, _, cx| {
                            app.update(cx, |app, cx| app.set_view(state::AppView::Settings, cx));
                        })
                        .child(i18n::t("zed.manage")),
                    Tip::text(i18n::t("zed.manage.tip")),
                ),
            );
        if path_for_tip.is_empty() {
            row
        } else {
            tooltip::attach(row, Tip::text(path_for_tip))
        }
    };

    // 图标来源单选
    let mut options = div().flex().flex_col().gap(px(6.0));
    for item in MODES {
        let key = mode_key(item);
        let on = mode == item;
        let needs_zed = item == IconMode::App && zed_path.is_none();
        let disabled = busy || needs_zed;
        let tip_text = if needs_zed {
            i18n::t("mode.needsZed")
        } else {
            i18n::t(&format!("mode.{key}.hint"))
        };
        let app_change = app.clone();
        let option = div()
            .id(("mode-option", MODES.iter().position(|m| *m == item).unwrap_or(0)))
            .flex()
            .items_start()
            .gap(px(9.0))
            .px(px(10.0))
            .py(px(7.0))
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(if on { theme.accent } else { theme.stroke })
            .bg(if on { theme.accent_soft } else { theme.bg_input })
            .when(disabled, |el| el.opacity(0.55))
            .when(!disabled, |el| {
                el.cursor_pointer().hover(move |style| {
                    if on {
                        style
                    } else {
                        style.border_color(theme.stroke_strong).bg(theme.bg_hover)
                    }
                })
            })
            .when(!disabled, |el| {
                el.on_click(move |_, _, cx| {
                    app_change.update(cx, |app, cx| app.set_mode(item, cx));
                })
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .mt(px(2.0))
                    .w(px(14.0))
                    .h(px(14.0))
                    .rounded_full()
                    .when(on, |radio| radio.bg(theme.accent).child(
                        div().w(px(4.0)).h(px(4.0)).rounded_full().bg(theme.accent_soft),
                    ))
                    .when(!on, |radio| radio.border_1().border_color(theme.stroke_strong)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .line_height(relative(1.33))
                            .text_color(theme.text)
                            .child(i18n::t(&format!("mode.{key}"))),
                    )
                    .child(
                        div()
                            .mt(px(2.0))
                            .text_size(px(11.0))
                            .line_height(relative(1.45))
                            .text_color(theme.text_weak)
                            .child(i18n::t(&format!("mode.{key}.hint"))),
                    ),
            );
        options = options.child(tooltip::attach(option, Tip::text(tip_text)));
    }

    let mut card = Card::new(i18n::t("card.icons"))
        .hint(i18n::t("card.icons.hint"))
        .child(path_row)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .line_height(relative(1.33))
                        .text_color(theme.text_dim)
                        .child(i18n::t("field.iconSource")),
                )
                .child(options),
        );

    // 自定义目录字段
    if mode == IconMode::Custom {
        let custom_dir = state.config.custom_dir.clone();
        let ico_count = state.ico_count;
        let dir_focused = state.custom_dir_input.read(cx).is_focused(window);
        let dir_input = state.custom_dir_input.clone();

        let field = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .pt(px(8.0))
            .border_t_1()
            .border_dashed()
            .border_color(theme.stroke)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .line_height(relative(1.33))
                            .text_color(theme.text_dim)
                            .child(i18n::t("field.iconDir")),
                    )
                    .child({
                        let app = app.clone();
                        Button::new("icon-dir-default", i18n::t("iconDir.useDefault"))
                            .mini()
                            .disabled(custom_dir.trim().is_empty())
                            .tooltip(Tip::text(i18n::t("iconDir.useDefault.tip")))
                            .on_click(move |_, _, cx| {
                                app.update(cx, |app, cx| app.use_default_dir(cx));
                            })
                    })
                    .child({
                        let app = app.clone();
                        Button::new("icon-dir-browse", i18n::t("iconDir.browse"))
                            .mini()
                            .icon(icons::FOLDER)
                            .icon_size(12.0)
                            .tooltip(Tip::text(i18n::t("iconDir.browse.tip")))
                            .on_click(move |_, _, cx| {
                                app.update(cx, |app, cx| app.pick_custom_dir(cx));
                            })
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(px(9.0))
                    .py(px(7.0))
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(if dir_focused {
                        theme.accent
                    } else {
                        theme.stroke_strong
                    })
                    .bg(theme.bg_input)
                    .child(dir_input),
            )
            .child({
                let mut status = div().flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(6.0));
                let pill = match ico_count {
                    None if custom_dir.trim().is_empty() => {
                        Some((Pill::new(i18n::t("iconDir.none")).tone(Tone::Muted), None))
                    }
                    None => Some((
                        Pill::new(i18n::t("iconDir.unreadable")).tone(Tone::Danger),
                        Some(i18n::t("iconDir.unreadable.tip")),
                    )),
                    Some(0) => {
                        Some((Pill::new(i18n::t("iconDir.empty")).tone(Tone::Warn), None))
                    }
                    Some(count) => Some((
                        Pill::new(i18n::tf("iconDir.count", &[count.to_string()]))
                            .tone(Tone::Ok),
                        None,
                    )),
                };
                if let Some((pill, tip)) = pill {
                    status = status.child(match tip {
                        Some(tip) => tipped(
                            eid("icon-dir-status-pill".to_string()),
                            Tip::text(tip),
                            pill,
                        ),
                        None => pill.into_any_element(),
                    });
                }
                if per_count > 0 {
                    status = status.child(tipped(
                        eid("icon-dir-per-item-pill".to_string()),
                        Tip::text(i18n::t("iconDir.perItem.tip")),
                        Pill::new(i18n::tf("iconDir.perItem", &[per_count.to_string()]))
                            .tone(Tone::Info),
                    ));
                }
                status
            });
        card = card.child(field);
    }

    card.into_any_element()
}

// ---------- 操作卡 ----------

fn render_actions_card(
    app: &Entity<AppState>,
    state: &AppState,
    theme: &Theme,
    cx: &App,
) -> AnyElement {
    let _ = cx;
    let busy = state.busy;
    let stats = state.stats();
    let mode_label = i18n::t(&format!("mode.{}", state.mode_key()));
    let undo_status = state.undo_status.clone();

    let apply_selected_tip = if stats.selected > 0 {
        i18n::tf(
            "action.applySelected.tip",
            &[mode_label.clone(), stats.selected.to_string()],
        )
    } else {
        i18n::t("action.applySelected.none")
    };
    let mut apply_label = i18n::t("action.applySelected");
    if stats.selected > 0 {
        apply_label.push_str(&format!(" ({})", stats.selected));
    }
    let apply_button = {
        let app = app.clone();
        Button::new("apply-selected", apply_label)
            .primary()
            .wide()
            .spinner(busy)
            .disabled(busy || stats.selected == 0)
            .tooltip(Tip::text(apply_selected_tip))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.apply_selected(cx));
            })
    };

    let mut apply_all_label = i18n::t("action.applyAll");
    if stats.total > 0 {
        apply_all_label.push_str(&format!(" ({})", stats.total));
    }
    let apply_all_button = {
        let app = app.clone();
        Button::new("apply-all", apply_all_label)
            .wide()
            .disabled(busy || stats.total == 0)
            .tooltip(Tip::text(i18n::t("action.applyAll.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.apply_all(cx));
            })
    };
    let reset_button = {
        let app = app.clone();
        Button::new("reset-selected", i18n::t("action.reset"))
            .danger()
            .wide()
            .disabled(busy || stats.selected == 0)
            .tooltip(Tip::text(i18n::t("action.reset.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.set_dialog(Some(DialogKind::Remove), cx));
            })
    };

    let undo_label = undo_status
        .action
        .as_deref()
        .map(logic::ops::action_label)
        .map(i18n::t)
        .unwrap_or_default();
    let undo_note = if undo_status.available {
        i18n::tf(
            "action.undo.note",
            &[
                undo_label,
                undo_status.count.to_string(),
                logic::clock::format_timestamp(undo_status.timestamp.unwrap_or(0)),
            ],
        )
    } else {
        i18n::t("action.undo.idle")
    };
    let undo_button = {
        let app = app.clone();
        Button::new("undo-last", i18n::t("action.undo"))
            .wide()
            .icon(icons::UNDO)
            .disabled(busy || !undo_status.available)
            .tooltip(Tip::text(if undo_status.available {
                i18n::t("action.undo.tip")
            } else {
                i18n::t("action.undo.unavailable")
            }))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.set_dialog(Some(DialogKind::Undo), cx));
            })
    };

    let svg_ico_button = {
        let app = app.clone();
        Button::new("open-svg-ico", i18n::t("action.svgIco"))
            .tool()
            .wide()
            .icon(icons::SHAPES)
            .disabled(busy)
            .tooltip(Tip::text(i18n::t("action.svgIco.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.set_svg_ico_open(true, cx));
            })
    };

    Card::new(i18n::t("card.actions"))
        .hint(i18n::tf("card.actions.hint", &[mode_label]))
        .child(apply_button)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(apply_all_button)
                .child(reset_button),
        )
        .child(div().h(px(1.0)).my(px(2.0)).bg(theme.stroke))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(undo_button)
                .child(
                    div()
                        .text_size(px(11.0))
                        .line_height(relative(1.33))
                        .text_color(theme.text_weak)
                        .child(undo_note),
                ),
        )
        .child(div().h(px(1.0)).my(px(2.0)).bg(theme.stroke))
        .child(svg_ico_button)
        .into_any_element()
}

// ---------- 刷新与修复卡 ----------

fn render_maintenance_card(
    app: &Entity<AppState>,
    state: &AppState,
    theme: &Theme,
    cx: &App,
) -> AnyElement {
    let _ = cx;
    let busy = state.busy;
    let clear_cache = state.config.clear_cache;
    let restart_explorer = state.config.restart_explorer;
    let invalid = state.stats().invalid;

    let mut extras: Vec<String> = Vec::new();
    if clear_cache {
        extras.push(i18n::t("refresh.clearCache"));
    }
    if restart_explorer {
        extras.push(i18n::t("refresh.restartExplorer"));
    }
    let extras_text = if extras.is_empty() {
        i18n::t("refresh.extras.none")
    } else {
        i18n::tf("refresh.extras", &[extras.join(" + ")])
    };

    let mut card = Card::new(i18n::t("card.maintenance"))
        .hint(i18n::t("card.maintenance.hint"));
    if invalid > 0 {
        card = card.action(Pill::new(i18n::tf("maintenance.invalid", &[invalid.to_string()])).tone(Tone::Danger));
    }

    if invalid > 0 {
        let app_repair = app.clone();
        card = card.child(
            Button::new("repair-card", i18n::tf("repair", &[invalid.to_string()]))
                .attention()
                .wide()
                .icon(icons::WAND)
                .disabled(busy)
                .tooltip(Tip::text(i18n::t("repair.tip")))
                .on_click(move |_, _, cx| {
                    app_repair.update(cx, |app, cx| app.repair_invalid(cx));
                }),
        );
    }

    let refresh_button = {
        let app = app.clone();
        Button::new("refresh-explorer", i18n::t("refresh"))
            .primary()
            .wide()
            .icon(icons::REFRESH)
            .disabled(busy)
            .tooltip(Tip::text(i18n::t("refresh.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.request_refresh(cx));
            })
    };
    let adjust_button = {
        let app = app.clone();
        tooltip::attach(
            div()
                .id("refresh-adjust")
                .ml(px(6.0))
                .text_size(px(11.0))
                .line_height(relative(1.33))
                .text_color(theme.accent)
                .underline()
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.set_view(state::AppView::Settings, cx));
                })
                .child(i18n::t("refresh.adjust")),
            Tip::text(i18n::t("refresh.adjust.tip")),
        )
    };

    card = card.child(refresh_button).child(
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .text_size(px(11.0))
            .line_height(relative(1.33))
            .text_color(theme.text_weak)
            .child(extras_text)
            .child(adjust_button),
    );
    if restart_explorer {
        card = card.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(11.0))
                .line_height(relative(1.33))
                .text_color(theme.warn)
                .child(
                    svg()
                        .path(icons::ALERT)
                        .size(px(13.0))
                        .flex_none()
                        .text_color(theme.warn),
                )
                .child(i18n::t("refresh.restart.warn")),
        );
    }
    card.into_any_element()
}

