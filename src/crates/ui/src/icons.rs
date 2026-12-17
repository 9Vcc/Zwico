//! 内嵌 SVG 图标资源：`svg().path(icons::CHECK)` 的路径都从这里提供。
//!
//! 图标沿用旧版内联 SVG 的几何（16×16 网格、1.5px 描边、`currentColor` 着色），
//! 因此颜色由 GPUI 的 `text_color` 决定。

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

pub const ALERT: &str = "icons/alert.svg";
pub const BACK: &str = "icons/back.svg";
pub const CHECK: &str = "icons/check.svg";
pub const CHEVRON_DOWN: &str = "icons/chevron-down.svg";
pub const CHEVRON_RIGHT: &str = "icons/chevron-right.svg";
pub const CLOSE: &str = "icons/close.svg";
pub const COPY: &str = "icons/copy.svg";
pub const DOWNLOAD: &str = "icons/download.svg";
pub const FOLDER: &str = "icons/folder.svg";
pub const GEAR: &str = "icons/gear.svg";
pub const GRIP: &str = "icons/grip.svg";
pub const LOADER: &str = "icons/loader-circle.svg";
pub const MAXIMIZE: &str = "icons/maximize.svg";
pub const MINIMIZE: &str = "icons/minimize.svg";
pub const PALETTE: &str = "icons/palette.svg";
pub const PLUS: &str = "icons/plus.svg";
pub const REFRESH: &str = "icons/refresh.svg";
pub const RESTORE: &str = "icons/restore.svg";
pub const SEARCH: &str = "icons/search.svg";
pub const SHAPES: &str = "icons/shapes.svg";
pub const SHARE: &str = "icons/share.svg";
pub const STAR: &str = "icons/star.svg";
pub const TRASH: &str = "icons/trash.svg";
pub const UNDO: &str = "icons/undo.svg";
pub const UPLOAD: &str = "icons/upload.svg";
pub const WAND: &str = "icons/wand.svg";

const ICONS: &[(&str, &str)] = &[
    (ALERT, include_str!("../../../assets/icons/alert.svg")),
    (BACK, include_str!("../../../assets/icons/back.svg")),
    (CHECK, include_str!("../../../assets/icons/check.svg")),
    (
        CHEVRON_DOWN,
        include_str!("../../../assets/icons/chevron-down.svg"),
    ),
    (
        CHEVRON_RIGHT,
        include_str!("../../../assets/icons/chevron-right.svg"),
    ),
    (CLOSE, include_str!("../../../assets/icons/close.svg")),
    (COPY, include_str!("../../../assets/icons/copy.svg")),
    (DOWNLOAD, include_str!("../../../assets/icons/download.svg")),
    (FOLDER, include_str!("../../../assets/icons/folder.svg")),
    (GEAR, include_str!("../../../assets/icons/gear.svg")),
    (GRIP, include_str!("../../../assets/icons/grip.svg")),
    (LOADER, include_str!("../../../assets/icons/loader-circle.svg")),
    (MAXIMIZE, include_str!("../../../assets/icons/maximize.svg")),
    (MINIMIZE, include_str!("../../../assets/icons/minimize.svg")),
    (PALETTE, include_str!("../../../assets/icons/palette.svg")),
    (PLUS, include_str!("../../../assets/icons/plus.svg")),
    (REFRESH, include_str!("../../../assets/icons/refresh.svg")),
    (RESTORE, include_str!("../../../assets/icons/restore.svg")),
    (SEARCH, include_str!("../../../assets/icons/search.svg")),
    (SHAPES, include_str!("../../../assets/icons/shapes.svg")),
    (SHARE, include_str!("../../../assets/icons/share.svg")),
    (STAR, include_str!("../../../assets/icons/star.svg")),
    (TRASH, include_str!("../../../assets/icons/trash.svg")),
    (UNDO, include_str!("../../../assets/icons/undo.svg")),
    (UPLOAD, include_str!("../../../assets/icons/upload.svg")),
    (WAND, include_str!("../../../assets/icons/wand.svg")),
];

/// 嵌入式图标资源表（作为 GPUI `AssetSource`）
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, svg)| Cow::Borrowed(svg.as_bytes())))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::new_static(name))
            .collect())
    }
}
