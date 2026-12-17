//! 设计系统与通用 GPUI 控件（不持有业务状态）。
//!
//! 颜色、圆角、字号全部来自 [`theme::Theme`] 与 [`metrics`]，与旧版 `styles.css` 的
//! CSS 变量逐值对应（深 / 浅两套）。

pub mod button;
pub mod card;
pub mod icons;
pub mod image;
pub mod input;
pub mod metrics;
pub mod scrollbar;
pub mod pill;
pub mod spinner;
pub mod switch;
pub mod theme;
pub mod toast;
pub mod tooltip;

pub use button::{Button, ButtonVariant};
pub use card::Card;
pub use pill::{Pill, Tag, Tone};
pub use spinner::Spinner;
pub use switch::Switch;
pub use theme::{ActiveTheme, Theme, ThemeKind};
pub use toast::{ToastItem, ToastTone};
