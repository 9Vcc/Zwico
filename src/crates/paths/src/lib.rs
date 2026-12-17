//! 应用数据目录与默认图标目录探测。
//!
//! 数据目录沿用 Tauri 版的标识符 `dev.qoder.rsicon`（`%APPDATA%\dev.qoder.rsicon`），
//! 老版本留下的 `undo.json` 可以直接继续使用。

use std::path::PathBuf;

use anyhow::{Context as _, Result};

/// 应用标识符（同时是 `%APPDATA%` 下的目录名）
pub const APP_IDENTIFIER: &str = "dev.qoder.rsicon";
/// 界面配置文件名（应用数据目录下）
pub const CONFIG_FILE: &str = "config.json";
/// 撤销快照文件名（应用数据目录下）
pub const UNDO_FILE: &str = "undo.json";

/// 应用数据目录（不存在时创建）
pub fn app_data_dir() -> Result<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .context("APPDATA is not set")?;
    let dir = base.join(APP_IDENTIFIER);
    std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir)
}

/// 界面配置文件路径
pub fn config_path() -> Result<PathBuf> {
    Ok(app_data_dir()?.join(CONFIG_FILE))
}

/// 撤销快照文件路径
pub fn undo_path() -> Result<PathBuf> {
    Ok(app_data_dir()?.join(UNDO_FILE))
}

/// PNG 图标包装为 ICO 后的缓存目录（`DefaultIcon` 只认 ICO）
pub fn generated_icons_dir() -> Option<PathBuf> {
    app_data_dir().ok().map(|dir| dir.join("generated-icons"))
}

/// 默认自定义图标目录：可执行文件同级的 `icon` 文件夹
///
/// dev 场景的可执行文件在 `target\debug` 下没有 icon，依次尝试 CWD 及其父目录
/// （dev 的 CWD 通常是 `src/crates/zwico` 或仓库根）；都不存在时回退可执行文件同级。
pub fn default_icon_dir() -> String {
    let exe = std::env::current_exe().ok();
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = exe.as_ref().and_then(|exe| exe.parent()) {
        candidates.push(dir.join("icon"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("icon"));
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.join("icon"));
        }
    }
    let fallback = candidates
        .first()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("icon"));
    candidates
        .into_iter()
        .find(|candidate| candidate.is_dir())
        .unwrap_or(fallback)
        .display()
        .to_string()
}

/// 应用版本号（根 `Cargo.toml` 的 workspace.package.version）
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
