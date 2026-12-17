//! 加载指示：旋转的缺口圆环（`loader-circle.svg` + GPUI 动画）。

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, App, ElementId, IntoElement, Pixels, RenderOnce, Rgba,
    Transformation, Window, percentage, px, svg,
};

use crate::icons;
use crate::theme::ActiveTheme as _;

/// 转动一圈的时长（旧版 CSS：0.7s；整圈 30 步足够顺滑）
const TURN: Duration = Duration::from_millis(700);
const STEPS: usize = 21;

#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    size: Pixels,
    color: Option<Rgba>,
}

impl Spinner {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: px(14.0),
            color: None,
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for Spinner {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or(cx.theme().accent);
        svg()
            .path(icons::LOADER)
            .size(self.size)
            .flex_none()
            .text_color(color)
            .with_animation(
                self.id,
                Animation::new(TURN).repeat_synced().with_steps(STEPS),
                |icon, turned| icon.with_transformation(Transformation::rotate(percentage(turned))),
            )
    }
}
