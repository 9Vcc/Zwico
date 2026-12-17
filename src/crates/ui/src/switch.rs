//! 开关：32×18 轨道 + 12×12 滑块。
//!
//! 选中态刻意做「轻」：浅底 + 强调色滑块（而不是实心强调底），
//! 避免与卡片里的主按钮争夺视觉焦点（与旧版 CSS 约定一致）。

use gpui::prelude::*;
use gpui::{App, ClickEvent, ElementId, IntoElement, RenderOnce, SharedString, Window, div, px, relative};

use crate::theme::ActiveTheme as _;
use crate::tooltip::{self, Tip};

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    label: SharedString,
    tooltip: Option<Tip>,
    on_click: Option<Click>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>, checked: bool, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            checked,
            label: label.into(),
            tooltip: None,
            on_click: None,
        }
    }

    pub fn tooltip(mut self, tip: Tip) -> Self {
        self.tooltip = Some(tip);
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = *cx.theme();
        let checked = self.checked;
        let track_bg = if checked { t.accent_soft } else { t.bg_input };
        let track_border = if checked { t.accent_border } else { t.stroke_strong };
        let thumb_color = if checked { t.accent } else { t.text_weak };
        let thumb_left = if checked { 16.0 } else { 2.0 };
        let label_color = t.text_dim;

        let row = div()
            .id(self.id)
            .group("switch")
            .flex()
            .items_center()
            .gap(px(9.0))
            .px(px(2.0))
            .py(px(5.0))
            .cursor_pointer()
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(32.0))
                    .h(px(18.0))
                    .rounded_full()
                    .border_1()
                    .border_color(track_border)
                    .bg(track_bg)
                    .child(
                        div()
                            .absolute()
                            .top(px(2.0))
                            .left(px(thumb_left))
                            .w(px(12.0))
                            .h(px(12.0))
                            .rounded_full()
                            .bg(thumb_color),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(relative(1.33))
                    .text_color(label_color)
                    .group_hover("switch", |style| style.text_color(t.text))
                    .child(self.label),
            )
            .when_some(self.on_click, |row, handler| {
                row.on_click(move |event, window, cx| handler(event, window, cx))
            });
        match self.tooltip {
            Some(tip) => tooltip::attach(row, tip),
            None => row,
        }
    }
}
