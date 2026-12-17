//! 系统托盘：左键显示主窗口；右键菜单 = 显示主窗口 / 退出。
//!
//! 退出时若有写操作进行中，只把主窗口拉回前台让用户看到进度，不直接退出。
//! 托盘菜单文案硬编码中文：托盘属系统级 UI，跟随界面语言需要跨层同步，沿用旧版行为。

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::{App, Global};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

enum TrayEvent {
    Show,
    Quit,
}

/// 保持托盘图标存活（进程退出前不丢弃）
struct TrayHolder {
    _icon: TrayIcon,
}

impl Global for TrayHolder {}

pub fn install(cx: &mut App) {
    let (sender, mut receiver) = mpsc::unbounded::<TrayEvent>();

    let show_item = MenuItem::with_id("show", "显示主窗口", true, None);
    let quit_item = MenuItem::with_id("quit", "退出", true, None);
    let menu = Menu::new();
    if menu.append_items(&[&show_item, &quit_item]).is_err() {
        return;
    }

    let menu_sender = sender.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| match event.id.as_ref() {
        "show" => {
            menu_sender.unbounded_send(TrayEvent::Show).ok();
        }
        "quit" => {
            menu_sender.unbounded_send(TrayEvent::Quit).ok();
        }
        _ => {}
    }));
    let click_sender = sender.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            click_sender.unbounded_send(TrayEvent::Show).ok();
        }
    }));

    let Some(icon) = load_icon() else { return };
    let built = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("Zwico")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build();
    let Ok(tray) = built else { return };
    cx.set_global(TrayHolder { _icon: tray });

    cx.spawn(async move |cx| {
        while let Some(event) = receiver.next().await {
            match event {
                TrayEvent::Show => cx.update(state::window::show_main),
                TrayEvent::Quit => cx.update(|cx| {
                    if logic::ops::is_busy() {
                        state::window::show_main(cx);
                    } else {
                        cx.quit();
                    }
                }),
            }
        }
    })
    .detach();
}

fn load_icon() -> Option<tray_icon::Icon> {
    let data = include_bytes!("../../../assets/tray.png");
    let image = image::load_from_memory(data).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    tray_icon::Icon::from_rgba(image.into_raw(), width, height).ok()
}
