//! 卡片容器：`.card`（面板底 + 1px 描边 + 10px 圆角 + 内边距 10/12/11）。

use gpui::prelude::*;
use gpui::{
    AnyElement, App, FontWeight, IntoElement, RenderOnce, SharedString, Window, div, px, relative,
};

use crate::metrics::RADIUS;
use crate::theme::ActiveTheme as _;

#[derive(IntoElement)]
pub struct Card {
    title: SharedString,
    hint: Option<SharedString>,
    action: Option<AnyElement>,
    children: Vec<AnyElement>,
}

impl Card {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            hint: None,
            action: None,
            children: Vec::new(),
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children
            .extend(children.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl RenderOnce for Card {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = *cx.theme();
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .border_1()
            .border_color(t.stroke)
            .rounded(px(RADIUS))
            .bg(t.bg_panel)
            .pt(px(10.0))
            .pb(px(11.0))
            .px(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(relative(1.33))
                            .text_color(t.text)
                            .child(self.title),
                    )
                    .when_some(self.action, |head, action| head.child(action)),
            )
            .when_some(self.hint, |card, hint| {
                card.child(
                    div()
                        .text_size(px(11.5))
                        .line_height(relative(1.55))
                        .text_color(t.text_weak)
                        .child(hint),
                )
            })
            .children(self.children)
    }
}
