//! 度量常量：字号、圆角、字体族。数值与旧版 `styles.css` 一一对应。

/// 主圆角（卡片 / 对话框容器外沿）
pub const RADIUS: f32 = 10.0;
/// 小圆角（按钮 / 输入框 / 徽标 / 浮层）
pub const RADIUS_SM: f32 = 7.0;
/// 对话框圆角
pub const RADIUS_DIALOG: f32 = 12.0;

/// 界面字体（中文由 DirectWrite 系统回退到微软雅黑）
pub const FONT_UI: &str = "Segoe UI";
/// 等宽字体（扩展名、ProgID、日志）
pub const FONT_MONO: &str = "Cascadia Mono";

/// 正文基准字号
pub const FONT_SIZE: f32 = 13.0;
/// 行高倍数（约等于 Segoe UI `line-height: normal`）
pub const LINE_NORMAL: f32 = 1.33;

/// 窗口默认尺寸
pub const WINDOW_WIDTH: f32 = 960.0;
pub const WINDOW_HEIGHT: f32 = 720.0;
pub const WINDOW_MIN_WIDTH: f32 = 780.0;
pub const WINDOW_MIN_HEIGHT: f32 = 560.0;

/// 面板尺寸边界（与旧版 `lib/layout.ts` 一致）
pub const SIDEBAR_MIN: f32 = 200.0;
pub const SIDEBAR_MAX: f32 = 420.0;
pub const SIDEBAR_DEFAULT: f32 = 288.0;
pub const CONTENT_MIN: f32 = 380.0;
pub const LOG_MIN: f32 = 72.0;
pub const LOG_MAX: f32 = 420.0;
pub const LOG_DEFAULT: f32 = 150.0;
pub const MAIN_MIN: f32 = 260.0;
pub const CHROME_HEIGHT: f32 = 56.0;
/// 拖拽条厚度（CSS 里 6px）
pub const RESIZER: f32 = 6.0;
