//! 自绘提示浮层：取代原生 title 提示，样式与深色 / 浅色主题统一。
//!
//! 位置与显示延迟由 GPUI 的 tooltip 机制托管（贴着指针、越界自动翻转），
//! 内容由 [`TooltipContent`] 渲染：普通文本，或「放大图标 + 标题 + 说明」。

use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyView, App, Context, FontWeight, Render, RenderImage, SharedString, Window,
    div, img, px, relative,
};

use crate::metrics::{FONT_MONO, RADIUS_SM};
use crate::theme::ActiveTheme as _;

/// 悬停显示延迟（旧版 110ms）
pub const SHOW_DELAY: Duration = Duration::from_millis(110);

/// 提示内容
#[derive(Clone, Default)]
pub struct Tip {
    /// 图标放大预览（32×32）
    pub icon: Option<Arc<RenderImage>>,
    /// 标题行（等宽字体，如 `.md`）
    pub title: Option<SharedString>,
    /// 说明文本（支持换行）
    pub text: Option<SharedString>,
}

impl Tip {
    pub fn text(text: impl Into<SharedString>) -> Self {
        Self {
            text: Some(text.into()),
            ..Self::default()
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn icon(mut self, icon: Arc<RenderImage>) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.icon.is_none() && self.title.is_none() && self.text.is_none()
    }
}

/// 提示浮层内容视图
pub struct TooltipContent {
    pub tip: Tip,
}

impl Render for TooltipContent {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = *cx.theme();
        div()
            .max_w(px(340.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(10.0))
            .py(px(7.0))
            .border_1()
            .border_color(t.stroke_strong)
            .rounded(px(RADIUS_SM))
            .bg(t.bg_panel)
            .shadow(t.pop_shadow())
            .when_some(self.tip.icon.clone(), |el, icon| {
                el.child(img(icon).w(px(32.0)).h(px(32.0)).flex_none().rounded(px(3.0)))
            })
            .when(
                self.tip.title.is_some() || self.tip.text.is_some(),
                |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .when_some(self.tip.title.clone(), |body, title| {
                                body.child(
                                    div()
                                        .mb(px(2.0))
                                        .font_family(FONT_MONO)
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .line_height(relative(1.33))
                                        .text_color(t.text)
                                        .whitespace_nowrap()
                                        .child(title),
                                )
                            })
                            .when_some(self.tip.text.clone(), |body, text| {
                                body.child(
                                    div()
                                        .text_size(px(11.5))
                                        .line_height(relative(1.5))
                                        .text_color(t.text_dim)
                                        .child(text),
                                )
                            }),
                    )
                },
            )
    }
}

/// 构造 tooltip 视图（`tooltip` 回调里调用）
pub fn build(tip: Tip, cx: &mut App) -> AnyView {
    cx.new(|_| TooltipContent { tip }).into()
}

/// 给带 id 的元素挂上自绘提示
pub fn attach<E>(element: E, tip: Tip) -> E
where
    E: StatefulInteractiveElement + 'static,
{
    let tip_for_build = tip.clone();
    element
        .tooltip(move |_window, cx| build(tip_for_build.clone(), cx))
        .tooltip_show_delay(SHOW_DELAY)
}
