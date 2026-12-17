//! 主题：深 / 浅两套配色，取值与旧版 `styles.css` 的 CSS 变量逐项对应。
//!
//! 组件只通过 `cx.theme()` 取色，不写死颜色（与 CSS 里「组件只引用变量」的约定一致）。

use gpui::{App, BoxShadow, Global, Hsla, Rgba, px, rgb, rgba};
use serde::{Deserialize, Serialize};

use crate::pill::Tone;

/// 主题类型
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKind {
    #[default]
    Dark,
    Light,
}

impl ThemeKind {
    pub fn toggled(self) -> Self {
        match self {
            ThemeKind::Dark => ThemeKind::Light,
            ThemeKind::Light => ThemeKind::Dark,
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            ThemeKind::Dark => "dark",
            ThemeKind::Light => "light",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "dark" => Some(ThemeKind::Dark),
            "light" => Some(ThemeKind::Light),
            _ => None,
        }
    }
}

/// 配色表（`Rgba` 由 0xRRGGBB / 0xRRGGBBAA 直接构造，和 CSS 变量同值）
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub kind: ThemeKind,
    pub bg: Rgba,
    pub bg_elevated: Rgba,
    pub bg_panel: Rgba,
    pub bg_input: Rgba,
    pub bg_hover: Rgba,
    pub stroke: Rgba,
    pub stroke_strong: Rgba,
    pub text: Rgba,
    pub text_dim: Rgba,
    pub text_weak: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_soft: Rgba,
    pub accent_border: Rgba,
    pub ok: Rgba,
    pub ok_soft: Rgba,
    pub ok_border: Rgba,
    pub warn: Rgba,
    pub warn_soft: Rgba,
    pub warn_border: Rgba,
    pub danger: Rgba,
    pub danger_soft: Rgba,
    pub danger_border: Rgba,
    pub info: Rgba,
    pub info_soft: Rgba,
    pub info_border: Rgba,
    pub disabled_bg: Rgba,
    pub disabled_fg: Rgba,
    pub overlay: Rgba,
    pub shadow: Rgba,
    /// 固定纯白（主按钮文字、选中勾等，不随主题变化）
    pub white: Rgba,
}

impl Theme {
    pub fn for_kind(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Dark => Self::dark(),
            ThemeKind::Light => Self::light(),
        }
    }

    fn dark() -> Self {
        Self {
            kind: ThemeKind::Dark,
            bg: rgb(0x0f1115),
            bg_elevated: rgb(0x15181e),
            bg_panel: rgb(0x1a1d24),
            bg_input: rgb(0x0c0e12),
            bg_hover: rgb(0x22262e),
            stroke: rgb(0x262b34),
            stroke_strong: rgb(0x363d49),
            text: rgb(0xe6e8ec),
            text_dim: rgb(0x9aa3b0),
            text_weak: rgb(0x6b7482),
            accent: rgb(0x4a86f7),
            accent_hover: rgb(0x5f94f8),
            accent_soft: rgba(0x4a86f724),
            accent_border: rgba(0x4a86f773),
            ok: rgb(0x3fae6e),
            ok_soft: rgba(0x3fae6e24),
            ok_border: rgba(0x3fae6e66),
            warn: rgb(0xd99a3c),
            warn_soft: rgba(0xd99a3c24),
            warn_border: rgba(0xd99a3c6b),
            danger: rgb(0xe05a4f),
            danger_soft: rgba(0xe05a4f24),
            danger_border: rgba(0xe05a4f6b),
            info: rgb(0x4aa8c8),
            info_soft: rgba(0x4aa8c824),
            info_border: rgba(0x4aa8c866),
            disabled_bg: rgb(0x232a36),
            disabled_fg: rgb(0x5d6675),
            overlay: rgba(0x06080c9e),
            shadow: rgba(0x00000073),
            white: rgb(0xffffff),
        }
    }

    fn light() -> Self {
        Self {
            kind: ThemeKind::Light,
            bg: rgb(0xf5f6f9),
            bg_elevated: rgb(0xffffff),
            bg_panel: rgb(0xffffff),
            bg_input: rgb(0xffffff),
            bg_hover: rgb(0xeef0f5),
            stroke: rgb(0xe4e7ee),
            stroke_strong: rgb(0xccd3df),
            text: rgb(0x1c1f26),
            text_dim: rgb(0x5a6272),
            text_weak: rgb(0x8b93a3),
            accent: rgb(0x2f6fe0),
            accent_hover: rgb(0x2a63c9),
            accent_soft: rgba(0x2f6fe01a),
            accent_border: rgba(0x2f6fe066),
            ok: rgb(0x2f9159),
            ok_soft: rgba(0x2f91591a),
            ok_border: rgba(0x2f915957),
            warn: rgb(0xb57a1f),
            warn_soft: rgba(0xb57a1f1a),
            warn_border: rgba(0xb57a1f57),
            danger: rgb(0xcc4438),
            danger_soft: rgba(0xcc443817),
            danger_border: rgba(0xcc443857),
            info: rgb(0x2b7f9c),
            info_soft: rgba(0x2b7f9c1a),
            info_border: rgba(0x2b7f9c52),
            disabled_bg: rgb(0xe8ebf1),
            disabled_fg: rgb(0xa3aab8),
            overlay: rgba(0x1c1f2652),
            shadow: rgba(0x1c1f3829),
            white: rgb(0xffffff),
        }
    }

    /// 语义色三件套（前景 / 浅底 / 描边）
    pub fn tone(&self, tone: Tone) -> (Rgba, Rgba, Rgba) {
        match tone {
            Tone::Ok => (self.ok, self.ok_soft, self.ok_border),
            Tone::Info => (self.info, self.info_soft, self.info_border),
            Tone::Warn => (self.warn, self.warn_soft, self.warn_border),
            Tone::Danger => (self.danger, self.danger_soft, self.danger_border),
            Tone::Muted => (self.text_weak, self.bg_hover, self.stroke),
        }
    }

    /// 浮层阴影：`0 14px 36px <shadow>`
    pub fn pop_shadow(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow::new(px(0.), px(14.), Hsla::from(self.shadow))
                .blur_radius(px(36.))
                .spread_radius(px(0.)),
        ]
    }

    /// 初始化主题（设置全局，由 state 在主题变化时调用）
    pub fn init(kind: ThemeKind, cx: &mut App) {
        cx.set_global(ThemeGlobal(Self::for_kind(kind)));
    }
}

struct ThemeGlobal(Theme);

impl Global for ThemeGlobal {}

/// 取当前主题：组件里用 `cx.theme()` / `window.theme()` 之外的上下文
pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        &self.global::<ThemeGlobal>().0
    }
}
