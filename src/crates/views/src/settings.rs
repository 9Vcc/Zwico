//! 设置页：外观与布局 / 启动行为 / 应用注册（仅 zedg）/ Zed 安装 / 刷新行为 /
//! 配置与数据 / 快捷键 / 关于。

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Entity, FontWeight, ScrollHandle, Window, canvas, div, px, relative, svg,
};

use state::app::{AppState, AppView, CHANNELS, LANG_KEYS, LANGS, SelectKind};
use ui::icons;
use ui::metrics::{FONT_MONO, FONT_UI, RADIUS_SM};
use ui::tooltip::{self, Tip};
use ui::{ActiveTheme as _, Button, Card, Pill, Switch, Theme, Tone};

use crate::{eid, tipped};

const SHORTCUTS: [(&str, &str); 5] = [
    ("Ctrl + A", "shortcut.selectAll"),
    ("Ctrl + Z", "shortcut.undo"),
    ("Ctrl + R", "shortcut.reload"),
    ("Enter", "shortcut.apply"),
    ("Esc", "shortcut.escape"),
];

fn row(label: String, control: impl IntoElement, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .flex_wrap()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(11.5))
                .line_height(relative(1.33))
                .text_color(theme.text_dim)
                .child(label),
        )
        .child(control)
}

/// 整页
#[allow(clippy::too_many_arguments)]
pub fn render(
    app: &Entity<AppState>,
    scroll: &ScrollHandle,
    vw: f32,
    vh: f32,
    narrow: bool,
    pad: f32,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let theme = *cx.theme();
    let state = app.read(cx);

    let lang = state.config.lang;
    let log_collapsed = state.config.log_collapsed;
    let clear_cache = state.config.clear_cache;
    let restart_explorer = state.config.restart_explorer;
    let sidebar_width = state.config.sidebar_width;
    let log_height = state.config.log_height;
    let custom_dir = state.config.custom_dir.clone();
    let per_extension_count = state.config.per_extension.len();
    let watched = state.config.watched.clone();
    let watched_count = watched.len();
    let autostart = state.autostart;
    let startup_apply = state.config.startup_apply;
    let startup_refresh_cache = state.config.startup_refresh_cache;
    let scanning = state.scanning;
    let installations = state.installations.clone();
    let zed_path = state.zed_path.clone();
    let channel = state.channel;
    let app_reg = state.app_reg.clone();
    let ext_status = state.ext_status.clone();
    let custom_ext_text = state.custom_ext_text.clone();
    let custom_ext_hint = state.custom_ext_hint.clone();
    let custom_ext_input = state.custom_ext_input.clone();
    let custom_ext_focused = custom_ext_input.read(cx).is_focused(window);
    let version = paths::version().to_string();

    // ---------- 页头 ----------
    let back_button = {
        let app = app.clone();
        Button::new("settings-back", i18n::t("settings.back"))
            .mini()
            .icon(icons::BACK)
            .icon_size(13.0)
            .tooltip(Tip::text(i18n::t("settings.back.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.set_view(AppView::Main, cx));
            })
    };
    let head = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .w_full()
        .max_w(px(1180.0))
        .mb(px(10.0))
        .child(back_button)
        .child(
            div()
                .text_size(px(14.0))
                .line_height(relative(1.33))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(i18n::t("settings.title")),
        )
        .child(
            div()
                .text_size(px(11.5))
                .line_height(relative(1.33))
                .text_color(theme.text_weak)
                .child(format!("v{version}")),
        );

    // ---------- 外观与布局 ----------
    let theme_toggle = {
        let app = app.clone();
        let is_dark = theme.kind == ui::ThemeKind::Dark;
        div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .child({
                let app = app.clone();
                let mut button = Button::new("theme-dark", i18n::t("settings.theme.dark"))
                    .mini()
                    .tooltip(Tip::text(i18n::t("settings.theme.dark.tip")));
                if is_dark {
                    button = button.on();
                }
                button.on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.set_theme(ui::ThemeKind::Dark, cx));
                })
            })
            .child({
                let mut button = Button::new("theme-light", i18n::t("settings.theme.light"))
                    .mini()
                    .tooltip(Tip::text(i18n::t("settings.theme.light.tip")));
                if !is_dark {
                    button = button.on();
                }
                button.on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.set_theme(ui::ThemeKind::Light, cx));
                })
            })
    };

    let lang_index = LANGS.iter().position(|pref| *pref == lang).unwrap_or(0);
    let lang_select = {
        let app = app.clone();
        let open = state.open_select == Some(SelectKind::Lang);
        let label = i18n::t(LANG_KEYS[lang_index]);
        let bounds_rc = state.lang_select_bounds.clone();
        let button = div()
            .id("lang-select")
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(theme.stroke_strong)
            .bg(theme.bg_input)
            .text_color(theme.text)
            .font_family(FONT_UI)
            .text_size(px(12.0))
            .line_height(relative(1.33))
            .whitespace_nowrap()
            .cursor_pointer()
            .hover(move |style| style.bg(theme.bg_hover).border_color(theme.text_weak))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.toggle_select(SelectKind::Lang, cx));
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
                    .text_color(theme.text),
            );
        let button = tooltip::attach(button, Tip::text(i18n::t("settings.language.hint")));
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
    };

    let panel_buttons = {
        let app_a = app.clone();
        let app_b = app.clone();
        div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                Button::new("reset-sidebar", i18n::t("settings.resetSidebar"))
                    .mini()
                    .tooltip(Tip::text(i18n::tf(
                        "settings.resetSidebar.tip",
                        &[format!("{sidebar_width:.0}")],
                    )))
                    .on_click(move |_, _, cx| {
                        app_a.update(cx, |app, cx| {
                            let vw = app.viewport.0;
                            app.set_sidebar_width(ui::metrics::SIDEBAR_DEFAULT, vw, true, cx);
                        });
                    }),
            )
            .child(
                Button::new("reset-log-height", i18n::t("settings.resetLogHeight"))
                    .mini()
                    .tooltip(Tip::text(i18n::tf(
                        "settings.resetLogHeight.tip",
                        &[format!("{log_height:.0}")],
                    )))
                    .on_click(move |_, _, cx| {
                        app_b.update(cx, |app, cx| {
                            app.set_log_height(ui::metrics::LOG_DEFAULT, vh, true, cx);
                        });
                    }),
            )
    };

    let log_collapsed_switch = {
        let app = app.clone();
        Switch::new("log-collapsed", log_collapsed, i18n::t("settings.logCollapsed"))
            .tooltip(Tip::text(i18n::t("settings.logCollapsed.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.toggle_log_collapsed(cx));
            })
    };

    let appearance_card = Card::new(i18n::t("settings.appearance"))
        .hint(i18n::t("settings.appearance.hint"))
        .child(row(i18n::t("settings.theme"), theme_toggle, &theme))
        .child(row(i18n::t("settings.language"), lang_select, &theme))
        .child(log_collapsed_switch)
        .child(row(i18n::t("settings.panelSize"), panel_buttons, &theme));

    // ---------- 启动行为 ----------
    let autostart_switch = {
        let app = app.clone();
        Switch::new("autostart", autostart, i18n::t("settings.autostart"))
            .tooltip(Tip::text(i18n::t("settings.autostart.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.toggle_autostart(cx));
            })
    };
    let startup_apply_switch = {
        let app = app.clone();
        Switch::new("startup-apply", startup_apply, i18n::t("settings.startupApply"))
            .tooltip(Tip::text(i18n::t("settings.startupApply.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.set_startup_apply(!startup_apply, cx));
            })
    };
    let startup_refresh_switch = {
        let app = app.clone();
        Switch::new(
            "startup-refresh",
            startup_refresh_cache,
            i18n::t("settings.startupRefreshCache"),
        )
        .tooltip(Tip::text(i18n::t("settings.startupRefreshCache.tip")))
        .on_click(move |_, _, cx| {
            app.update(cx, |app, cx| app.set_startup_refresh_cache(!startup_refresh_cache, cx));
        })
    };
    let startup_card = Card::new(i18n::t("settings.startup"))
        .hint(i18n::t("settings.startup.hint"))
        .child(autostart_switch)
        .child(startup_apply_switch)
        .child(startup_refresh_switch);

    // ---------- 应用注册（仅 zedg 通道） ----------
    let app_reg_card: Option<AnyElement> = if channel == logic::zed::Channel::Zedg {
        let mut status_pill = if app_reg.registered {
            Pill::new(i18n::tf("appReg.registered", &[app_reg.covered.to_string()])).tone(Tone::Ok)
        } else {
            Pill::new(i18n::t("appReg.notRegistered")).tone(Tone::Muted)
        };
        let _ = &mut status_pill;

        let unregister_button = {
            let app = app.clone();
            Button::new("unregister-app", i18n::t("appReg.unregister"))
                .mini()
                .disabled(!app_reg.registered)
                .tooltip(Tip::text(i18n::t("appReg.unregister.tip")))
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.unregister_app(cx));
                })
        };

        let mut card = Card::new(i18n::t("settings.appReg"))
            .hint(i18n::t("settings.appReg.hint"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(status_pill)
                    .child(div().flex().items_center().gap(px(4.0)).child(unregister_button)),
            );

        // 手动添加扩展名
        let add_button = {
            let app = app.clone();
            Button::new("add-watch-ext", i18n::t("watch.add"))
                .mini()
                .disabled(custom_ext_text.trim().is_empty())
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.add_custom_extensions(cx));
                })
        };
        let custom_watched = {
            let preset: std::collections::HashSet<String> =
                logic::presets::all_preset_extensions().into_iter().collect();
            watched
                .iter()
                .filter(|ext| !preset.contains(ext.as_str()))
                .cloned()
                .collect::<Vec<_>>()
        };
        let mut custom_field = div()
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
                            .child(i18n::t("watch.custom.label")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .px(px(9.0))
                            .py(px(7.0))
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(if custom_ext_focused {
                                theme.accent
                            } else {
                                theme.stroke_strong
                            })
                            .bg(theme.bg_input)
                            .child(custom_ext_input),
                    )
                    .child(add_button),
            );
        if !custom_ext_hint.is_empty() {
            custom_field = custom_field.child(
                div()
                    .text_size(px(11.0))
                    .line_height(relative(1.33))
                    .text_color(theme.text_weak)
                    .child(custom_ext_hint),
            );
        }
        if !custom_watched.is_empty() {
            let mut grid = div().flex().flex_wrap().gap(px(4.0));
            for ext in &custom_watched {
                let app_remove = app.clone();
                let ext_owned = ext.clone();
                let chip = tooltip::attach(
                    div()
                        .id(eid(format!("watched-chip-{ext}")))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded_full()
                        .border_1()
                        .border_color(theme.accent)
                        .bg(theme.accent_soft)
                        .text_color(theme.accent)
                        .font_family(FONT_MONO)
                        .text_size(px(11.0))
                        .line_height(relative(1.6))
                        .cursor_pointer()
                        .hover(move |style| style.border_color(theme.accent_border).text_color(theme.text))
                        .on_click(move |_, _, cx| {
                            let ext = ext_owned.clone();
                            app_remove.update(cx, |app, cx| app.unregister_one(&ext, cx));
                        })
                        .child(ext.clone())
                        .child(svg().path(icons::CLOSE).size(px(10.0)).text_color(theme.accent)),
                    Tip::text(i18n::t("watch.removeOne.tip")),
                );
                grid = grid.child(chip);
            }
            custom_field = custom_field.child(grid);
        }
        card = card.child(custom_field);

        // 状态诊断
        if watched_count > 0 {
            let mut active = 0usize;
            let mut blocked = 0usize;
            let mut none = 0usize;
            for ext in &watched {
                match ext_status.get(ext) {
                    Some(status) if status.effective_is_zed => active += 1,
                    Some(status) if status.classes_registered => blocked += 1,
                    _ => none += 1,
                }
            }
            let mut status_row = div().flex().items_center().flex_wrap().gap(px(6.0)).child(
                Pill::new(format!("{} {}", i18n::t("watch.status.active"), active)).tone(Tone::Ok),
            );
            if blocked > 0 {
                status_row = status_row.child(
                    Pill::new(format!("{} {}", i18n::t("watch.status.blocked"), blocked))
                        .tone(Tone::Warn),
                );
            }
            if none > 0 {
                status_row = status_row.child(
                    Pill::new(format!("{} {}", i18n::t("watch.status.none"), none))
                        .tone(Tone::Muted),
                );
            }
            let app_open = app.clone();
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .pt(px(8.0))
                    .border_t_1()
                    .border_dashed()
                    .border_color(theme.stroke)
                    .child(status_row)
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(relative(1.33))
                            .text_color(theme.text_weak)
                            .child(i18n::t("watch.explain")),
                    )
                    .child(
                        Button::new("open-default-apps", i18n::t("watch.openSettings"))
                            .wide()
                            .icon(icons::FOLDER)
                            .icon_size(13.0)
                            .tooltip(Tip::text(i18n::t("watch.openSettings.tip")))
                            .on_click(move |_, _, cx| {
                                app_open.update(cx, |app, cx| app.open_default_apps(cx));
                            }),
                    ),
            );
        }

        let register_button = {
            let app = app.clone();
            Button::new("register-app", i18n::t("appReg.register"))
                .primary()
                .wide()
                .icon(icons::CHECK)
                .tooltip(Tip::text(i18n::t("appReg.register.tip")))
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.register_app(cx));
                })
        };
        card = card
            .child(register_button)
            .child(
                div()
                    .text_size(px(11.0))
                    .line_height(relative(1.33))
                    .text_color(theme.text_weak)
                    .child(i18n::tf("appReg.coverage", &[watched_count.to_string()])),
            );
        Some(card.into_any_element())
    } else {
        None
    };

    // ---------- Zed 安装 ----------
    let zed_path_row = {
        let path_text = match &zed_path {
            Some(path) => logic::icon_info::base_name(path),
            None => i18n::t("zed.notFound"),
        };
        let sub_text = match &zed_path {
            Some(path) => path.clone(),
            None => i18n::t("zed.notFound.hint"),
        };
        let row = div()
            .id("settings-zed-path")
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
            .child(div().flex_none().w(px(7.0)).h(px(7.0)).rounded_full().bg(
                if zed_path.is_some() {
                    theme.ok
                } else {
                    theme.warn
                },
            ))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(path_text),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(11.0))
                    .text_color(theme.text_weak)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(sub_text),
            );
        match zed_path.clone() {
            Some(path) => tooltip::attach(row, Tip::text(path)),
            None => row,
        }
    };

    let detect_button = {
        let app = app.clone();
        let button = Button::new("detect-zed", i18n::t("settings.zed.detect"))
            .mini()
            .disabled(scanning)
            .tooltip(Tip::text(i18n::t("settings.zed.detect.tip")));
        let button = if scanning {
            button.spinner(true)
        } else {
            button.icon(icons::SEARCH).icon_size(11.0)
        };
        button.on_click(move |_, _, cx| {
            app.update(cx, |app, cx| app.scan_zed(cx));
        })
    };
    let pick_button = {
        let app = app.clone();
        Button::new("pick-zed", i18n::t("settings.zed.pick"))
            .mini()
            .icon(icons::FOLDER)
            .icon_size(11.0)
            .tooltip(Tip::text(i18n::t("settings.zed.pick.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.pick_zed(cx));
            })
    };

    let mut zed_card = Card::new(i18n::t("settings.zed"))
        .hint(i18n::t("settings.zed.hint"))
        .child(zed_path_row)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(detect_button)
                .child(pick_button),
        );
    if !installations.is_empty() {
        let mut list = div()
            .id("install-list")
            .flex()
            .flex_col()
            .gap(px(4.0))
            .max_h(px(170.0))
            .overflow_y_scroll();
        for item in &installations {
            let app_use = app.clone();
            let path_text = item.path.display().to_string();
            let active = zed_path.as_deref() == Some(path_text.as_str());
            let channel_label = CHANNELS
                .iter()
                .find(|channel| channel.as_key() == item.channel.as_key())
                .map(|channel| i18n::t(&format!("channel.{}", channel.as_key())))
                .unwrap_or_else(|| item.channel.as_key().to_string());
            let source_key = item.source;
            let source_text = i18n::t(source_key);
            let item_tip = format!(
                "{}\n{}",
                path_text,
                i18n::tf("settings.zed.source", std::slice::from_ref(&source_text))
            );
            let path_for_click = path_text.clone();
            let base = div()
                .id(eid(format!("install-{path_text}")))
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(8.0))
                .px(px(8.0))
                .py(px(5.0))
                .rounded(px(RADIUS_SM))
                .border_1()
                .border_color(if active { theme.accent } else { theme.stroke })
                .bg(if active {
                    theme.accent_soft
                } else {
                    theme.bg_input
                })
                .text_size(px(11.5))
                .line_height(relative(1.33))
                .cursor_pointer()
                .when(!active, |el| {
                    el.hover(move |style| style.border_color(theme.stroke_strong).bg(theme.bg_hover))
                })
                .on_click(move |_, _, cx| {
                    let path = path_for_click.clone();
                    app_use.update(cx, |app, cx| app.use_installation(&path, cx));
                })
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_color(theme.text_dim)
                        .child(channel_label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(FONT_MONO)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_color(theme.text)
                        .child(path_text.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_color(theme.text_weak)
                        .when(narrow, |el| el.w_full())
                        .child(source_text),
                );
            list = list.child(tooltip::attach(base, Tip::text(item_tip)));
        }
        zed_card = zed_card.child(list);
    }

    // ---------- 刷新行为 ----------
    let clear_cache_switch = {
        let app = app.clone();
        Switch::new("clear-cache", clear_cache, i18n::t("settings.clearCache"))
            .tooltip(Tip::text(i18n::t("settings.clearCache.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.set_clear_cache(!clear_cache, cx));
            })
    };
    let restart_switch = {
        let app = app.clone();
        Switch::new("restart-explorer", restart_explorer, i18n::t("settings.restartExplorer"))
            .tooltip(Tip::text(i18n::t("settings.restartExplorer.tip")))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.set_restart_explorer(!restart_explorer, cx));
            })
    };
    let refresh_card = Card::new(i18n::t("settings.refresh"))
        .hint(i18n::t("settings.refresh.hint"))
        .child(clear_cache_switch)
        .child(restart_switch);

    // ---------- 配置与数据 ----------
    let mut meta = div().flex().items_center().flex_wrap().gap(px(6.0));
    if per_extension_count > 0 {
        meta = meta.child(
            Pill::new(i18n::tf("iconDir.perItem", &[per_extension_count.to_string()]))
                .tone(Tone::Ok),
        );
    }
    if !custom_dir.is_empty() {
        meta = meta.child(tipped(
            eid("custom-dir-pill".to_string()),
            Tip::text(custom_dir.clone()),
            Pill::new(i18n::t("settings.customDirSet")).tone(Tone::Muted),
        ));
    }
    if per_extension_count == 0 && custom_dir.is_empty() {
        meta = meta.child(Pill::new(i18n::t("settings.noCustom")).tone(Tone::Muted));
    }
    let data_card = Card::new(i18n::t("settings.data"))
        .hint(i18n::t("settings.data.hint"))
        .child(meta)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child({
                    let app = app.clone();
                    Button::new("export-preset", i18n::t("settings.export"))
                        .wide()
                        .icon(icons::DOWNLOAD)
                        .icon_size(13.0)
                        .tooltip(Tip::text(i18n::t("settings.export.tip")))
                        .on_click(move |_, _, cx| {
                            app.update(cx, |app, cx| app.export_preset(cx));
                        })
                })
                .child({
                    let app = app.clone();
                    Button::new("import-preset", i18n::t("settings.import"))
                        .wide()
                        .icon(icons::UPLOAD)
                        .icon_size(13.0)
                        .tooltip(Tip::text(i18n::t("settings.import.tip")))
                        .on_click(move |_, _, cx| {
                            app.update(cx, |app, cx| app.import_preset(cx));
                        })
                }),
        );

    // ---------- 快捷键 ----------
    let mut shortcut_rows = div().flex().flex_col().gap(px(7.0));
    for (keys, action_key) in SHORTCUTS {
        shortcut_rows = shortcut_rows.child(
            div()
                .flex()
                .when(narrow, |el| el.flex_col().items_start().gap(px(3.0)))
                .when(!narrow, |el| el.items_center().gap(px(10.0)))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .when(!narrow, |el| el.w(px(104.0)))
                        .child(
                            div()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(5.0))
                                .border_1()
                                .border_color(theme.stroke_strong)
                                .bg(theme.bg_input)
                                .text_size(px(11.0))
                                .line_height(relative(1.33))
                                .font_family(FONT_MONO)
                                .text_color(theme.text_dim)
                                .child(keys),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .line_height(relative(1.33))
                        .text_color(theme.text_dim)
                        .child(i18n::t(action_key)),
                ),
        );
    }
    let shortcuts_card = Card::new(i18n::t("settings.shortcuts")).child(shortcut_rows);

    // ---------- 关于 ----------
    let about_rows: Vec<(String, String)> = vec![
        (i18n::t("about.version"), format!("v{version}")),
        (
            i18n::t("about.layout"),
            i18n::tf(
                "about.layout.value",
                &[
                    format!("{:.0}", vw),
                    format!("{:.0}", vh),
                    format!("{sidebar_width:.0}"),
                    format!("{log_height:.0}"),
                ],
            ),
        ),
        (i18n::t("about.registry"), i18n::t("about.registry.value")),
        (i18n::t("about.storage"), i18n::t("about.storage.value")),
        (i18n::t("about.undo"), i18n::t("about.undo.value")),
    ];
    let mut about = div().flex().flex_col().gap(px(7.0));
    for (label, value) in about_rows {
        about = about.child(
            div()
                .flex()
                .when(narrow, |el| el.flex_col().gap(px(2.0)))
                .when(!narrow, |el| el.gap(px(12.0)))
                .text_size(px(11.5))
                .line_height(relative(1.33))
                .child(
                    div()
                        .flex_none()
                        .when(!narrow, |el| el.w(px(92.0)))
                        .text_color(theme.text_weak)
                        .child(label),
                )
                .child(
                    div()
                        .text_color(theme.text_dim)
                        .child(value),
                ),
        );
    }
    let about_card = Card::new(i18n::t("settings.about")).child(about);

    // ---------- 两列布局 ----------
    let main_col = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .min_w_0()
        .when(narrow, |el| el.flex_none().w_full())
        .when(!narrow, |el| {
            el.flex_grow(1.12).flex_shrink(1.0).flex_basis(px(0.0))
        })
        .child(appearance_card)
        .child(startup_card)
        .when_some(app_reg_card, |col, card| col.child(card))
        .child(zed_card);
    let side_col = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .min_w_0()
        .when(narrow, |el| el.flex_none().w_full())
        .when(!narrow, |el| {
            el.flex_grow(0.88).flex_shrink(1.0).flex_basis(px(0.0))
        })
        .child(refresh_card)
        .child(data_card)
        .child(shortcuts_card)
        .child(about_card);

    let grid = div()
        .flex()
        .items_start()
        .gap(px(10.0))
        .w_full()
        .max_w(px(1280.0))
        .when(narrow, |el| el.flex_col())
        .child(main_col)
        .child(side_col);

    div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .child(
            div()
                .id("settings-scroll")
                .flex()
                .flex_col()
                .items_center()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .on_scroll(|_, _, cx| cx.refresh_windows())
                .p(px(pad))
                .child(head)
                .child(grid),
        )
        .child(ui::scrollbar::overlay(scroll, theme.stroke_strong))
        .into_any_element()
}

