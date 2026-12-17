//! 按钮：对应旧版 `.btn` 系列（默认 / 主操作 / 危险 / 危险实心 / 注意 / 工具 / 激活）。
//!
//! 禁用态一律给显式实色灰（不依赖透明度），悬停仅在可用时生效。

use gpui::prelude::*;
use gpui::{
    div, px, relative, rgba, svg, App, ClickEvent, ElementId, FontWeight, IntoElement,
    RenderOnce, SharedString, Window,
};

use crate::metrics::{FONT_UI, RADIUS_SM};
use crate::spinner::Spinner;
use crate::theme::{ActiveTheme as _, Theme};
use crate::tooltip::{self, Tip};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Default,
    Primary,
    Danger,
    DangerSolid,
    Attention,
    Tool,
    On,
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<SharedString>,
    icon_size: f32,
    variant: ButtonVariant,
    disabled: bool,
    wide: bool,
    mini: bool,
    icon_only: bool,
    tiny: bool,
    dialog: bool,
    spinner: bool,
    tooltip: Option<Tip>,
    on_click: Option<Click>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: Some(label.into()),
            icon: None,
            icon_size: 14.0,
            variant: ButtonVariant::Default,
            disabled: false,
            wide: false,
            mini: false,
            icon_only: false,
            tiny: false,
            dialog: false,
            spinner: false,
            tooltip: None,
            on_click: None,
        }
    }

    /// 纯图标按钮（`.btn--icon`，30×30）
    pub fn icon_only(id: impl Into<ElementId>, icon: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon: Some(icon.into()),
            icon_size: 15.0,
            variant: ButtonVariant::Default,
            disabled: false,
            wide: false,
            mini: false,
            icon_only: true,
            tiny: false,
            dialog: false,
            spinner: false,
            tooltip: None,
            on_click: None,
        }
    }

    pub fn icon(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(path.into());
        self
    }

    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = size;
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn primary(self) -> Self {
        self.variant(ButtonVariant::Primary)
    }

    pub fn danger(self) -> Self {
        self.variant(ButtonVariant::Danger)
    }

    pub fn danger_solid(self) -> Self {
        self.variant(ButtonVariant::DangerSolid)
    }

    pub fn attention(self) -> Self {
        self.variant(ButtonVariant::Attention)
    }

    pub fn tool(self) -> Self {
        self.variant(ButtonVariant::Tool)
    }

    pub fn on(self) -> Self {
        self.variant(ButtonVariant::On)
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub fn mini(mut self) -> Self {
        self.mini = true;
        self
    }

    pub fn tiny(mut self) -> Self {
        self.tiny = true;
        self
    }

    pub fn dialog(mut self) -> Self {
        self.dialog = true;
        self
    }

    pub fn spinner(mut self, spinning: bool) -> Self {
        self.spinner = spinning;
        self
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

fn variant_colors(
    t: &Theme,
    variant: ButtonVariant,
    icon_only: bool,
    tiny: bool,
) -> (gpui::Rgba, gpui::Rgba, gpui::Rgba, gpui::Rgba, gpui::Rgba, gpui::Rgba) {
    if tiny {
        // .btn--tiny：透明底与描边，悬停显示浅底
        return (
            rgba(0x00000000),
            rgba(0x00000000),
            t.text_dim,
            t.bg_hover,
            rgba(0x00000000),
            t.text,
        );
    }
    match variant {
        ButtonVariant::Default => {
            if icon_only {
                // .btn--icon 的默认文字色更暗，悬停变亮
                (
                    t.bg_input,
                    t.stroke_strong,
                    t.text_dim,
                    t.bg_hover,
                    t.text_weak,
                    t.text,
                )
            } else {
                (t.bg_input, t.stroke_strong, t.text, t.bg_hover, t.text_weak, t.text)
            }
        }
        ButtonVariant::Primary => (t.accent, t.accent, t.white, t.accent_hover, t.accent_hover, t.white),
        ButtonVariant::Danger => (
            rgba(0x00000000),
            t.danger_border,
            t.danger,
            t.danger_soft,
            t.danger,
            t.danger,
        ),
        ButtonVariant::DangerSolid => (t.danger, t.danger, t.white, t.danger, t.text_weak, t.white),
        ButtonVariant::Attention => (t.warn_soft, t.warn_border, t.warn, t.warn_soft, t.warn, t.warn),
        ButtonVariant::Tool | ButtonVariant::On => {
            (t.accent_soft, t.accent_border, t.accent, t.accent_soft, t.accent, t.accent)
        }
    }
}

impl RenderOnce for Button {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = *cx.theme();
        let Self {
            id,
            label,
            icon,
            icon_size,
            variant,
            disabled,
            wide,
            mini,
            icon_only,
            tiny,
            dialog,
            spinner,
            tooltip: tip,
            on_click,
        } = self;

        let (mut bg, mut border, mut fg, hover_bg, hover_border, hover_fg) =
            variant_colors(&t, variant, icon_only, tiny);
        if disabled {
            bg = t.disabled_bg;
            border = t.stroke;
            fg = t.disabled_fg;
        }

        let (font_size, pad_x, pad_y) = if mini { (11.5, 8.0, 4.0) } else { (12.5, 10.0, 6.0) };
        let interactive = !disabled;

        let spinner_id = ElementId::Name(SharedString::from(format!("spinner-{id:?}")));

        let mut el = div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_color(fg)
            .font_family(FONT_UI)
            .text_size(px(font_size))
            .line_height(relative(1.33))
            .whitespace_nowrap()
            .when(wide, |el| el.w_full())
            .when(dialog, |el| el.min_w(px(88.0)))
            .when(icon_only, |el| el.w(px(30.0)).h(px(30.0)).p(px(0.0)))
            .when(tiny, |el| el.w(px(22.0)).h(px(22.0)).p(px(0.0)))
            .when(!icon_only && !tiny, |el| el.px(px(pad_x)).py(px(pad_y)))
            .when(matches!(variant, ButtonVariant::Tool), |el| {
                el.font_weight(FontWeight::MEDIUM)
            })
            .when(interactive, |el| {
                el.cursor_pointer().hover(move |style| {
                    style.bg(hover_bg).border_color(hover_border).text_color(hover_fg)
                })
            })
            .when(spinner, |el| {
                el.child(Spinner::new(spinner_id).size(px(if mini { 11.0 } else { 13.0 })))
            })
            .when_some(icon, |el, path| {
                el.child(
                    svg()
                        .path(path)
                        .size(px(icon_size))
                        .flex_none()
                        .text_color(fg),
                )
            })
            .when_some(label, |el, label| el.child(label))
            .when_some(on_click.filter(|_| interactive), |el, handler| {
                el.on_click(move |event, window, cx| handler(event, window, cx))
            });
        if let Some(tip) = tip {
            el = tooltip::attach(el, tip);
        }
        el
    }
}
