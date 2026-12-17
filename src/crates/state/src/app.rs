//! 应用状态与界面事件的同步处理（异步动作在 `ops_impl.rs`）。
//!
//! 状态只存在于 `AppState` 这一处（对应旧版 `useAppStore`）；视图只读状态、回调动作。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, AppContext as _, Bounds, Context, Entity, Pixels, RenderImage, SharedString};
use i18n::LangPref;
use logic::association::FileAssociation;
use logic::icon::IconTarget;
use logic::ops::{AppRegistration, LogLevel, LogLine};
use logic::undo::UndoStatus;
use logic::zed::{Channel, Installation};
use ui::input::{InputEvent, TextInput};
use ui::{ToastTone, ThemeKind};

use crate::config::{Config, clamp_log_height, clamp_sidebar_width};

/// 主视图：主界面 / 设置页
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppView {
    Main,
    Settings,
}

/// 确认对话框类型（退出确认已随「关闭 = 隐藏到托盘」移除）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogKind {
    Remove,
    Refresh,
    Undo,
}

/// 自绘下拉的种类
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectKind {
    Channel,
    Lang,
}

/// 全部通道（下拉顺序与旧版 `CHANNELS` 一致）
pub const CHANNELS: [Channel; 4] = Channel::ALL;
/// 语言选项顺序
pub const LANGS: [LangPref; 3] = [LangPref::Auto, LangPref::Zh, LangPref::En];
/// 语言选项的 i18n key
pub const LANG_KEYS: [&str; 3] = ["language.auto", "language.zh", "language.en"];

/// 批量进度（扩展名标签由后台带上）
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    /// 当前正在处理的序号（从 1 开始）
    pub current: usize,
    pub total: usize,
    pub extension: String,
}

/// 浮层提示条
#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub tone: ToastTone,
    pub text: SharedString,
}

/// 右键菜单动作（菜单项只带数据，选中后由 `handle_menu_action` 执行）
#[derive(Clone, Debug)]
pub enum MenuAction {
    Toggle(String),
    PickIcon(String),
    ClearIcon(String),
    CopyText(String),
    CopyLogLine(usize),
    CopyAllLogs,
    ClearLogs,
}

/// 右键菜单项
#[derive(Clone, Debug)]
pub struct MenuItem {
    pub separator: bool,
    pub label: SharedString,
    pub hint: Option<SharedString>,
    pub danger: bool,
    pub disabled: bool,
    pub action: Option<MenuAction>,
}

impl MenuItem {
    pub fn separator() -> Self {
        Self {
            separator: true,
            label: SharedString::default(),
            hint: None,
            danger: false,
            disabled: false,
            action: None,
        }
    }

    pub fn new(label: impl Into<SharedString>, action: MenuAction) -> Self {
        Self {
            separator: false,
            label: label.into(),
            hint: None,
            danger: false,
            disabled: false,
            action: Some(action),
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// 右键菜单位置与条目
#[derive(Clone)]
pub struct MenuState {
    pub x: f32,
    pub y: f32,
    pub items: Vec<MenuItem>,
}

/// SVG 转 ICO 工具状态
#[derive(Clone, Debug)]
pub struct SvgIcoState {
    pub open: bool,
    pub svg_path: String,
    pub svg_text: String,
    /// 勾选的输出尺寸（升序）
    pub sizes: Vec<u32>,
    pub converting: bool,
    /// 转换结果（None 表示尚未转换或已失效）
    pub bytes: Option<Vec<u8>>,
    pub message: String,
    pub error: String,
}

impl Default for SvgIcoState {
    fn default() -> Self {
        Self {
            open: false,
            svg_path: String::new(),
            svg_text: String::new(),
            sizes: vec![16, 32, 48, 256],
            converting: false,
            bytes: None,
            message: String::new(),
            error: String::new(),
        }
    }
}

/// 派生统计
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub total: usize,
    pub selected: usize,
    pub invalid: usize,
    pub shared: usize,
}

/// 应用状态（全局唯一）
pub struct AppState {
    pub config: Config,
    pub view: AppView,
    pub channel: Channel,
    pub zed_path: Option<String>,
    pub associations: Vec<FileAssociation>,
    pub search: String,
    pub selected: HashSet<String>,
    pub ico_count: Option<usize>,
    pub busy: bool,
    pub progress: Option<Progress>,
    pub loaded: bool,
    pub log: Vec<LogLine>,
    pub dialog: Option<DialogKind>,
    pub undo_status: UndoStatus,
    /// DefaultIcon 值 → 32px 预览图（None 表示渲染失败）
    pub previews: HashMap<String, Option<Arc<RenderImage>>>,
    pub preview_requested: HashSet<String>,
    pub installations: Vec<Installation>,
    pub scanning: bool,
    pub ext_status: HashMap<String, logic::association::ExtStatus>,
    pub default_icon_dir: String,
    pub autostart: bool,
    pub app_reg: AppRegistration,
    pub toasts: Vec<Toast>,
    toast_seq: u64,
    pub menu: Option<MenuState>,
    pub open_select: Option<SelectKind>,
    pub select_active: usize,
    pub svg_ico: SvgIcoState,
    pub svg_preview: Option<Arc<RenderImage>>,
    pub search_input: Entity<TextInput>,
    pub custom_dir_input: Entity<TextInput>,
    pub custom_ext_input: Entity<TextInput>,
    pub custom_ext_text: String,
    pub custom_ext_hint: String,
    /// 最近一次已知的窗口视口尺寸（逻辑像素）
    pub viewport: (f32, f32),
    pub(crate) last_auto_apply: Option<String>,
    pub(crate) last_startup_refresh: Option<Channel>,
    ico_scan_seq: u64,
    /// 下拉按钮的上一帧布局位置（由视图里的 canvas 写入，用于浮层菜单定位）
    pub channel_select_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    pub lang_select_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
}

impl AppState {
    pub fn new(cx: &mut Context<Self>, viewport: (f32, f32)) -> Self {
        let config = Config::load(viewport.0, viewport.1);
        i18n::set(i18n::resolve(config.lang));
        ui::Theme::init(config.theme, cx);

        let default_icon_dir = logic::ops::default_icon_dir();
        let dir_placeholder = if default_icon_dir.is_empty() {
            i18n::t("iconDir.placeholder")
        } else {
            default_icon_dir.clone()
        };
        let search_input = cx.new(|cx| TextInput::new(cx, i18n::t("list.search"), 12.5));
        let custom_dir_input = cx.new(|cx| {
            TextInput::new(cx, dir_placeholder, 12.5).with_text(config.custom_dir.clone())
        });
        let custom_ext_input = cx.new(|cx| TextInput::new(cx, i18n::t("watch.custom.placeholder"), 12.5));

        cx.subscribe(&search_input, |this, _, event: &InputEvent, cx| {
            let InputEvent::Changed(text) = event;
            this.set_search(text.to_string(), cx);
        })
        .detach();
        cx.subscribe(&custom_dir_input, |this, _, event: &InputEvent, cx| {
            let InputEvent::Changed(text) = event;
            this.on_custom_dir_input(text.to_string(), cx);
        })
        .detach();
        cx.subscribe(&custom_ext_input, |this, _, event: &InputEvent, cx| {
            let InputEvent::Changed(text) = event;
            this.custom_ext_text = text.to_string();
            cx.notify();
        })
        .detach();

        Self {
            config,
            view: AppView::Main,
            channel: Channel::Stable,
            zed_path: None,
            associations: Vec::new(),
            search: String::new(),
            selected: HashSet::new(),
            ico_count: None,
            busy: false,
            progress: None,
            loaded: false,
            log: vec![LogLine {
                key: "log.startLoad".to_string(),
                params: Vec::new(),
                level: LogLevel::Info,
            }],
            dialog: None,
            undo_status: UndoStatus::default(),
            previews: HashMap::new(),
            preview_requested: HashSet::new(),
            installations: Vec::new(),
            scanning: false,
            ext_status: HashMap::new(),
            default_icon_dir,
            autostart: false,
            app_reg: AppRegistration::default(),
            toasts: Vec::new(),
            toast_seq: 0,
            menu: None,
            open_select: None,
            select_active: 0,
            svg_ico: SvgIcoState::default(),
            svg_preview: None,
            search_input,
            custom_dir_input,
            custom_ext_input,
            custom_ext_text: String::new(),
            custom_ext_hint: String::new(),
            viewport,
            last_auto_apply: None,
            last_startup_refresh: None,
            ico_scan_seq: 0,
            channel_select_bounds: Rc::new(RefCell::new(None)),
            lang_select_bounds: Rc::new(RefCell::new(None)),
        }
    }

    // ---------- 派生数据 ----------

    /// 当前筛选下可见的关联（关注筛选 + 搜索）
    pub fn visible(&self) -> Vec<&FileAssociation> {
        let needle = self.search.trim().to_lowercase();
        let watched: HashSet<&str> = self.config.watched.iter().map(String::as_str).collect();
        self.associations
            .iter()
            .filter(|assoc| {
                if self.config.watched_only && !watched.contains(assoc.extension.as_str()) {
                    return false;
                }
                needle.is_empty() || assoc.extension.to_lowercase().contains(&needle)
            })
            .collect()
    }

    /// 已选中的关联（按列表顺序）
    pub fn selected_list(&self) -> Vec<&FileAssociation> {
        self.associations
            .iter()
            .filter(|assoc| self.selected.contains(&assoc.extension))
            .collect()
    }

    /// 派生统计：总数 / 已选 / 失效 / 共享
    pub fn stats(&self) -> Stats {
        let selected = self.selected_list();
        Stats {
            total: self.associations.len(),
            selected: selected.len(),
            invalid: self
                .associations
                .iter()
                .filter(|assoc| assoc.icon_state == logic::icon::IconState::Missing)
                .count(),
            shared: selected
                .iter()
                .filter(|assoc| !assoc.shared_with.is_empty())
                .count(),
        }
    }

    /// 生效的自定义目录：配置为空 = 跟随默认目录
    pub fn effective_custom_dir(&self) -> String {
        if self.config.custom_dir.trim().is_empty() {
            self.default_icon_dir.clone()
        } else {
            self.config.custom_dir.clone()
        }
    }

    /// 进度条文案
    pub fn progress_text(&self) -> String {
        match &self.progress {
            Some(progress) if progress.extension.is_empty() => i18n::tf(
                "progress.preparing",
                &[progress.current.to_string(), progress.total.to_string()],
            ),
            Some(progress) => i18n::tf(
                "progress.processing",
                &[
                    progress.extension.clone(),
                    progress.current.to_string(),
                    progress.total.to_string(),
                ],
            ),
            None => i18n::t("progress.loading"),
        }
    }

    /// 把关联列表转成写入目标（带上逐项图标）
    pub fn to_targets<'a>(&self, list: impl IntoIterator<Item = &'a FileAssociation>) -> Vec<IconTarget> {
        list.into_iter()
            .map(|assoc| IconTarget {
                extension: assoc.extension.clone(),
                prog_id: assoc.prog_id.clone(),
                custom_icon: self.config.per_extension.get(&assoc.extension).cloned(),
            })
            .collect()
    }

    pub fn mode_key(&self) -> &'static str {
        match self.config.mode {
            logic::icon::IconMode::System => "system",
            logic::icon::IconMode::App => "app",
            logic::icon::IconMode::Custom => "custom",
        }
    }

    // ---------- 日志 / 提示 ----------

    pub fn append_logs(&mut self, lines: Vec<LogLine>) {
        if !lines.is_empty() {
            self.log.extend(lines);
        }
    }

    pub fn push_log(&mut self, line: LogLine) {
        self.log.push(line);
    }

    pub fn clear_logs(&mut self) {
        self.log.clear();
    }

    pub fn copy_logs(&mut self, cx: &mut Context<Self>) {
        let text = self
            .log
            .iter()
            .map(|line| i18n::render(&line.key, &line.params))
            .collect::<Vec<_>>()
            .join("\n");
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.push_toast(ToastTone::Ok, i18n::t("toast.copied"), cx, None);
    }

    /// 统一失败出口：同时给出浮层提示与错误日志
    pub fn fail_encoded(&mut self, title_key: &str, detail_encoded: &str, cx: &mut Context<Self>) {
        let detail = i18n::t_encoded(detail_encoded);
        let text = i18n::tf("failFormat", &[i18n::t(title_key), detail.clone()]);
        self.push_toast(ToastTone::Danger, text, cx, None);
        self.log.push(LogLine {
            key: "failFormat".to_string(),
            params: vec![i18n::t(title_key), detail],
            level: LogLevel::Error,
        });
        cx.notify();
    }

    pub fn succeed(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.push_toast(ToastTone::Ok, text, cx, None);
    }

    /// 弹一条提示；`ttl_ms` 后自动消失（错误至少保留 6 秒）；最多同时保留 4 条
    pub fn push_toast(
        &mut self,
        tone: ToastTone,
        text: impl Into<SharedString>,
        cx: &mut Context<Self>,
        ttl_ms: Option<u64>,
    ) {
        self.toast_seq += 1;
        let id = self.toast_seq;
        self.toasts.push(Toast {
            id,
            tone,
            text: text.into(),
        });
        if self.toasts.len() > 4 {
            let overflow = self.toasts.len() - 4;
            self.toasts.drain(..overflow);
        }
        let ttl = match tone {
            ToastTone::Danger => ttl_ms.unwrap_or(3600).max(6000),
            _ => ttl_ms.unwrap_or(3600),
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(ttl))
                .await;
            this.update(cx, |this, cx| {
                if this.toasts.iter().any(|toast| toast.id == id) {
                    this.toasts.retain(|toast| toast.id != id);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|toast| toast.id != id);
        cx.notify();
    }

    // ---------- 配置变更 ----------

    pub fn persist(&self) {
        self.config.save();
    }

    pub fn set_view(&mut self, view: AppView, cx: &mut Context<Self>) {
        if self.view != view {
            self.view = view;
            self.menu = None;
            self.open_select = None;
            cx.notify();
        }
    }

    pub fn set_theme(&mut self, theme: ThemeKind, cx: &mut Context<Self>) {
        if self.config.theme == theme {
            return;
        }
        self.config.theme = theme;
        ui::Theme::init(theme, cx);
        self.persist();
        cx.notify();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.set_theme(self.config.theme.toggled(), cx);
    }

    pub fn set_lang_pref(&mut self, pref: LangPref, cx: &mut Context<Self>) {
        if self.config.lang == pref {
            return;
        }
        self.config.lang = pref;
        i18n::set(i18n::resolve(pref));
        self.search_input
            .update(cx, |input, cx| input.set_placeholder(i18n::t("list.search"), cx));
        self.custom_ext_input.update(cx, |input, cx| {
            input.set_placeholder(i18n::t("watch.custom.placeholder"), cx)
        });
        let dir_placeholder = if self.default_icon_dir.is_empty() {
            i18n::t("iconDir.placeholder")
        } else {
            self.default_icon_dir.clone()
        };
        self.custom_dir_input
            .update(cx, |input, cx| input.set_placeholder(dir_placeholder, cx));
        self.menu = None;
        self.persist();
        cx.notify();
    }

    pub fn set_mode(&mut self, mode: logic::icon::IconMode, cx: &mut Context<Self>) {
        if self.config.mode == mode {
            return;
        }
        self.config.mode = mode;
        self.persist();
        if mode == logic::icon::IconMode::Custom {
            self.scan_ico_count(cx);
        } else {
            self.ico_count = None;
        }
        self.maybe_startup_apply(cx);
        cx.notify();
    }

    pub fn set_custom_dir(&mut self, dir: String, cx: &mut Context<Self>) {
        if self.config.custom_dir == dir {
            return;
        }
        self.config.custom_dir = dir;
        self.persist();
        if self.config.mode == logic::icon::IconMode::Custom {
            self.scan_ico_count(cx);
        }
        self.maybe_startup_apply(cx);
        cx.notify();
    }

    fn on_custom_dir_input(&mut self, text: String, cx: &mut Context<Self>) {
        if self.config.custom_dir == text {
            return;
        }
        self.set_custom_dir(text, cx);
    }

    /// 「使用默认目录」：清空自定义路径（配置不写回默认值，运行时生效）
    pub fn use_default_dir(&mut self, cx: &mut Context<Self>) {
        if self.config.custom_dir.is_empty() {
            return;
        }
        self.config.custom_dir.clear();
        self.custom_dir_input
            .update(cx, |input, cx| input.set_text(String::new(), cx));
        self.persist();
        if self.config.mode == logic::icon::IconMode::Custom {
            self.scan_ico_count(cx);
        }
        self.maybe_startup_apply(cx);
        cx.notify();
    }

    pub fn set_clear_cache(&mut self, value: bool, cx: &mut Context<Self>) {
        self.config.clear_cache = value;
        self.persist();
        cx.notify();
    }

    pub fn set_restart_explorer(&mut self, value: bool, cx: &mut Context<Self>) {
        self.config.restart_explorer = value;
        self.persist();
        cx.notify();
    }

    pub fn set_startup_apply(&mut self, value: bool, cx: &mut Context<Self>) {
        self.config.startup_apply = value;
        self.persist();
        cx.notify();
    }

    pub fn set_startup_refresh_cache(&mut self, value: bool, cx: &mut Context<Self>) {
        self.config.startup_refresh_cache = value;
        self.persist();
        cx.notify();
    }

    pub fn set_watched_only(&mut self, value: bool, cx: &mut Context<Self>) {
        if self.config.watched_only == value {
            return;
        }
        self.config.watched_only = value;
        self.persist();
        self.request_previews(cx);
        cx.notify();
    }

    pub fn toggle_log_collapsed(&mut self, cx: &mut Context<Self>) {
        self.config.log_collapsed = !self.config.log_collapsed;
        self.persist();
        cx.notify();
    }

    /// 侧栏宽度（drag 中的中间值不落盘，松手时再 persist）
    pub fn set_sidebar_width(
        &mut self,
        width: f32,
        viewport_width: f32,
        persist: bool,
        cx: &mut Context<Self>,
    ) {
        let clamped = clamp_sidebar_width(width, viewport_width);
        if self.config.sidebar_width != clamped {
            self.config.sidebar_width = clamped;
            if persist {
                self.persist();
            }
            cx.notify();
        } else if persist {
            self.persist();
        }
    }

    /// 日志面板高度
    pub fn set_log_height(
        &mut self,
        height: f32,
        viewport_height: f32,
        persist: bool,
        cx: &mut Context<Self>,
    ) {
        let clamped = clamp_log_height(height, viewport_height);
        if self.config.log_height != clamped {
            self.config.log_height = clamped;
            if persist {
                self.persist();
            }
            cx.notify();
        } else if persist {
            self.persist();
        }
    }

    /// 窗口尺寸变化后重新夹紧面板尺寸
    pub fn clamp_panel_sizes(&mut self, viewport_width: f32, viewport_height: f32, cx: &mut Context<Self>) {
        self.viewport = (viewport_width, viewport_height);
        if self.config.clamp_panel_sizes(viewport_width, viewport_height) {
            self.persist();
            cx.notify();
        }
    }

    // ---------- 搜索与选择 ----------

    pub fn set_search(&mut self, text: String, cx: &mut Context<Self>) {
        if self.search == text {
            return;
        }
        self.search = text;
        self.request_previews(cx);
        cx.notify();
    }

    pub fn clear_search(&mut self, cx: &mut Context<Self>) {
        self.search_input
            .update(cx, |input, cx| input.set_text(String::new(), cx));
    }

    pub fn toggle(&mut self, ext: &str, cx: &mut Context<Self>) {
        if !self.selected.remove(ext) {
            self.selected.insert(ext.to_string());
        }
        cx.notify();
    }

    pub fn select_all_visible(&mut self, cx: &mut Context<Self>) {
        let ext_list: Vec<String> = self
            .visible()
            .into_iter()
            .map(|assoc| assoc.extension.clone())
            .collect();
        self.selected.extend(ext_list);
        cx.notify();
    }

    pub fn invert_visible(&mut self, cx: &mut Context<Self>) {
        let ext_list: Vec<String> = self
            .visible()
            .into_iter()
            .map(|assoc| assoc.extension.clone())
            .collect();
        for ext in ext_list {
            if !self.selected.remove(&ext) {
                self.selected.insert(ext);
            }
        }
        cx.notify();
    }

    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            self.selected.clear();
            cx.notify();
        }
    }

    // ---------- 关注列表 ----------

    /// 批量加入关注（去重排序）
    pub fn add_watched(&mut self, exts: &[String], cx: &mut Context<Self>) {
        let mut set: HashSet<String> = self.config.watched.iter().cloned().collect();
        let before = set.len();
        for ext in exts {
            set.insert(ext.clone());
        }
        if set.len() == before {
            return;
        }
        self.config.watched = set.into_iter().collect();
        self.config.watched.sort();
        self.persist();
        self.inspect_watched(cx);
        self.request_previews(cx);
        cx.notify();
    }

    /// 勾选 / 取消关注
    pub fn toggle_watched(&mut self, ext: &str, cx: &mut Context<Self>) {
        let mut set: HashSet<String> = self.config.watched.iter().cloned().collect();
        if !set.remove(ext) {
            set.insert(ext.to_string());
        }
        self.config.watched = set.into_iter().collect();
        self.config.watched.sort();
        self.persist();
        self.inspect_watched(cx);
        self.request_previews(cx);
        cx.notify();
    }

    /// 设置页「添加」：解析手动输入的扩展名，合法项进关注列表，非法项给出提示
    pub fn add_custom_extensions(&mut self, cx: &mut Context<Self>) {
        let (valid, invalid) = logic::presets::split_extensions(&self.custom_ext_text);
        if !valid.is_empty() {
            self.add_watched(&valid, cx);
        }
        self.custom_ext_hint = if invalid.is_empty() {
            String::new()
        } else {
            i18n::tf(
                "watch.invalid",
                &[invalid.len().to_string(), invalid.join(", ")],
            )
        };
        self.custom_ext_input
            .update(cx, |input, cx| input.set_text(String::new(), cx));
        cx.notify();
    }

    /// 关注列表中的手动扩展名（不在预置组里的）
    pub fn custom_watched(&self) -> Vec<String> {
        let preset: HashSet<String> = logic::presets::all_preset_extensions().into_iter().collect();
        self.config
            .watched
            .iter()
            .filter(|ext| !preset.contains(ext.as_str()))
            .cloned()
            .collect()
    }

    // ---------- 对话框 / 右键菜单 / 下拉 ----------

    pub fn set_dialog(&mut self, dialog: Option<DialogKind>, cx: &mut Context<Self>) {
        if self.dialog != dialog {
            self.dialog = dialog;
            cx.notify();
        }
    }

    pub fn confirm_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.dialog.take() else { return };
        cx.notify();
        match kind {
            DialogKind::Remove => self.remove_selected(cx),
            DialogKind::Refresh => self.run_refresh(cx),
            DialogKind::Undo => self.run_undo(cx),
        }
    }

    pub fn open_row_menu(
        &mut self,
        assoc: &FileAssociation,
        x: f32,
        y: f32,
        cx: &mut Context<Self>,
    ) {
        let selected = self.selected.contains(&assoc.extension);
        let has_per_icon = self.config.per_extension.contains_key(&assoc.extension);
        let mut items = vec![
            MenuItem::new(
                i18n::t(if selected {
                    "row.menu.untoggle"
                } else {
                    "row.menu.toggle"
                }),
                MenuAction::Toggle(assoc.extension.clone()),
            ),
            MenuItem::separator(),
            {
                let mut item = MenuItem::new(
                    i18n::t("row.menu.pick"),
                    MenuAction::PickIcon(assoc.extension.clone()),
                );
                if has_per_icon {
                    item = item.hint(i18n::t("row.menu.pick.replace"));
                }
                item
            },
            MenuItem::new(
                i18n::t("row.menu.clear"),
                MenuAction::ClearIcon(assoc.extension.clone()),
            )
            .disabled(!has_per_icon),
            MenuItem::separator(),
            MenuItem::new(
                i18n::t("row.menu.copyProgId"),
                MenuAction::CopyText(assoc.prog_id.clone()),
            )
            .hint(assoc.prog_id.clone()),
            MenuItem::new(
                i18n::t("row.menu.copyIcon"),
                MenuAction::CopyText(assoc.current_icon.clone().unwrap_or_default()),
            )
            .disabled(assoc.current_icon.is_none()),
        ];
        // 分隔线不需要 action
        for item in &mut items {
            if item.separator {
                item.action = None;
            }
        }
        self.menu = Some(MenuState { x, y, items });
        self.open_select = None;
        cx.notify();
    }

    pub fn open_log_menu(&mut self, line_index: usize, x: f32, y: f32, cx: &mut Context<Self>) {
        let items = vec![
            MenuItem::new(
                i18n::t("log.menu.copyOne"),
                MenuAction::CopyLogLine(line_index),
            ),
            MenuItem::new(i18n::t("log.menu.copyAll"), MenuAction::CopyAllLogs),
            MenuItem::separator(),
            MenuItem::new(i18n::t("log.menu.clear"), MenuAction::ClearLogs).danger(),
        ];
        self.menu = Some(MenuState { x, y, items });
        self.open_select = None;
        cx.notify();
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    pub fn handle_menu_action(&mut self, action: MenuAction, cx: &mut Context<Self>) {
        self.menu = None;
        match action {
            MenuAction::Toggle(ext) => self.toggle(&ext, cx),
            MenuAction::PickIcon(ext) => self.pick_icon_for(&ext, cx),
            MenuAction::ClearIcon(ext) => self.clear_icon_for(&ext, cx),
            MenuAction::CopyText(text) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            }
            MenuAction::CopyLogLine(index) => {
                if let Some(line) = self.log.get(index) {
                    let text = i18n::render(&line.key, &line.params);
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                }
            }
            MenuAction::CopyAllLogs => self.copy_logs(cx),
            MenuAction::ClearLogs => {
                self.clear_logs();
                cx.notify();
            }
        }
        cx.notify();
    }

    pub fn toggle_select(&mut self, kind: SelectKind, cx: &mut Context<Self>) {
        if self.open_select == Some(kind) {
            self.open_select = None;
        } else {
            self.open_select = Some(kind);
            self.select_active = match kind {
                SelectKind::Channel => CHANNELS
                    .iter()
                    .position(|channel| *channel == self.channel)
                    .unwrap_or(0),
                SelectKind::Lang => LANGS
                    .iter()
                    .position(|pref| *pref == self.config.lang)
                    .unwrap_or(0),
            };
            self.menu = None;
        }
        cx.notify();
    }

    pub fn close_select(&mut self, cx: &mut Context<Self>) {
        if self.open_select.take().is_some() {
            cx.notify();
        }
    }

    pub fn select_move(&mut self, delta: i32, cx: &mut Context<Self>) {
        let Some(kind) = self.open_select else { return };
        let count = match kind {
            SelectKind::Channel => CHANNELS.len(),
            SelectKind::Lang => LANGS.len(),
        };
        let next = (self.select_active as i32 + delta).clamp(0, count as i32 - 1) as usize;
        if next != self.select_active {
            self.select_active = next;
            cx.notify();
        }
    }

    pub fn select_confirm(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.open_select.take() else { return };
        match kind {
            SelectKind::Channel => {
                let channel = CHANNELS[self.select_active.min(CHANNELS.len() - 1)];
                self.change_channel(channel, cx);
            }
            SelectKind::Lang => {
                let pref = LANGS[self.select_active.min(LANGS.len() - 1)];
                self.set_lang_pref(pref, cx);
            }
        }
        cx.notify();
    }

    pub fn select_choose_channel(&mut self, channel: Channel, cx: &mut Context<Self>) {
        self.open_select = None;
        self.change_channel(channel, cx);
    }

    pub fn select_choose_lang(&mut self, pref: LangPref, cx: &mut Context<Self>) {
        self.open_select = None;
        self.set_lang_pref(pref, cx);
    }

    pub fn set_svg_ico_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.svg_ico.open = open;
        if open {
            self.svg_ico.error.clear();
            self.svg_ico.message.clear();
        }
        cx.notify();
    }

    /// 供视图取用：`ico_scan_seq` 的递增与读取
    pub(crate) fn next_ico_scan_seq(&mut self) -> u64 {
        self.ico_scan_seq += 1;
        self.ico_scan_seq
    }

    pub(crate) fn ico_scan_seq(&self) -> u64 {
        self.ico_scan_seq
    }
}

/// 让 `AppContext::new` 等扩展方法在 `App` 上可用（仅类型提示用）
#[allow(dead_code)]
fn _assert_app(_: &App) {}
