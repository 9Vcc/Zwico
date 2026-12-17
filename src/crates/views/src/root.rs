//! 根视图：组合外壳（标题栏 / 主界面或设置页 / 日志面板）、全局动作、面板拖拽与浮层。

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, CursorStyle, DragMoveEvent, Empty, Entity, FocusHandle, Focusable,
    MouseButton, MouseDownEvent, MouseUpEvent, Render, ScrollHandle, Window, div, px, relative,
};

use state::actions::{
    Confirm, Escape, HideWindow, MenuDown, MenuUp, MinimizeWindow, ReloadList, SelectAllVisible,
    UndoLast,
};
use state::app::{AppState, AppView, DialogKind};
use state::window;
use ui::ActiveTheme as _;
use ui::metrics::{FONT_UI, LOG_DEFAULT, RESIZER, SIDEBAR_DEFAULT};
use ui::tooltip::{self, Tip};

use crate::{content, dialogs, log_panel, overlays, settings, sidebar, titlebar};

/// 面板拖拽状态
enum DragState {
    Sidebar,
    Log { start_y: f32, start_height: f32 },
}

/// 拖拽会话的占位载荷（GPUI 的 on_drag 需要一个可渲染的值）
#[derive(Clone, Copy)]
struct ResizeGrab;

impl Render for ResizeGrab {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// 根视图
pub struct Root {
    app: Entity<AppState>,
    focus_handle: FocusHandle,
    drag: Option<DragState>,
    list_scroll: ScrollHandle,
    content_scroll: ScrollHandle,
    settings_scroll: ScrollHandle,
    log_scroll: ScrollHandle,
    last_log_len: usize,
    viewport: (f32, f32),
}

impl Root {
    pub fn new(app: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        // 输入框失焦后把键盘交还给根视图，保证全局快捷键继续生效
        ui::input::FocusFallback::set(Some(focus_handle.clone()), cx);
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        cx.observe_window_bounds(window, |this, window, cx| {
            let size = window.viewport_size();
            let (w, h) = (size.width.as_f32(), size.height.as_f32());
            this.viewport = (w, h);
            let app = this.app.clone();
            app.update(cx, |app, cx| app.clamp_panel_sizes(w, h, cx));
        })
        .detach();
        let size = window.viewport_size();
        Self {
            app,
            focus_handle,
            drag: None,
            list_scroll: ScrollHandle::new(),
            content_scroll: ScrollHandle::new(),
            settings_scroll: ScrollHandle::new(),
            log_scroll: ScrollHandle::new(),
            last_log_len: 0,
            viewport: (size.width.as_f32(), size.height.as_f32()),
        }
    }

    pub fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    pub fn root_focus(&self) -> FocusHandle {
        self.focus_handle.clone()
    }

    // ---------- 全局动作 ----------

    fn on_select_all(&mut self, _: &SelectAllVisible, _: &mut Window, cx: &mut Context<Self>) {
        let app = self.app.clone();
        app.update(cx, |app, cx| app.select_all_visible(cx));
    }

    fn on_undo(&mut self, _: &UndoLast, _: &mut Window, cx: &mut Context<Self>) {
        let app = self.app.clone();
        app.update(cx, |app, cx| {
            if app.undo_status.available {
                app.set_dialog(Some(DialogKind::Undo), cx);
            }
        });
    }

    fn on_reload(&mut self, _: &ReloadList, _: &mut Window, cx: &mut Context<Self>) {
        let app = self.app.clone();
        app.update(cx, |app, cx| app.reload(cx));
    }

    fn on_escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        let app = self.app.clone();
        app.update(cx, |app, cx| {
            if app.dialog.is_some() {
                app.set_dialog(None, cx);
            } else if app.svg_ico.open {
                app.set_svg_ico_open(false, cx);
            } else if app.menu.is_some() {
                app.close_menu(cx);
            } else if app.open_select.is_some() {
                app.close_select(cx);
            } else {
                app.clear_selection(cx);
            }
        });
    }

    fn on_confirm(&mut self, _: &Confirm, _: &mut Window, cx: &mut Context<Self>) {
        let app = self.app.clone();
        app.update(cx, |app, cx| {
            if app.dialog.is_some() {
                app.confirm_dialog(cx);
            } else if app.open_select.is_some() {
                app.select_confirm(cx);
            } else if app.stats().selected > 0 {
                app.apply_selected(cx);
            }
        });
    }

    fn on_menu_up(&mut self, _: &MenuUp, _: &mut Window, cx: &mut Context<Self>) {
        let app = self.app.clone();
        app.update(cx, |app, cx| {
            if app.open_select.is_some() {
                app.select_move(-1, cx);
            }
        });
    }

    fn on_menu_down(&mut self, _: &MenuDown, _: &mut Window, cx: &mut Context<Self>) {
        let app = self.app.clone();
        app.update(cx, |app, cx| {
            if app.open_select.is_some() {
                app.select_move(1, cx);
            }
        });
    }

    fn on_minimize(&mut self, _: &MinimizeWindow, window: &mut Window, _: &mut Context<Self>) {
        window.minimize_window();
    }

    fn on_hide(&mut self, _: &HideWindow, window: &mut Window, cx: &mut Context<Self>) {
        window::hide_to_tray(window, cx);
    }

    // ---------- 面板拖拽 ----------

    fn on_sidebar_resize_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = self.app.clone();
        if event.click_count == 2 {
            self.drag = None;
            let vw = window.viewport_size().width.as_f32();
            app.update(cx, |app, cx| {
                app.set_sidebar_width(SIDEBAR_DEFAULT, vw, true, cx)
            });
        } else {
            self.drag = Some(DragState::Sidebar);
            let x = event.position.x.as_f32();
            let vw = window.viewport_size().width.as_f32();
            app.update(cx, |app, cx| app.set_sidebar_width(x, vw, false, cx));
        }
    }

    fn on_log_resize_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = self.app.clone();
        if event.click_count == 2 {
            self.drag = None;
            let vh = window.viewport_size().height.as_f32();
            app.update(cx, |app, cx| {
                app.set_log_height(LOG_DEFAULT, vh, true, cx)
            });
        } else {
            let start_height = app.read(cx).config.log_height;
            self.drag = Some(DragState::Log {
                start_y: event.position.y.as_f32(),
                start_height,
            });
        }
    }

    fn on_resize_drag(
        &mut self,
        event: &DragMoveEvent<ResizeGrab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = self.app.clone();
        let viewport = window.viewport_size();
        let position = event.event.position;
        match self.drag {
            Some(DragState::Sidebar) => {
                let vw = viewport.width.as_f32();
                let x = position.x.as_f32();
                app.update(cx, |app, cx| app.set_sidebar_width(x, vw, false, cx));
            }
            Some(DragState::Log {
                start_y,
                start_height,
            }) => {
                let vh = viewport.height.as_f32();
                let height = start_height - (position.y.as_f32() - start_y);
                app.update(cx, |app, cx| app.set_log_height(height, vh, false, cx));
            }
            None => {}
        }
    }

    fn on_resize_end(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            let app = self.app.clone();
            app.update(cx, |app, _| app.persist());
        }
    }

    // ---------- 渲染辅助 ----------

    fn render_main(
        &mut self,
        vw: f32,
        vh: f32,
        narrow: bool,
        pad: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let sidebar_width = if narrow {
            230.0f32.min(vw * 0.38)
        } else {
            self.app.read(cx).config.sidebar_width
        };
        let sidebar_el = sidebar::render(&self.app, &self.list_scroll, window, cx);
        let content_el = content::render(
            &self.app,
            &self.content_scroll,
            vw,
            vh,
            narrow,
            pad,
            window,
            cx,
        );

        let mut main = div()
            .flex()
            .flex_1()
            .min_h(px(180.0))
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(sidebar_width))
                    .min_h_0()
                    .child(sidebar_el),
            );
        if !narrow {
            main = main.child(self.render_sidebar_resizer(&theme, cx));
        }
        main.child(content_el).into_any_element()
    }

    fn render_sidebar_resizer(&mut self, theme: &ui::Theme, cx: &mut Context<Self>) -> AnyElement {
        let el = div()
            .id("resizer-v")
            .group("resizer-v")
            .flex()
            .justify_center()
            .flex_none()
            .w(px(RESIZER))
            .h_full()
            .cursor(CursorStyle::ResizeColumn)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_sidebar_resize_down))
            .on_drag(ResizeGrab, |_, _, _, cx| cx.new(|_| ResizeGrab))
            .on_drag_move(cx.listener(Self::on_resize_drag))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_resize_end))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_resize_end))
            .child(
                div()
                    .w(px(2.0))
                    .h_full()
                    .rounded(px(3.0))
                    .bg(gpui::rgba(0x00000000))
                    .group_hover("resizer-v", move |style| style.bg(theme.accent)),
            );
        tooltip::attach(el, Tip::text(i18n::t("resizer.sidebar.tip"))).into_any_element()
    }

    fn render_log_resizer(&mut self, theme: &ui::Theme, cx: &mut Context<Self>) -> AnyElement {
        let el = div()
            .id("resizer-h")
            .group("resizer-h")
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .h(px(RESIZER))
            .cursor(CursorStyle::ResizeRow)
            .bg(theme.bg_elevated)
            .border_t_1()
            .border_color(theme.stroke)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_log_resize_down))
            .on_drag(ResizeGrab, |_, _, _, cx| cx.new(|_| ResizeGrab))
            .on_drag_move(cx.listener(Self::on_resize_drag))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_resize_end))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_resize_end))
            .child(
                div()
                    .w(px(46.0))
                    .h(px(2.0))
                    .rounded(px(2.0))
                    .bg(theme.stroke_strong)
                    .group_hover("resizer-h", move |style| style.bg(theme.accent)),
            );
        tooltip::attach(el, Tip::text(i18n::t("resizer.log.tip"))).into_any_element()
    }
}

impl Focusable for Root {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let viewport = window.viewport_size();
        let (vw, vh) = (viewport.width.as_f32(), viewport.height.as_f32());
        self.viewport = (vw, vh);
        let narrow = vw <= 900.0;
        let pad = if vh <= 620.0 {
            8.0
        } else if vw <= 1080.0 {
            10.0
        } else {
            12.0
        };

        let (view, collapsed, log_len) = {
            let state = self.app.read(cx);
            (state.view, state.config.log_collapsed, state.log.len())
        };
        if log_len != self.last_log_len {
            self.last_log_len = log_len;
            if !collapsed {
                self.log_scroll.scroll_to_bottom();
            }
        }

        let titlebar = titlebar::render(&self.app, narrow, cx);
        let main_area: AnyElement = match view {
            AppView::Main => self.render_main(vw, vh, narrow, pad, window, cx),
            AppView::Settings => {
                let scroll = self.settings_scroll.clone();
                settings::render(&self.app, &scroll, vw, vh, narrow, pad, window, cx)
            }
        };
        let log_panel_el = log_panel::render(&self.app, &self.log_scroll, vh, cx);
        let log_resizer = if collapsed {
            None
        } else {
            Some(self.render_log_resizer(&theme, cx))
        };
        let dialog_layers = dialogs::render(&self.app, cx);
        let toast_layers = overlays::render_toasts(&self.app, vw, cx);
        let menu_layers = overlays::render_menu(&self.app, vw, vh, cx);
        let select_layers = overlays::render_select(&self.app, vw, cx);

        let app_shell = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.bg)
            .border_1()
            .border_color(theme.stroke)
            .text_color(theme.text)
            .font_family(FONT_UI)
            .text_size(px(13.0))
            .line_height(relative(1.33))
            .overflow_hidden()
            .child(titlebar)
            .child(main_area)
            .when_some(log_resizer, |el, resizer| el.child(resizer))
            .child(log_panel_el);

        div()
            .relative()
            .size_full()
            .key_context("Zwico")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_select_all))
            .on_action(cx.listener(Self::on_undo))
            .on_action(cx.listener(Self::on_reload))
            .on_action(cx.listener(Self::on_escape))
            .on_action(cx.listener(Self::on_confirm))
            .on_action(cx.listener(Self::on_menu_up))
            .on_action(cx.listener(Self::on_menu_down))
            .on_action(cx.listener(Self::on_minimize))
            .on_action(cx.listener(Self::on_hide))
            .child(app_shell)
            .children(dialog_layers)
            .children(toast_layers)
            .children(menu_layers)
            .children(select_layers)
    }
}

