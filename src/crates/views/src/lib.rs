//! GPUI 视图层：页面、外壳、对话框与浮层（只读 `AppState`，回调驱动状态变更）。
//!
//! 结构对应旧版 React 组件：titlebar / sidebar / content（卡片）/ settings /
//! log_panel / dialogs / overlays，由 `Root` 组合并处理全局动作与面板拖拽。

pub mod content;
pub mod dialogs;
pub mod log_panel;
pub mod overlays;
pub mod root;
pub mod settings;
pub mod sidebar;
pub mod titlebar;

pub use root::Root;

use gpui::prelude::*;
use gpui::{AnyElement, ElementId, IntoElement, ParentElement, SharedString, div};

use logic::icon_info::Tone as LogicTone;
use ui::Tone;
use ui::tooltip::{self, Tip};

/// 逻辑层色调 → UI 色调
pub(crate) fn tone(tone: LogicTone) -> Tone {
    match tone {
        LogicTone::Ok => Tone::Ok,
        LogicTone::Info => Tone::Info,
        LogicTone::Warn => Tone::Warn,
        LogicTone::Danger => Tone::Danger,
        LogicTone::Muted => Tone::Muted,
    }
}

/// 给任意元素包一层「带 id 的提示宿主」（用于徽标 / 标签等需要自带提示的小件）
pub(crate) fn tipped(
    id: ElementId,
    tip: Tip,
    child: impl IntoElement,
) -> AnyElement {
    tooltip::attach(div().id(id).flex().items_center().child(child), tip).into_any_element()
}

/// 元素 id 快捷构造（字符串模板）
pub(crate) fn eid(name: String) -> ElementId {
    ElementId::Name(SharedString::from(name))
}


