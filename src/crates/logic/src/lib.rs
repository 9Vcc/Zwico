//! 纯逻辑核心（不依赖 GPUI）：注册表 / 通道检测 / 关联枚举 / 图标写入 / 渲染 / 刷新 /
//! 应用注册 / 撤销 / 预设 / SVG 转 ICO / 自动启动。
//!
//! 这一层要么是纯函数，要么直接操作 HKCU 注册表与文件系统；由 `state` 放进 GPUI 的
//! 后台执行器调用，避免阻塞界面线程。

pub mod association;
pub mod autostart;
pub mod clock;
pub mod icon;
pub mod icon_info;
pub mod iconrender;
pub mod ops;
pub mod presets;
pub mod refresh;
pub mod register;
pub mod registry;
pub mod svg_ico;
pub mod text;
pub mod undo;
pub mod zed;
