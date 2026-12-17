//! 本地时间工具：撤销记录的时间戳展示与预设文件名后缀。
//!
//! 早期 Web 前端用 `Date.toLocaleString("zh-CN", { hour12: false })` 与手写 slug，
//! 这里用 Win32 的时间 API 产生同样的本地时间格式（不引入日期库依赖）。

use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

/// 生成文件名用的本地时间后缀（`YYYYMMDD-HHmm`）
pub fn timestamp_slug_now() -> String {
    let mut now = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    // SAFETY：GetLocalTime 把当前本地时间写入调用方提供的 SYSTEMTIME，无其他副作用。
    unsafe { GetLocalTime(&mut now) };
    format!(
        "{:04}{:02}{:02}-{:02}{:02}",
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute
    )
}

/// Unix 秒 → 本地时间字符串（`YYYY/MM/DD HH:mm:ss`，24 小时制）
pub fn format_timestamp(unix_seconds: u64) -> String {
    // Unix 纪元与 FILETIME 纪元（1601-01-01）相差 11644473600 秒
    let intervals = unix_seconds.saturating_add(11_644_473_600).saturating_mul(10_000_000);
    let file_time = FILETIME {
        dwLowDateTime: intervals as u32,
        dwHighDateTime: (intervals >> 32) as u32,
    };
    let mut utc = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    let mut local = utc;
    // SAFETY：两个输出指针都指向栈上有效的 SYSTEMTIME；传 NULL 时区表示使用当前系统时区。
    let ok = unsafe {
        FileTimeToSystemTime(&file_time, &mut utc) != 0
            && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) != 0
    };
    if !ok {
        return String::new();
    }
    format!(
        "{:04}/{:02}/{:02} {:02}:{:02}:{:02}",
        local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute, local.wSecond
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_are_well_formed() {
        let slug = timestamp_slug_now();
        assert_eq!(slug.len(), 13, "slug: {slug}");
        assert_eq!(&slug[8..9], "-");
        let stamp = format_timestamp(1_700_000_000);
        assert_eq!(stamp.len(), 19, "stamp: {stamp}");
        assert_eq!(format_timestamp(0).len(), 19);
    }
}
