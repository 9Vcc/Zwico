//! 徽标：圆角胶囊 `.pill`（2px 9px / 11px）与小号 `.tag`（1px 6px / 10.5px）。
//!
//! 语义色按 `-soft` 底 / `-border` 边 / 主色文字成对使用（见 [`crate::theme::Theme::tone`]）。

use gpui::prelude::*;
use gpui::{App, IntoElement, RenderOnce, SharedString, Window, div, px, relative, svg};

use crate::theme::ActiveTheme as _;

/// 标签色调
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Info,
    Warn,
    Danger,
    #[default]
    Muted,
}

/// 胶囊徽标 `.pill`
#[derive(IntoElement)]
pub struct Pill {
    tone: Tone,
    label: SharedString,
}

impl Pill {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            tone: Tone::Muted,
            label: label.into(),
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

impl RenderOnce for Pill {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (fg, bg, border) = cx.theme().tone(self.tone);
        div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .whitespace_nowrap()
            .rounded_full()
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_color(fg)
            .px(px(9.0))
            .py(px(2.0))
            .text_size(px(11.0))
            .line_height(relative(1.33))
            .child(self.label)
    }
}

/// 列表行内的小标签 `.tag`（可带前置图标）
#[derive(IntoElement)]
pub struct Tag {
    tone: Tone,
    label: SharedString,
    icon: Option<SharedString>,
    icon_size: f32,
}

impl Tag {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            tone: Tone::Muted,
            label: label.into(),
            icon: None,
            icon_size: 10.0,
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn icon(mut self, path: impl Into<SharedString>, size: f32) -> Self {
        self.icon = Some(path.into());
        self.icon_size = size;
        self
    }
}

impl RenderOnce for Tag {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (fg, bg, border) = cx.theme().tone(self.tone);
        div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .whitespace_nowrap()
            .flex_none()
            .rounded_full()
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_color(fg)
            .px(px(6.0))
            .py(px(1.0))
            .text_size(px(10.5))
            .line_height(relative(1.33))
            .when_some(self.icon, |el, path| {
                el.child(svg().path(path).size(px(self.icon_size)).flex_none())
            })
            .child(self.label)
    }
}
