//! 自绘滚动条：与旧版 CSS 滚动条同样的观感（9px 轨道内 5px 圆角滑块）。
//!
//! 画在滚动容器右侧的浮层里，内容随 `ScrollHandle` 的偏移实时变化；
//! 不拦截鼠标（滚轮与内容交互照旧），仅负责显示位置。

use gpui::prelude::*;
use gpui::{
    App, Bounds, Corners, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Rgba, ScrollHandle, Style, Window, fill, point, px, relative, size,
};

/// 滚动条浮层（放进 `relative` 容器里作为最后一个子项）
pub fn overlay(handle: &ScrollHandle, thumb: Rgba) -> impl IntoElement {
    gpui::div()
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(px(9.0))
        .child(ScrollbarElement {
            handle: handle.clone(),
            thumb,
        })
}

pub struct ScrollbarElement {
    handle: ScrollHandle,
    thumb: Rgba,
}

impl Element for ScrollbarElement {
    type RequestLayoutState = ();
    type PrepaintState = Bounds<Pixels>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = relative(1.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _state: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        bounds
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _state: &mut Self::RequestLayoutState,
        strip: &mut Self::PrepaintState,
        window: &mut Window,
        _cx: &mut App,
    ) {
        let max = self.handle.max_offset().y.as_f32();
        if max <= 0.0 {
            return;
        }
        let viewport_h = strip.size.height.as_f32();
        if viewport_h <= 0.0 {
            return;
        }
        let content_h = viewport_h + max;
        let thumb_h = (viewport_h * viewport_h / content_h).clamp(20.0_f32.min(viewport_h), viewport_h);
        let offset = (-self.handle.offset().y.as_f32()).clamp(0.0, max);
        let travel = (viewport_h - thumb_h).max(0.0);
        let top = strip.top().as_f32() + travel * (offset / max);
        let thumb_bounds = Bounds::new(
            point(strip.right() - px(7.0), px(top)),
            size(px(5.0), px(thumb_h)),
        );
        let mut quad = fill(thumb_bounds, self.thumb);
        quad.corner_radii = Corners::all(px(4.0));
        window.paint_quad(quad);
    }
}
