//! 快捷键绑定：全局动作（根视图上下文）+ 输入框编辑动作（TextInput 上下文）。

use gpui::{App, KeyBinding};
use state::actions::{
    Confirm, Escape, HideWindow, MenuDown, MenuUp, MinimizeWindow, ReloadList, SelectAllVisible,
    UndoLast,
};
use ui::input;

/// 根视图的键上下文（见 `views::Root`）
const ROOT: &str = "Zwico";
/// 不在输入框里时的根视图上下文
const NOT_TYPING: &str = "Zwico && !TextInput";

pub fn bind_keys(cx: &mut App) {
    let mut bindings = vec![
        // 与旧版一致：输入框聚焦时 Ctrl+A / Ctrl+Z / Esc / Enter 交给输入框，Ctrl+R 仍重载
        KeyBinding::new("ctrl-a", SelectAllVisible, Some(NOT_TYPING)),
        KeyBinding::new("ctrl-z", UndoLast, Some(NOT_TYPING)),
        KeyBinding::new("ctrl-r", ReloadList, Some(ROOT)),
        KeyBinding::new("escape", Escape, Some(NOT_TYPING)),
        KeyBinding::new("enter", Confirm, Some(NOT_TYPING)),
        KeyBinding::new("up", MenuUp, Some(NOT_TYPING)),
        KeyBinding::new("down", MenuDown, Some(NOT_TYPING)),
        // 备用窗口动作绑定（标题栏按钮直接调 window 方法，这里保证动作有键位覆盖）
        KeyBinding::new("alt-f4", HideWindow, Some(ROOT)),
        KeyBinding::new("ctrl-m", MinimizeWindow, Some(ROOT)),
    ];
    bindings.extend(input::bindings());
    cx.bind_keys(bindings);
}
