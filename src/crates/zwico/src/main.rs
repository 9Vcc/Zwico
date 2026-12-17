//! 入口：单实例检查 → 打开无边框主窗口（关闭 = 隐藏到托盘）→ 安装托盘。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod assets;
mod single;
mod tray;

use gpui::{
    App, AppContext as _, Bounds, QuitMode, TaskExt as _, TitlebarOptions, WindowBounds,
    WindowOptions, px, size,
};
use gpui_platform::application;
use ui::metrics::{WINDOW_HEIGHT, WINDOW_MIN_HEIGHT, WINDOW_MIN_WIDTH, WINDOW_WIDTH};
use views::Root;

/// 主窗口标题（任务栏 / Alt+Tab 显示，同时用于单实例唤醒查找）
pub const WINDOW_TITLE: &str = "Zwico";

fn main() {
    // 单实例保护：已有实例在运行时唤醒其主窗口，当前进程直接退出
    if single::is_second_instance() {
        single::wake_existing(WINDOW_TITLE);
        return;
    }

    application().with_assets(assets::Assets).run(|cx: &mut App| {
        // 关闭窗口 = 隐藏到托盘，只有托盘菜单「退出」才会真正结束进程
        cx.set_quit_mode(QuitMode::Explicit);
        actions::bind_keys(cx);

        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(WINDOW_TITLE.into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                window_min_size: Some(size(px(WINDOW_MIN_WIDTH), px(WINDOW_MIN_HEIGHT))),
                app_id: Some(paths::APP_IDENTIFIER.to_string()),
                ..Default::default()
            },
            |window, cx| {
                let viewport = window.viewport_size();
                let app = state::init(cx, (viewport.width.as_f32(), viewport.height.as_f32()));
                let root = cx.new(|cx| Root::new(app, window, cx));

                // 记录主窗口句柄；Alt+F4 / 任务栏关闭同样走「隐藏到托盘」
                let handle = window.window_handle();
                state::window::install(cx, handle, window);
                state::window::disable_maximize(window);
                window.on_window_should_close(cx, |window, cx| {
                    state::window::hide_to_tray(window, cx);
                    false
                });

                // 初始焦点落在根视图，保证全局快捷键生效
                let focus = root.read(cx).root_focus();
                window.defer(cx, move |window, cx| {
                    window.focus(&focus, cx);
                });
                root
            },
        );
        opening.detach_and_log_err(cx);
        tray::install(cx);
        cx.activate(true);
    });
}
