//! 应用状态（GPUI 实体）与异步编排。
//!
//! - [`config`]：`config.json` 读写与面板尺寸夹紧
//! - [`actions`]：全局动作定义（快捷键派发目标）
//! - [`window`]：主窗口隐藏到托盘 / 从托盘呼出
//! - [`app`]：`AppState` 实体与同步状态操作
//! - `ops_impl`：后台执行器上的异步动作（加载 / 写入 / 扫描 / 对话框…）

pub mod actions;
pub mod app;
pub mod config;
mod ops_impl;
pub mod window;

pub use app::{
    AppState, AppView, CHANNELS, DialogKind, LANG_KEYS, LANGS, MenuAction, MenuItem, MenuState,
    Progress, SelectKind, Stats, SvgIcoState, Toast,
};
pub use config::Config;

use gpui::{App, AppContext as _, Entity, Global};

struct Installed(Entity<AppState>);

impl Global for Installed {}

/// 创建全局应用状态（读取配置、初始化主题与语言）并开始 bootstrap
pub fn init(cx: &mut App, viewport: (f32, f32)) -> Entity<AppState> {
    let entity = cx.new(|cx| AppState::new(cx, viewport));
    entity.update(cx, |state, cx| state.start(cx));
    cx.set_global(Installed(entity.clone()));
    entity
}

/// 全局唯一的应用状态实体
pub fn app(cx: &App) -> Entity<AppState> {
    cx.global::<Installed>().0.clone()
}
