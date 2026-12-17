//! 持久化配置：`%APPDATA%\dev.qoder.rsicon\config.json`。
//!
//! 取代旧版的 WebView `localStorage`；字段与默认值保持一致，缺失字段回退默认值。
//! 面板尺寸在读取时按当前窗口重新夹紧（配置存的是上次窗口尺寸下拖出来的值）。

use std::collections::BTreeMap;
use std::path::PathBuf;

use logic::icon::IconMode;
use serde::{Deserialize, Serialize};
use ui::metrics;
use ui::ThemeKind;

/// 配置持久化结构
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub theme: ThemeKind,
    pub mode: IconMode,
    pub custom_dir: String,
    pub clear_cache: bool,
    pub restart_explorer: bool,
    /// 扩展名 → 逐项指定的 .ico 路径
    pub per_extension: BTreeMap<String, String>,
    pub sidebar_width: f32,
    pub log_height: f32,
    pub log_collapsed: bool,
    /// 界面语言：auto = 跟随系统
    pub lang: i18n::LangPref,
    /// 启动时自动应用图标（默认关闭）
    pub startup_apply: bool,
    /// 启动时刷新系统图标缓存（默认关闭）
    pub startup_refresh_cache: bool,
    /// 关注列表：常用扩展名
    pub watched: Vec<String>,
    /// 主界面是否只显示关注项
    pub watched_only: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            mode: IconMode::System,
            custom_dir: String::new(),
            clear_cache: true,
            restart_explorer: false,
            per_extension: BTreeMap::new(),
            sidebar_width: metrics::SIDEBAR_DEFAULT,
            log_height: metrics::LOG_DEFAULT,
            log_collapsed: false,
            lang: i18n::LangPref::Auto,
            startup_apply: false,
            startup_refresh_cache: false,
            watched: Vec::new(),
            watched_only: false,
        }
    }
}

impl Config {
    /// 读取配置（文件不存在 / 损坏时回落到默认值），并按当前视口夹紧面板尺寸
    pub fn load(viewport_width: f32, viewport_height: f32) -> Self {
        let mut config = paths::config_path()
            .ok()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<Config>(&text).ok())
            .unwrap_or_default();
        config.sidebar_width = clamp_sidebar_width(config.sidebar_width, viewport_width);
        config.log_height = clamp_log_height(config.log_height, viewport_height);
        config
    }

    /// 写回配置文件（失败静默：配置写不进去不影响功能）
    pub fn save(&self) {
        let Ok(path) = paths::config_path() else { return };
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = write_atomic(&path, json);
        }
    }

    /// 按窗口视口重新夹紧面板尺寸；返回是否有变化
    pub fn clamp_panel_sizes(&mut self, viewport_width: f32, viewport_height: f32) -> bool {
        let sidebar = clamp_sidebar_width(self.sidebar_width, viewport_width);
        let log = clamp_log_height(self.log_height, viewport_height);
        let changed = sidebar != self.sidebar_width || log != self.log_height;
        self.sidebar_width = sidebar;
        self.log_height = log;
        changed
    }
}

/// 先写临时文件再改名，避免写到一半损坏配置
fn write_atomic(path: &PathBuf, content: String) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, content)?;
    std::fs::rename(&tmp, path)
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

/// 把期望的侧栏宽度夹到「合法区间 ∩ 窗口宽度允许的上限」
pub fn clamp_sidebar_width(desired: f32, viewport_width: f32) -> f32 {
    let safe_viewport = finite_or(
        viewport_width,
        metrics::SIDEBAR_MAX + metrics::CONTENT_MIN,
    );
    let upper = metrics::SIDEBAR_MIN.max(
        metrics::SIDEBAR_MAX.min(safe_viewport - metrics::CONTENT_MIN),
    );
    let value = finite_or(desired, metrics::SIDEBAR_DEFAULT);
    value.clamp(metrics::SIDEBAR_MIN, upper).round()
}

/// 把期望的日志高度夹到「合法区间 ∩ 窗口高度允许的上限」
pub fn clamp_log_height(desired: f32, viewport_height: f32) -> f32 {
    let safe_viewport = finite_or(viewport_height, metrics::LOG_MAX + metrics::MAIN_MIN);
    let upper = metrics::LOG_MIN.max(
        metrics::LOG_MAX.min(safe_viewport - metrics::MAIN_MIN - metrics::CHROME_HEIGHT),
    );
    let value = finite_or(desired, metrics::LOG_DEFAULT);
    value.clamp(metrics::LOG_MIN, upper).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_clamp_matches_layout_rules() {
        assert_eq!(clamp_sidebar_width(100.0, 960.0), 200.0);
        assert_eq!(clamp_sidebar_width(999.0, 960.0), 420.0);
        // 窗口太窄时给内容区至少留 380
        assert_eq!(clamp_sidebar_width(420.0, 700.0), 320.0);
        assert_eq!(clamp_sidebar_width(f32::NAN, 960.0), 288.0);
    }

    #[test]
    fn log_clamp_matches_layout_rules() {
        assert_eq!(clamp_log_height(10.0, 720.0), 72.0);
        assert_eq!(clamp_log_height(999.0, 720.0), 404.0);
        assert_eq!(clamp_log_height(420.0, 560.0), 244.0);
        assert_eq!(clamp_log_height(f32::INFINITY, 720.0), 150.0);
    }

    #[test]
    fn config_roundtrip_and_defaults() {
        let mut config = Config {
            custom_dir: r"C:\icons".into(),
            watched: vec!["rs".into(), "py".into()],
            ..Config::default()
        };
        config.per_extension.insert("py".into(), r"C:\py.ico".into());
        let json = serde_json::to_string(&config).unwrap();
        let parsed: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.custom_dir, config.custom_dir);
        assert_eq!(parsed.theme, ThemeKind::Dark);
        assert!(parsed.clear_cache);
        assert_eq!(parsed.sidebar_width, 288.0);
        // 缺失字段回退默认
        let sparse: Config = serde_json::from_str(r#"{"theme":"light","mode":"custom"}"#).unwrap();
        assert_eq!(sparse.theme, ThemeKind::Light);
        assert_eq!(sparse.mode, IconMode::Custom);
        assert!(sparse.clear_cache);
        assert_eq!(sparse.lang, i18n::LangPref::Auto);
    }
}
