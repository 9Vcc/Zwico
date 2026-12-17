//! 主窗口的原生控制：隐藏到托盘（关闭按钮 / Alt+F4）、从托盘呼出、单实例唤醒。

use gpui::{AnyWindowHandle, App, Global, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongPtrW, SetWindowLongPtrW, ShowWindowAsync, SW_HIDE, SW_SHOW,
    WS_MAXIMIZEBOX,
};

/// 主窗口句柄（GPUI 句柄 + Win32 HWND），托盘与关窗拦截共用
#[derive(Clone, Copy)]
pub struct MainWindow {
    pub handle: AnyWindowHandle,
    pub hwnd: isize,
}

impl Global for MainWindow {}

/// 取窗口的 Win32 HWND
pub fn hwnd(window: &Window) -> Option<isize> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
        _ => None,
    }
}

/// 记录主窗口（开窗后调用一次）
pub fn install(cx: &mut App, handle: AnyWindowHandle, window: &Window) {
    if let Some(hwnd) = hwnd(window) {
        cx.set_global(MainWindow { handle, hwnd });
    }
}

/// 移除窗口的最大化能力：去掉 `WS_MAXIMIZEBOX` 样式，标题栏双击不再最大化
/// （保留 `WS_THICKFRAME`：边缘缩放与阴影不受影响）
pub fn disable_maximize(window: &Window) {
    let Some(hwnd) = hwnd(window) else { return };
    // SAFETY：hwnd 来自当前窗口的 raw handle；读取并改写窗口样式无副作用。
    unsafe {
        let style = GetWindowLongPtrW(hwnd as _, GWL_STYLE);
        SetWindowLongPtrW(hwnd as _, GWL_STYLE, style & !(WS_MAXIMIZEBOX as isize));
    }
}

/// 关闭 = 隐藏到托盘（进程继续运行，任务在后台继续）
pub fn hide_to_tray(window: &Window, cx: &mut App) {
    let Some(hwnd) = hwnd(window) else { return };
    // Win32 调用挪出 GPUI 调用栈（后台线程发出 ShowWindowAsync 只是投递消息，避免重入消息派发）
    cx.background_executor()
        .spawn(async move {
            // SAFETY：hwnd 来自当前主窗口；ShowWindowAsync 只把显示状态请求排入窗口线程消息队列。
            unsafe {
                ShowWindowAsync(hwnd as _, SW_HIDE);
            }
        })
        .detach();
}

/// 从托盘 / 二次启动把主窗口拉回前台（取消最小化 + 显示 + 置前）
pub fn show_main(cx: &mut App) {
    let Some(main) = cx.try_global::<MainWindow>().copied() else {
        return;
    };
    let hwnd = main.hwnd;
    cx.background_executor()
        .spawn(async move {
            // SAFETY：同上；SW_SHOW 让隐藏的窗口重新显示（最小化的由 activate_window 还原）。
            unsafe {
                ShowWindowAsync(hwnd as _, SW_SHOW);
            }
        })
        .detach();
    let _ = main.handle.update(cx, |_, window, _| {
        window.activate_window();
    });
    cx.activate(true);
}

/// 供单实例的第二个进程使用：按标题找到已有主窗口并拉到前台
#[cfg(target_os = "windows")]
pub fn wake_existing_window(title: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY：wide 以 NUL 结尾且在调用期间存活；类名传空按标题查找顶层窗口。
    let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
    if hwnd.is_null() {
        return;
    }
    // SAFETY：hwnd 来自 FindWindowW 的返回值，非空即有效窗口句柄。
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
        }
        SetForegroundWindow(hwnd);
    }
}
