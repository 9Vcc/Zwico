//! 浮层提示条（Toast）：左侧 3px 色条 + 文字，点击关闭。
//!
//! 容器只负责样式；定位、自动消失与点击由 `views` 的浮层栈负责。

use gpui::prelude::*;
use gpui::{App, IntoElement, RenderOnce, SharedString, Window, div, px, relative};

use crate::metrics::RADIUS_SM;
use crate::theme::ActiveTheme as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTone {
    Ok,
    Info,
    Warn,
    Danger,
}

#[derive(IntoElement)]
pub struct ToastItem {
    tone: ToastTone,
    text: SharedString,
}

impl ToastItem {
    pub fn new(tone: ToastTone, text: impl Into<SharedString>) -> Self {
        Self {
            tone,
            text: text.into(),
        }
    }
}

impl RenderOnce for ToastItem {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = *cx.theme();
        let bar = match self.tone {
            ToastTone::Ok => t.ok,
            ToastTone::Info => t.accent,
            ToastTone::Warn => t.warn,
            ToastTone::Danger => t.danger,
        };
        div()
            .flex()
            .items_stretch()
            .overflow_hidden()
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(t.stroke_strong)
            .bg(t.bg_panel)
            .text_color(t.text)
            .shadow(t.pop_shadow())
            .child(div().w(px(3.0)).flex_none().bg(bar))
            .child(
                div()
                    .px(px(12.0))
                    .py(px(9.0))
                    .text_size(px(12.5))
                    .line_height(relative(1.5))
                    .child(self.text),
            )
    }
}
