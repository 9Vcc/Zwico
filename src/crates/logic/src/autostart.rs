//! 开机自启动：写入 / 清除当前用户启动项（HKCU Run）。
//!
//! 状态以系统为准、不存应用配置：启动时直接读启动项，开关切换即写 / 删。

use crate::registry;
use crate::text::encoded;

/// HKCU 根相对路径（不是 `Software\Classes` 下的键）
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// 启动项名称
const VALUE_NAME: &str = "Zwico";

/// 开机自启动是否已启用（存在且非空的启动项）
pub fn is_enabled() -> bool {
    registry::get_named_value(RUN_KEY, VALUE_NAME)
        .ok()
        .flatten()
        .is_some_and(|value| !value.trim().is_empty())
}

/// 启用 / 禁用开机自启动
pub fn set_enabled(enable: bool) -> Result<(), String> {
    let result = if enable {
        let exe = std::env::current_exe()
            .map_err(|err| encoded("back.autostartFailed", &[err.to_string()]))?;
        let command = format!("\"{}\"", exe.display());
        registry::set_named_value(RUN_KEY, VALUE_NAME, &command)
    } else {
        registry::remove_named_value(RUN_KEY, VALUE_NAME)
    };
    result.map_err(|err| encoded("back.autostartFailed", &[err.to_string()]))
}
