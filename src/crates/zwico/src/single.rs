//! 单实例保护：命名互斥体检测第二个进程；已有实例运行时唤醒其主窗口。

use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;

/// 互斥体名（`Local\` 前缀限定当前登录会话）
const MUTEX_NAME: &str = "Local\\dev.qoder.rsicon.zwico.instance";
/// 进程存活期间持有互斥体句柄，保证锁不被释放
static HELD: OnceLock<isize> = OnceLock::new();

/// 是否是第二个实例（已有实例持有锁时返回 true）
pub fn is_second_instance() -> bool {
    let name: Vec<u16> = MUTEX_NAME
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY：name 以 NUL 结尾且在整个调用期间存活；安全属性传空使用默认值。
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        // 创建失败（理论上不会发生）：按首个实例继续，不阻断启动
        return false;
    }
    // SAFETY：紧接 CreateMutexW 读取本次调用的 GetLastError，无其他 API 调用插入。
    let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already {
        // SAFETY：关闭本次得到的句柄；已有实例持有的互斥体不受影响。
        unsafe {
            CloseHandle(handle);
        }
        true
    } else {
        let _ = HELD.set(handle as isize);
        false
    }
}

/// 唤醒已运行实例的主窗口（显示 + 取消最小化 + 置前）
pub fn wake_existing(title: &str) {
    state::window::wake_existing_window(title);
}
