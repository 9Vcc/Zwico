//! 应用级操作：把核心模块组织成界面直接调用的同步操作（取代 Tauri 版的 command 层）。
//!
//! - 不依赖 GPUI：由 `state` 放进后台执行器运行，结果 / 日志 / 编码后的错误返回给界面
//! - 日志行只带 `key + 参数 + 级别`，由界面按当前语言渲染（与旧版协议一致）
//! - 写操作期间 `BUSY` 为真（RAII 守卫）：托盘「退出」据此把窗口拉回前台而不是退出
//! - 只读操作不置忙

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::association::{self, ExtStatus};
use crate::icon::{self, IconMode, IconState, IconTarget};
use crate::iconrender::Rgba;
use crate::register;
use crate::registry;
use crate::refresh;
use crate::text::{encoded, short_reason};
use crate::zed::{self, Channel, Installation};
use crate::{autostart, iconrender, presets, svg_ico, undo};

/// 子进程创建标志：不弹出控制台窗口
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// SVG / ICO 文件大小上限（4 MiB）
const IMAGE_FILE_MAX_BYTES: u64 = 4 * 1024 * 1024;
/// 预设文件大小上限（1 MiB）
const PRESET_MAX_BYTES: u64 = 1024 * 1024;

// ---------- busy 标志 ----------

static BUSY: AtomicBool = AtomicBool::new(false);

/// 是否有写操作进行中
pub fn is_busy() -> bool {
    BUSY.load(Ordering::SeqCst)
}

/// busy 标志的 RAII 守卫：`acquire()` 置忙，`Drop` 复位（任何返回路径都会复位）
pub struct BusyGuard;

impl BusyGuard {
    pub fn acquire() -> Self {
        BUSY.store(true, Ordering::SeqCst);
        Self
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

// ---------- 日志行 ----------

/// 日志级别（界面据此着色：info 常规 / warn 注意 / error 失败）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

/// 日志行：只传 key（+ 可选参数），由界面按当前语言渲染
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    pub key: String,
    pub params: Vec<String>,
    pub level: LogLevel,
}

fn log_line(key: &str, params: Vec<String>, level: LogLevel) -> LogLine {
    LogLine {
        key: key.to_string(),
        params,
        level,
    }
}

pub fn info(key: &str) -> LogLine {
    log_line(key, Vec::new(), LogLevel::Info)
}

pub fn info_p(key: &str, params: Vec<String>) -> LogLine {
    log_line(key, params, LogLevel::Info)
}

pub fn warn_p(key: &str, params: Vec<String>) -> LogLine {
    log_line(key, params, LogLevel::Warn)
}

pub fn error_p(key: &str, params: Vec<String>) -> LogLine {
    log_line(key, params, LogLevel::Error)
}

/// 操作名 → i18n key（日志渲染用）
pub fn action_label(action: &str) -> &'static str {
    match action {
        "apply" => "actionLabel.apply",
        "remove" => "actionLabel.remove",
        _ => "actionLabel.other",
    }
}

/// 把失败明细包成一条 error 日志
pub fn failure_log(total: usize, failures: &[(String, String)]) -> Option<LogLine> {
    if failures.is_empty() {
        return None;
    }
    let detail = failures
        .iter()
        .map(|(ext, reason)| format!("{ext}: {reason}"))
        .collect::<Vec<_>>()
        .join("; ");
    Some(error_p(
        "back.failed",
        vec![total.to_string(), failures.len().to_string(), detail],
    ))
}

/// 广播系统刷新并把结果转成日志行（无副作用，写完必做）
fn notify_log() -> LogLine {
    match refresh::notify_system() {
        Ok(()) => info("back.notified"),
        Err(err) => warn_p("back.notifyFailed", vec![format!("{err:#}")]),
    }
}

// ---------- 加载 ----------

/// 选择启动通道：① 注册表里已有该通道 ProgID ② 检测到 exe ③ 兜底稳定版
pub fn select_channel(classes: &[String]) -> Channel {
    Channel::ALL
        .iter()
        .copied()
        .find(|channel| {
            let prefix = channel.prog_id_prefix().to_ascii_lowercase();
            classes
                .iter()
                .any(|key| key.to_ascii_lowercase().starts_with(&prefix))
        })
        .or_else(|| {
            Channel::ALL
                .iter()
                .copied()
                .find(|channel| zed::detect_zed_path(*channel).is_some())
        })
        .unwrap_or(Channel::Stable)
}

/// 同步加载结果：检测到的 Zed 路径、关联列表、日志
#[derive(Clone, Debug)]
pub struct Loaded {
    pub zed_path: Option<String>,
    pub associations: Vec<association::FileAssociation>,
    pub log: Vec<LogLine>,
}

/// 启动引导结果：通道选择 + 首次加载一次返回
#[derive(Clone, Debug)]
pub struct Bootstrap {
    pub channel: Channel,
    /// 是否由工具自动选择了非默认通道（界面据此决定是否提示）
    pub auto_selected: bool,
    pub zed_path: Option<String>,
    pub associations: Vec<association::FileAssociation>,
    pub log: Vec<LogLine>,
}

/// 解析 Zed 路径：优先复用调用方已知且仍存在的路径（免去每次重载都扫注册表 / PATH）
fn resolve_zed_path(channel: Channel, known_zed: Option<&str>) -> Option<PathBuf> {
    if let Some(known) = known_zed.map(str::trim).filter(|path| !path.is_empty()) {
        let path = PathBuf::from(known);
        if path.is_file() {
            return Some(path);
        }
    }
    zed::detect_zed_path(channel)
}

fn load_with_classes(
    channel: Channel,
    classes: &[String],
    known_zed: Option<&str>,
) -> Result<Loaded, String> {
    let mut log = Vec::new();

    let zed_path = match resolve_zed_path(channel, known_zed) {
        Some(path) => {
            log.push(info_p("back.zedDetected", vec![path.display().to_string()]));
            Some(path.display().to_string())
        }
        None => {
            log.push(warn_p(
                "back.zedMissing",
                vec![i18n::t(channel.name_key())],
            ));
            None
        }
    };

    let list = association::list_associations_with_classes(channel, classes);
    log.push(info_p("back.assocLoaded", vec![list.len().to_string()]));

    let invalid = list
        .iter()
        .filter(|assoc| assoc.icon_state == IconState::Missing)
        .count();
    if invalid > 0 {
        log.push(warn_p("back.assocInvalid", vec![invalid.to_string()]));
    }

    Ok(Loaded {
        zed_path,
        associations: list,
        log,
    })
}

/// 加载指定通道：检测 Zed 路径（可选复用已知路径）+ 枚举关联（只读，不置 busy）
pub fn load(channel: Channel, known_zed: Option<&str>) -> Result<Loaded, String> {
    let classes = registry::list_subkeys("")
        .map_err(|err| encoded("back.loadFailed", &[format!("{err:#}")]))?;
    load_with_classes(channel, &classes, known_zed)
}

/// 启动引导：一次调用完成「选通道 + 检测 Zed + 枚举关联」
pub fn bootstrap() -> Result<Bootstrap, String> {
    let classes = registry::list_subkeys("").unwrap_or_default();
    let channel = select_channel(&classes);
    let auto_selected = channel != Channel::Stable;

    let mut loaded = load_with_classes(channel, &classes, None)?;

    // 当前通道探测不到时，全量扫描一次并自动选用第一个可用安装
    if loaded.zed_path.is_none()
        && let Some(found) = zed::scan_installations().into_iter().next()
    {
        loaded.log.push(warn_p(
            "back.autoUseZed",
            vec![found.path.display().to_string(), i18n::t(found.source)],
        ));
        loaded.zed_path = Some(found.path.display().to_string());
    }

    if auto_selected {
        loaded.log.insert(
            0,
            info_p("back.autoChannel", vec![i18n::t(channel.name_key())]),
        );
    }

    Ok(Bootstrap {
        channel,
        auto_selected,
        zed_path: loaded.zed_path,
        associations: loaded.associations,
        log: loaded.log,
    })
}

// ---------- 图标写入 / 恢复 / 刷新 / 撤销 ----------

/// 批量写入图标的请求
pub struct ApplyRequest {
    pub channel: Channel,
    pub targets: Vec<IconTarget>,
    pub mode: IconMode,
    pub zed_path: String,
    pub custom_dir: Option<String>,
}

/// 批量写入图标（System / App / Custom，或逐项指定），每项处理前回调一次进度
///
/// `progress(目标, 已完成数, 总数)` 在处理每一项**之前**调用（界面显示 `已完成数 + 1`）。
pub fn apply_icons(
    request: ApplyRequest,
    progress: impl Fn(&IconTarget, usize, usize),
) -> Result<Vec<LogLine>, String> {
    if request.targets.is_empty() {
        return Err("back.noTargets".to_string());
    }
    if request.mode == IconMode::App && request.zed_path.trim().is_empty() {
        return Err("back.appNeedsZed".to_string());
    }

    // 1. 写前快照（供「撤销上次操作」）
    let snapshot = undo::capture(&request.targets, "apply");

    // 2. 批量写入
    let zed = PathBuf::from(request.zed_path.trim());
    let custom = request.custom_dir.map(PathBuf::from);
    // PNG 图标包装为 ICO 后的缓存目录（DefaultIcon 只认 ICO）
    let generated = paths::generated_icons_dir();
    let report = icon::batch_set_icons(
        &request.targets,
        request.mode,
        &zed,
        custom.as_deref(),
        generated.as_deref(),
        request.channel,
        progress,
    );

    // 3. 组织日志（回退与失败明细必须让用户看到）
    let mut log = vec![info_p("back.applied", vec![report.applied.to_string()])];
    if !report.fell_back.is_empty() {
        log.push(warn_p(
            "back.fallback",
            vec![
                report.fell_back.len().to_string(),
                report.fell_back.join(", "),
            ],
        ));
    }
    if !report.migrated.is_empty() {
        log.push(info_p(
            "back.sharedMigrated",
            vec![
                report.migrated.len().to_string(),
                report.migrated.join(", "),
            ],
        ));
    }
    if let Some(line) = failure_log(report.total, &report.failed) {
        log.push(line);
    }

    // 4. 仅有成功项时更新撤销快照
    if report.applied > 0
        && let Err(err) = undo::save(&snapshot)
    {
        log.push(warn_p("back.undoSavedFailed", vec![err]));
    }

    // 5. 自动通知 Shell 刷新（清缓存 / 重启 Explorer 仍由用户显式触发）
    log.push(notify_log());
    Ok(log)
}

/// 批量恢复默认（递归删除 `<ProgID>\DefaultIcon`），逐项回调进度
pub fn remove_icons(
    targets: &[IconTarget],
    progress: impl Fn(&IconTarget, usize, usize),
) -> Result<Vec<LogLine>, String> {
    if targets.is_empty() {
        return Err("back.noTargets".to_string());
    }

    let snapshot = undo::capture(targets, "remove");
    let report = icon::batch_remove_icons(targets, progress);

    let mut log = vec![info_p("back.removed", vec![report.applied.to_string()])];
    if let Some(line) = failure_log(report.total, &report.failed) {
        log.push(line);
    }
    if report.applied > 0
        && let Err(err) = undo::save(&snapshot)
    {
        log.push(warn_p("back.undoSavedFailed", vec![err]));
    }
    log.push(notify_log());
    Ok(log)
}

/// 刷新资源管理器：通知 →〔清缓存〕→〔重启〕；单步失败不中断后续步骤
pub fn refresh_explorer(clear_cache: bool, restart_explorer: bool) -> Vec<LogLine> {
    let mut log = Vec::new();
    match refresh::notify_system() {
        Ok(()) => log.push(info("back.notifyBroadcast")),
        Err(err) => log.push(error_p("back.notifyBroadcastFailed", vec![format!("{err:#}")])),
    }
    if clear_cache {
        match refresh::clear_icon_cache() {
            Ok(()) => log.push(info("back.cacheCleared")),
            Err(err) => log.push(error_p("back.cacheClearFailed", vec![format!("{err:#}")])),
        }
    }
    if restart_explorer {
        match refresh::restart_explorer() {
            Ok(()) => log.push(info("back.explorerRestarted")),
            Err(err) => log.push(error_p("back.explorerRestartFailed", vec![format!("{err:#}")])),
        }
    }
    log
}

/// 查询是否存在可撤销的快照
pub fn undo_status() -> undo::UndoStatus {
    undo::status()
}

/// 撤销上一次写入：按快照恢复 DefaultIcon（快照只能使用一次）
pub fn undo_last() -> Result<Vec<LogLine>, String> {
    let snapshot = undo::read().ok_or_else(|| "back.noUndo".to_string())?;
    if snapshot.entries.is_empty() {
        undo::clear();
        return Err("back.noUndo".to_string());
    }

    let (restored, failures) = undo::restore(&snapshot);
    undo::clear();

    let mut log = vec![info_p(
        "back.undoDone",
        vec![
            i18n::t(action_label(&snapshot.action)),
            restored.to_string(),
        ],
    )];
    if let Some(line) = failure_log(snapshot.entries.len(), &failures) {
        log.push(line);
    }
    log.push(notify_log());
    Ok(log)
}

// ---------- 扫描 / 诊断 / 预览 ----------

/// 扫描目录中的 .ico 文件数量（单层；目录未设置 / 不存在 / 读不到返回 None）
pub fn scan_ico_count(dir: &str) -> Option<usize> {
    let trimmed = dir.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = PathBuf::from(trimmed);
    if !path.is_dir() {
        return None;
    }
    let entries = std::fs::read_dir(&path).ok()?;
    Some(
        entries
            .flatten()
            .filter(|entry| {
                entry
                    .path()
                    .extension()
                    .map(|ext| ext.eq_ignore_ascii_case("ico"))
                    .unwrap_or(false)
            })
            .count(),
    )
}

/// 全量扫描本机 Zed 安装（跨通道、多来源），供界面挑选或自动兜底
pub fn scan_zed_installations() -> Vec<Installation> {
    zed::scan_installations()
}

/// 检查一批扩展名的关联状态（只读，带缓存：同一 ProgID 只查一次 command）
pub fn inspect_extensions(channel: Channel, extensions: &[String]) -> Vec<ExtStatus> {
    extensions
        .iter()
        .map(|ext| association::inspect_extension(channel, ext))
        .collect()
}

/// 把 DefaultIcon 值渲染成 BGRA 位图（列表内图标预览）；失败返回 None
pub fn preview_icon(value: &str, size: u32) -> Option<Arc<Rgba>> {
    iconrender::render_icon(value, size)
}

/// 默认自定义图标目录（可执行文件同级的 icon 文件夹）
pub fn default_icon_dir() -> String {
    paths::default_icon_dir()
}

/// 广播关联变更通知（轻量刷新，不清缓存、不重启 Explorer）
pub fn notify_icon_refresh() -> Result<(), String> {
    refresh::notify_system().map_err(|err| encoded("back.notifyFailed", &[err.to_string()]))
}

/// 打开 Windows 的「默认应用」设置页（唯一官方支持的修改默认打开方式途径）
pub fn open_default_apps_settings() -> Result<(), String> {
    std::process::Command::new("cmd")
        .args(["/C", "start", "", "ms-settings:defaultapps"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|err| encoded("back.openSettingsFailed", &[err.to_string()]))
}

// ---------- 自动启动 ----------

pub fn is_autostart_enabled() -> bool {
    autostart::is_enabled()
}

pub fn set_autostart(enable: bool) -> Result<(), String> {
    autostart::set_enabled(enable)
}

// ---------- 应用注册 ----------

/// 应用注册状态（设置页用）
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppRegistration {
    pub registered: bool,
    pub covered: usize,
}

/// 查询应用注册状态（只读）
pub fn inspect_application_registration() -> Result<AppRegistration, String> {
    let status = register::application_registration_status().map_err(|err| short_reason(&err))?;
    Ok(AppRegistration {
        registered: status.registered,
        covered: status.covered,
    })
}

/// 完整注册 ZedG 为系统可见应用（仅 zedg 通道；不改变默认打开方式）
pub fn register_application(
    channel: Channel,
    extensions: &[String],
    zed_path: &str,
) -> Result<Vec<LogLine>, String> {
    let zed = PathBuf::from(zed_path.trim());
    if zed_path.trim().is_empty() || !zed.is_file() {
        return Err("back.appNeedsZed".to_string());
    }
    let (covered, skipped) =
        register::register_application(channel, extensions, &zed).map_err(|err| short_reason(&err))?;
    let mut log = vec![info_p("back.appRegistered", vec![covered.to_string()])];
    if !skipped.is_empty() {
        let detail = skipped
            .iter()
            .map(|(ext, reason)| format!("{ext}: {reason}"))
            .collect::<Vec<_>>()
            .join("; ");
        log.push(warn_p(
            "back.appRegSkipped",
            vec![skipped.len().to_string(), detail],
        ));
    }
    Ok(log)
}

/// 移除 ZedG 的应用注册（仅 zedg 通道）
pub fn unregister_application(channel: Channel) -> Result<Vec<LogLine>, String> {
    register::unregister_application(channel).map_err(|err| short_reason(&err))?;
    Ok(vec![info("back.appUnregistered")])
}

/// 移除单个扩展名的应用注册（手动添加的扩展名的独立移除）
pub fn unregister_extension(channel: Channel, extension: &str) -> Result<Vec<LogLine>, String> {
    let removed =
        register::unregister_one_extension(channel, extension).map_err(|err| short_reason(&err))?;
    let mut log = vec![info_p("back.oneRemoved", vec![removed.extension.clone()])];
    if removed.user_choice_hit {
        log.push(warn_p("back.oneRemovedHint", vec![removed.extension]));
    }
    Ok(log)
}

// ---------- 文件读写（受约束的几类路径） ----------

fn require_extension(path: &str, extension: &str, error_key: &str) -> Result<PathBuf, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("back.noFileChosen".to_string());
    }
    let path = PathBuf::from(trimmed);
    let matched = path
        .extension()
        .map(|ext| ext.eq_ignore_ascii_case(extension))
        .unwrap_or(false);
    if !matched {
        return Err(error_key.to_string());
    }
    Ok(path)
}

/// 读取 SVG 文本（限 `.svg`，≤4 MiB）
pub fn read_svg_file(path: &str) -> Result<String, String> {
    let path = require_extension(path, "svg", "back.svgOnly")?;
    let meta =
        std::fs::metadata(&path).map_err(|err| encoded("back.svgReadFailed", &[err.to_string()]))?;
    if meta.len() > IMAGE_FILE_MAX_BYTES {
        return Err(encoded(
            "back.svgTooLarge",
            &[(meta.len() / 1024).to_string()],
        ));
    }
    std::fs::read_to_string(&path).map_err(|err| encoded("back.svgLoadFailed", &[err.to_string()]))
}

/// 保存生成的 ICO（限 `.ico`，≤4 MiB）
pub fn save_ico_file(path: &str, data: &[u8]) -> Result<(), String> {
    let path = require_extension(path, "ico", "back.icoOnly")?;
    if data.is_empty() {
        return Err("back.icoEmpty".to_string());
    }
    if data.len() as u64 > IMAGE_FILE_MAX_BYTES {
        return Err("back.icoTooLarge".to_string());
    }
    std::fs::write(&path, data).map_err(|err| encoded("back.icoWriteFailed", &[err.to_string()]))
}

/// 保存预设文件（仅接受 `.json`）
pub fn save_preset_file(path: &str, content: &str) -> Result<(), String> {
    let path = require_extension(path, "json", "back.presetNotJson")?;
    std::fs::write(&path, content)
        .map_err(|err| encoded("back.presetWriteFailed", &[err.to_string()]))
}

/// 读取预设文件（仅接受 `.json`，≤1 MiB）
pub fn load_preset_file(path: &str) -> Result<String, String> {
    let path = require_extension(path, "json", "back.presetNotJson")?;
    let meta = std::fs::metadata(&path)
        .map_err(|err| encoded("back.presetReadFailed", &[err.to_string()]))?;
    if meta.len() > PRESET_MAX_BYTES {
        return Err(encoded(
            "back.presetTooLarge",
            &[(meta.len() / 1024).to_string()],
        ));
    }
    std::fs::read_to_string(&path)
        .map_err(|err| encoded("back.presetLoadFailed", &[err.to_string()]))
}

/// 预设包的文本构造 / 解析（供界面导入导出）
pub fn build_preset_text(
    mode: IconMode,
    custom_dir: &str,
    per_extension: &std::collections::BTreeMap<String, String>,
) -> String {
    presets::to_text(&presets::build(mode, custom_dir, per_extension))
}

/// SVG 转 ICO（后台线程执行）
pub fn convert_svg_to_ico(svg: &str, sizes: &[u32]) -> Result<Vec<u8>, String> {
    svg_ico::build_ico(svg, sizes)
}

/// SVG 预览位图（最长边 ≤ max 的 RGBA）
pub fn preview_svg(svg: &str, max: u32) -> Result<(u32, u32, Vec<u8>), String> {
    svg_ico::render_preview(svg, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 通道选择：注册表里已有 ProgID 的通道优先
    #[test]
    fn channel_selection_prefers_existing_prog_id() {
        let classes = vec![
            "ZedG.md".to_string(),
            "ZedG.rs".to_string(),
            ".py".to_string(),
        ];
        assert_eq!(select_channel(&classes), Channel::Zedg);

        let stable = vec!["Zed.py".to_string(), "ZedG.md".to_string()];
        assert_eq!(select_channel(&stable), Channel::Stable);

        // 空注册表：退化为「检测到 exe」或兜底，不应 panic
        let empty: Vec<String> = Vec::new();
        let _ = select_channel(&empty);
    }

    /// 大小写不敏感：大写 ProgID 也能命中通道前缀
    #[test]
    fn channel_selection_case_insensitive() {
        let classes = vec!["ZEDG.MD".to_string()];
        assert_eq!(select_channel(&classes), Channel::Zedg);
    }

    /// 操作名到 i18n key
    #[test]
    fn action_labels() {
        assert_eq!(action_label("apply"), "actionLabel.apply");
        assert_eq!(action_label("remove"), "actionLabel.remove");
        assert_eq!(action_label("whatever"), "actionLabel.other");
    }

    /// 失败明细汇总成单条日志
    #[test]
    fn failure_logging() {
        assert!(failure_log(0, &[]).is_none());

        let line = failure_log(5, &[("rs".to_string(), "key is gone".to_string())]).unwrap();
        assert_eq!(line.key, "back.failed");
        assert_eq!(line.params.len(), 3);
        assert_eq!(line.params[0], "5");
        assert!(line.params[2].contains("rs"));
        assert_eq!(line.level, LogLevel::Error);
    }

    /// 受约束的文件名校验
    #[test]
    fn file_extension_guards() {
        assert_eq!(read_svg_file("   ").unwrap_err(), "back.noFileChosen");
        assert_eq!(read_svg_file("noext").unwrap_err(), "back.svgOnly");
        assert_eq!(save_ico_file("x.png", &[1]).unwrap_err(), "back.icoOnly");
        assert_eq!(save_ico_file("x.ico", &[]).unwrap_err(), "back.icoEmpty");
        assert_eq!(save_preset_file("x.txt", "{}").unwrap_err(), "back.presetNotJson");
        assert!(read_svg_file("no.file").is_err());
    }

    /// 写操作守卫：Drop 必复位（异常路径同样释放）
    #[test]
    fn busy_guard_resets_on_drop() {
        assert!(!is_busy());
        {
            let _guard = BusyGuard::acquire();
            assert!(is_busy());
        }
        assert!(!is_busy());
    }
}
