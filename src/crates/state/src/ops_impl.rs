//! 异步动作：把 `logic::ops` 的同步操作放进后台执行器，并把结果写回 `AppState`。
//!
//! 约定：后台闭包只携带 Send 数据；耗时操作期间 `busy` 置真（写操作用 `BusyGuard`）；
//! 每次状态变化都 `cx.notify()`。进度事件经无界通道送回界面线程。

use std::collections::HashSet;

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::{AppContext as _, Context};
use logic::icon::{IconMode, IconState};
use logic::icon_info::base_name;
use logic::ops::{self, ApplyRequest, BusyGuard, LogLevel, LogLine};
use logic::presets;
use logic::zed::Channel;
use ui::ToastTone;

use crate::app::{AppState, DialogKind, Progress};

/// 图标预览的后台结果：DefaultIcon 值 →（宽、高、BGRA 像素）
type PreviewEntry = (String, Option<(u32, u32, Vec<u8>)>);

impl AppState {
    /// 启动：环境查询（默认图标目录 / 自启动 / 应用注册 / 关注状态）+ bootstrap
    pub fn start(&mut self, cx: &mut Context<Self>) {
        self.refresh_environment(cx);

        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async { ops::bootstrap() }).await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(bootstrap) => {
                        this.channel = bootstrap.channel;
                        if bootstrap.auto_selected {
                            let label = i18n::t(&format!("channel.{}", this.channel.as_key()));
                            this.push_toast(
                                ToastTone::Info,
                                i18n::tf("toast.autoChannel", &[label]),
                                cx,
                                Some(5000),
                            );
                        }
                        this.apply_loaded(
                            bootstrap.zed_path,
                            bootstrap.associations,
                            bootstrap.log,
                            cx,
                        );
                    }
                    Err(err) => this.fail_encoded("fail.startup", &err, cx),
                }
                this.loaded = true;
                cx.notify();
            })
            .ok();
            this.update(cx, |this, cx| this.refresh_undo_status(cx))
                .ok();
        })
        .detach();
    }

    fn refresh_environment(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let dir = cx
                .background_spawn(async { ops::default_icon_dir() })
                .await;
            this.update(cx, |this, cx| {
                this.default_icon_dir = dir.clone();
                if this.config.custom_dir.trim().is_empty() {
                    this.custom_dir_input
                        .update(cx, |input, cx| input.set_placeholder(dir, cx));
                }
                if this.config.mode == IconMode::Custom {
                    this.scan_ico_count(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();

        cx.spawn(async move |this, cx| {
            let enabled = cx
                .background_spawn(async { ops::is_autostart_enabled() })
                .await;
            this.update(cx, |this, cx| {
                this.autostart = enabled;
                cx.notify();
            })
            .ok();
        })
        .detach();

        self.refresh_app_reg(cx);
        self.inspect_watched(cx);
        if self.config.mode == IconMode::Custom {
            self.scan_ico_count(cx);
        }
    }

    /// 应用一次加载结果：更新列表、清理已消失的选中项、追加日志、预取图标预览
    pub fn apply_loaded(
        &mut self,
        zed_path: Option<String>,
        associations: Vec<logic::association::FileAssociation>,
        logs: Vec<LogLine>,
        cx: &mut Context<Self>,
    ) {
        self.zed_path = zed_path;
        self.associations = associations;
        let alive: HashSet<String> = self
            .associations
            .iter()
            .map(|assoc| assoc.extension.clone())
            .collect();
        self.selected.retain(|ext| alive.contains(ext));
        self.append_logs(logs);
        self.request_previews(cx);
        self.after_loaded(cx);
        cx.notify();
    }

    /// 每次加载完成后：启动刷新（如开启）与自定义模式自动应用
    fn after_loaded(&mut self, cx: &mut Context<Self>) {
        if self.loaded
            && self.config.startup_refresh_cache
            && self.last_startup_refresh != Some(self.channel)
        {
            self.last_startup_refresh = Some(self.channel);
            cx.spawn(async move |_this, cx| {
                cx.background_spawn(async {
                    let _ = ops::notify_icon_refresh();
                })
                .await;
            })
            .detach();
        }
        self.maybe_startup_apply(cx);
    }

    /// 自定义模式：启动 / 切模式 / 换目录时自动重新应用一次图标（含系统通知）
    pub fn maybe_startup_apply(&mut self, cx: &mut Context<Self>) {
        if !self.loaded || self.busy {
            return;
        }
        if !self.config.startup_apply {
            return;
        }
        if self.config.mode != IconMode::Custom {
            return;
        }
        let dir = self.effective_custom_dir();
        if dir.trim().is_empty() {
            return;
        }
        let key = format!("{}|{}", self.channel.as_key(), dir);
        if self.last_auto_apply.as_deref() == Some(key.as_str()) {
            return;
        }
        self.last_auto_apply = Some(key);
        self.apply_all(cx);
    }

    /// 重新加载当前通道（复用已检测到的 Zed 路径；完成后刷新撤销状态）
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let channel = self.channel;
        let known = self.zed_path.clone();
        self.load_state(channel, known, true, cx);
    }

    fn load_state(
        &mut self,
        target: Channel,
        known_zed: Option<String>,
        refresh_undo: bool,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        self.progress = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { ops::load(target, known_zed.as_deref()) })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(loaded) => {
                        this.apply_loaded(loaded.zed_path, loaded.associations, loaded.log, cx)
                    }
                    Err(err) => this.fail_encoded("fail.load", &err, cx),
                }
                cx.notify();
            })
            .ok();
            if refresh_undo {
                this.update(cx, |this, cx| this.refresh_undo_status(cx))
                    .ok();
            }
        })
        .detach();
    }

    /// 切换通道：清空列表与选择，记录日志并重新加载
    pub fn change_channel(&mut self, next: Channel, cx: &mut Context<Self>) {
        if next == self.channel {
            return;
        }
        let label = i18n::t(&format!("channel.{}", next.as_key()));
        self.channel = next;
        self.zed_path = None;
        self.associations.clear();
        self.selected.clear();
        self.push_log(LogLine {
            key: "log.channelSwitch".to_string(),
            params: vec![label],
            level: LogLevel::Info,
        });
        self.inspect_watched(cx);
        self.load_state(next, None, false, cx);
    }

    pub fn refresh_undo_status(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let status = cx.background_spawn(async { ops::undo_status() }).await;
            this.update(cx, |this, cx| {
                this.undo_status = status;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 统计自定义目录中的 .ico 数量（序号守卫：旧请求的结果不会覆盖新目录）
    pub fn scan_ico_count(&mut self, cx: &mut Context<Self>) {
        let seq = self.next_ico_scan_seq();
        let dir = self.effective_custom_dir();
        cx.spawn(async move |this, cx| {
            let count = cx
                .background_spawn(async move { ops::scan_ico_count(&dir) })
                .await;
            this.update(cx, |this, cx| {
                if this.ico_scan_seq() == seq {
                    this.ico_count = count;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 把可见列表里出现、尚未请求过的 DefaultIcon 值去重后逐个渲染（32px）
    pub fn request_previews(&mut self, cx: &mut Context<Self>) {
        let mut pending: Vec<String> = Vec::new();
        {
            let mut seen: HashSet<String> = HashSet::new();
            for assoc in self.visible() {
                let Some(value) = assoc.current_icon.as_deref() else {
                    continue;
                };
                if self.previews.contains_key(value)
                    || self.preview_requested.contains(value)
                    || !seen.insert(value.to_string())
                {
                    continue;
                }
                pending.push(value.to_string());
            }
        }
        if pending.is_empty() {
            return;
        }
        pending.truncate(80);
        for value in &pending {
            self.preview_requested.insert(value.clone());
        }
        cx.spawn(async move |this, cx| {
            let rendered: Vec<PreviewEntry> = cx
                .background_spawn(async move {
                    pending
                        .into_iter()
                        .map(|value| {
                            let image = ops::preview_icon(&value, 32)
                                .map(|image| (image.width, image.height, image.data.clone()));
                            (value, image)
                        })
                        .collect()
                })
                .await;
            this.update(cx, |this, cx| {
                for (value, image) in rendered {
                    let render_image = image.and_then(|(width, height, data)| {
                        ui::image::image_from_bgra(width, height, data)
                    });
                    this.previews.insert(value, render_image);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 查询关注列表的关联状态：谁在生效、谁被系统默认程序挡住
    pub fn inspect_watched(&mut self, cx: &mut Context<Self>) {
        let watched = self.config.watched.clone();
        if watched.is_empty() {
            if !self.ext_status.is_empty() {
                self.ext_status.clear();
                cx.notify();
            }
            return;
        }
        let channel = self.channel;
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_spawn(async move { ops::inspect_extensions(channel, &watched) })
                .await;
            this.update(cx, |this, cx| {
                this.ext_status = list
                    .into_iter()
                    .map(|status| (status.extension.clone(), status))
                    .collect();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 查询应用注册状态
    pub fn refresh_app_reg(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async { ops::inspect_application_registration() })
                .await;
            if let Ok(status) = result {
                this.update(cx, |this, cx| {
                    this.app_reg = status;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// 切换开机自启动（以系统状态为准）
    pub fn toggle_autostart(&mut self, cx: &mut Context<Self>) {
        let next = !self.autostart;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { ops::set_autostart(next) })
                .await;
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    this.autostart = next;
                    cx.notify();
                }
                Err(err) => this.fail_encoded("fail.autostart", &err, cx),
            })
            .ok();
        })
        .detach();
    }

    // ---------- 批量写入 / 恢复 ----------

    fn run_icon_batch(
        &mut self,
        cx: &mut Context<Self>,
        total: usize,
        start_log: LogLine,
        work: impl FnOnce(mpsc::UnboundedSender<Progress>, BusyGuard) -> Result<Vec<LogLine>, String>
        + Send
        + 'static,
        success_text: String,
        fail_title: &'static str,
    ) {
        self.busy = true;
        self.progress = Some(Progress {
            current: 0,
            total,
            extension: String::new(),
        });
        self.push_log(start_log);
        cx.notify();

        let (tx, mut rx) = mpsc::unbounded::<Progress>();
        cx.spawn(async move |this, cx| {
            while let Some(progress) = rx.next().await {
                if this
                    .update(cx, |this, cx| {
                        this.progress = Some(progress);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let guard = BusyGuard::acquire();
                    work(tx, guard)
                })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                this.progress = None;
                match result {
                    Ok(lines) => {
                        this.append_logs(lines);
                        this.succeed(success_text, cx);
                    }
                    Err(err) => this.fail_encoded(fail_title, &err, cx),
                }
                cx.notify();
            })
            .ok();
            this.update(cx, |this, cx| this.reload(cx)).ok();
        })
        .detach();
    }

    fn run_apply(&mut self, targets: Vec<logic::icon::IconTarget>, success_text: String, cx: &mut Context<Self>) {
        if targets.is_empty() {
            self.push_toast(ToastTone::Warn, i18n::t("toast.noExtensions"), cx, None);
            return;
        }
        if self.config.mode == IconMode::App && self.zed_path.is_none() {
            let message = i18n::t("fail.applyNoZed");
            self.fail_encoded("fail.applyNoZed.title", &message, cx);
            return;
        }
        let mode_label = i18n::t(&format!("mode.{}", self.mode_key()));
        let total = targets.len();
        let custom_dir = {
            let dir = self.effective_custom_dir();
            let trimmed = dir.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        };
        let request = ApplyRequest {
            channel: self.channel,
            targets,
            mode: self.config.mode,
            zed_path: self.zed_path.clone().unwrap_or_default(),
            custom_dir,
        };
        let start_log = LogLine {
            key: "log.startApply".to_string(),
            params: vec![mode_label, total.to_string()],
            level: LogLevel::Info,
        };
        self.run_icon_batch(
            cx,
            total,
            start_log,
            move |tx, guard| {
                let result = ops::apply_icons(request, move |target, done, total| {
                    tx.unbounded_send(Progress {
                        current: done + 1,
                        total,
                        extension: target.extension.clone(),
                    })
                    .ok();
                });
                drop(guard);
                result
            },
            success_text,
            "fail.apply",
        );
    }

    pub fn apply_selected(&mut self, cx: &mut Context<Self>) {
        let targets = self.to_targets(self.selected_list());
        let count = targets.len();
        self.run_apply(
            targets,
            i18n::tf("toast.applied", &[count.to_string()]),
            cx,
        );
    }

    pub fn apply_all(&mut self, cx: &mut Context<Self>) {
        let targets = self.to_targets(self.associations.iter());
        let count = targets.len();
        self.run_apply(
            targets,
            i18n::tf("toast.appliedAll", &[count.to_string()]),
            cx,
        );
    }

    /// 一键修复失效图标：按当前模式重设所有 iconState === "missing" 的项
    pub fn repair_invalid(&mut self, cx: &mut Context<Self>) {
        let targets = self.to_targets(
            self.associations
                .iter()
                .filter(|assoc| assoc.icon_state == IconState::Missing),
        );
        if targets.is_empty() {
            self.push_toast(ToastTone::Info, i18n::t("toast.repairNone"), cx, None);
            return;
        }
        let count = targets.len();
        self.run_apply(
            targets,
            i18n::tf("toast.repairDone", &[count.to_string()]),
            cx,
        );
    }

    pub fn remove_selected(&mut self, cx: &mut Context<Self>) {
        let targets = self.to_targets(self.selected_list());
        if targets.is_empty() {
            self.push_toast(ToastTone::Warn, i18n::t("toast.noExtensions"), cx, None);
            return;
        }
        let total = targets.len();
        let start_log = LogLine {
            key: "log.startRemove".to_string(),
            params: vec![total.to_string()],
            level: LogLevel::Info,
        };
        self.run_icon_batch(
            cx,
            total,
            start_log,
            move |tx, guard| {
                let result = ops::remove_icons(&targets, move |target, done, total| {
                    tx.unbounded_send(Progress {
                        current: done + 1,
                        total,
                        extension: target.extension.clone(),
                    })
                    .ok();
                });
                drop(guard);
                result
            },
            i18n::t("toast.removed"),
            "fail.remove",
        );
    }

    // ---------- 刷新 / 撤销 ----------

    pub fn request_refresh(&mut self, cx: &mut Context<Self>) {
        if self.config.restart_explorer {
            self.set_dialog(Some(DialogKind::Refresh), cx);
        } else {
            self.run_refresh(cx);
        }
    }

    pub fn run_refresh(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        self.progress = None;
        self.push_log(LogLine {
            key: "log.startRefresh".to_string(),
            params: Vec::new(),
            level: LogLevel::Info,
        });
        cx.notify();
        let clear_cache = self.config.clear_cache;
        let restart_explorer = self.config.restart_explorer;
        cx.spawn(async move |this, cx| {
            let lines = cx
                .background_spawn(async move {
                    let _guard = BusyGuard::acquire();
                    ops::refresh_explorer(clear_cache, restart_explorer)
                })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                this.append_logs(lines);
                this.succeed(i18n::t("toast.refreshed"), cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn run_undo(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        self.progress = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let _guard = BusyGuard::acquire();
                    ops::undo_last()
                })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(lines) => {
                        this.append_logs(lines);
                        this.push_toast(ToastTone::Ok, i18n::t("toast.undone"), cx, None);
                    }
                    Err(err) => this.fail_encoded("fail.undo", &err, cx),
                }
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // ---------- 应用注册 / 单扩展名移除 ----------

    pub fn register_app(&mut self, cx: &mut Context<Self>) {
        let mut set: HashSet<String> = self.config.watched.iter().cloned().collect();
        for ext in presets::all_preset_extensions() {
            set.insert(ext);
        }
        let mut list: Vec<String> = set.into_iter().collect();
        list.sort();
        if list.is_empty() {
            self.push_toast(ToastTone::Warn, i18n::t("appReg.empty"), cx, None);
            return;
        }
        let Some(zed_path) = self.zed_path.clone() else {
            let message = i18n::t("fail.applyNoZed");
            self.fail_encoded("fail.applyNoZed.title", &message, cx);
            return;
        };
        self.busy = true;
        self.progress = None;
        cx.notify();
        let channel = self.channel;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let _guard = BusyGuard::acquire();
                    ops::register_application(channel, &list, &zed_path)
                })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(lines) => {
                        this.append_logs(lines);
                        this.succeed(i18n::t("toast.appRegistered"), cx);
                    }
                    Err(err) => this.fail_encoded("fail.registerApp", &err, cx),
                }
                this.refresh_app_reg(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn unregister_app(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        self.progress = None;
        cx.notify();
        let channel = self.channel;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let _guard = BusyGuard::acquire();
                    ops::unregister_application(channel)
                })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(lines) => {
                        this.append_logs(lines);
                        this.succeed(i18n::t("toast.appRemoved"), cx);
                    }
                    Err(err) => this.fail_encoded("fail.unregisterApp", &err, cx),
                }
                this.refresh_app_reg(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 单独移除一个手动添加扩展名的注册（并从关注列表删除）
    pub fn unregister_one(&mut self, ext: &str, cx: &mut Context<Self>) {
        let ext_owned = ext.to_string();
        let channel = self.channel;
        let ext_for_work = ext_owned.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let _guard = BusyGuard::acquire();
                    ops::unregister_extension(channel, &ext_for_work)
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(lines) => {
                        this.append_logs(lines);
                        this.config.watched.retain(|item| item != &ext_owned);
                        this.persist();
                        this.inspect_watched(cx);
                    }
                    Err(err) => this.fail_encoded("fail.unregisterOne", &err, cx),
                }
                this.refresh_app_reg(cx);
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn open_default_apps(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async { ops::open_default_apps_settings() })
                .await;
            if let Err(err) = result {
                this.update(cx, |this, cx| this.fail_encoded("fail.openSettings", &err, cx))
                    .ok();
            }
        })
        .detach();
    }

    // ---------- Zed 安装扫描 / 路径选择 ----------

    pub fn scan_zed(&mut self, cx: &mut Context<Self>) {
        self.scanning = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let list = cx.background_spawn(async { ops::scan_zed_installations() }).await;
            this.update(cx, |this, cx| {
                this.scanning = false;
                let count = list.len();
                if count == 0 {
                    this.push_toast(ToastTone::Warn, i18n::t("toast.scanNone"), cx, None);
                } else if count == 1 {
                    let only = &list[0];
                    let path_text = only.path.display().to_string();
                    this.zed_path = Some(path_text.clone());
                    this.push_toast(
                        ToastTone::Ok,
                        i18n::tf("toast.scanOne", std::slice::from_ref(&path_text)),
                        cx,
                        Some(6000),
                    );
                    let source = i18n::t(only.source);
                    this.log.push(LogLine {
                        key: "log.autoDetected".to_string(),
                        params: vec![path_text, source],
                        level: LogLevel::Info,
                    });
                } else {
                    this.push_toast(
                        ToastTone::Info,
                        i18n::tf("toast.scanMany", &[count.to_string()]),
                        cx,
                        Some(6000),
                    );
                }
                this.installations = list;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 采用扫描结果中的某一项
    pub fn use_installation(&mut self, path: &str, cx: &mut Context<Self>) {
        self.zed_path = Some(path.to_string());
        self.push_toast(
            ToastTone::Ok,
            i18n::tf("toast.selected", &[path.to_string()]),
            cx,
            Some(5000),
        );
        self.log.push(LogLine {
            key: "log.useZed".to_string(),
            params: vec![path.to_string()],
            level: LogLevel::Info,
        });
        cx.notify();
    }

    pub fn pick_zed(&mut self, cx: &mut Context<Self>) {
        let title = i18n::t("dialog.pickZed");
        let filter = i18n::t("dialog.exeFilter");
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async move {
                    rfd::FileDialog::new()
                        .set_title(title)
                        .add_filter(filter, &["exe"])
                        .pick_file()
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(path) = picked {
                    let path = path.display().to_string();
                    this.zed_path = Some(path.clone());
                    this.log.push(LogLine {
                        key: "log.manualZed".to_string(),
                        params: vec![path],
                        level: LogLevel::Info,
                    });
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn pick_custom_dir(&mut self, cx: &mut Context<Self>) {
        let title = i18n::t("dialog.pickIconDir");
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async move {
                    rfd::FileDialog::new().set_title(title).pick_folder()
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(dir) = picked {
                    let dir = dir.display().to_string();
                    if this.config.custom_dir != dir {
                        this.config.custom_dir = dir.clone();
                        let input = this.custom_dir_input.clone();
                        let text = dir.clone();
                        input.update(cx, |input, cx| input.set_text(text, cx));
                        this.persist();
                        if this.config.mode == IconMode::Custom {
                            this.scan_ico_count(cx);
                        }
                        this.maybe_startup_apply(cx);
                    }
                    this.log.push(LogLine {
                        key: "log.dirPicked".to_string(),
                        params: vec![dir],
                        level: LogLevel::Info,
                    });
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 为单个扩展名指定专属图标（写入配置，应用时传给后台）
    pub fn pick_icon_for(&mut self, ext: &str, cx: &mut Context<Self>) {
        let ext_owned = ext.to_string();
        let title = i18n::tf("dialog.pickPerIcon", std::slice::from_ref(&ext_owned));
        let filter = i18n::t("dialog.icoFilter");
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async move {
                    rfd::FileDialog::new()
                        .set_title(title)
                        .add_filter(filter, &["ico"])
                        .pick_file()
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(path) = picked {
                    let path = path.display().to_string();
                    this.config
                        .per_extension
                        .insert(ext_owned.clone(), path.clone());
                    this.persist();
                    let name = base_name(&path);
                    this.push_toast(
                        ToastTone::Ok,
                        i18n::tf("toast.perIconSet", &[ext_owned.clone(), name]),
                        cx,
                        None,
                    );
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn clear_icon_for(&mut self, ext: &str, cx: &mut Context<Self>) {
        if self.config.per_extension.remove(ext).is_some() {
            self.persist();
            let message = i18n::tf("toast.perIconCleared", &[ext.to_string()]);
            self.push_toast(ToastTone::Info, message, cx, None);
            cx.notify();
        }
    }

    // ---------- 预设导入导出 ----------

    pub fn export_preset(&mut self, cx: &mut Context<Self>) {
        let preset = presets::build(
            self.config.mode,
            &self.config.custom_dir,
            &self.config.per_extension,
        );
        let text = presets::to_text(&preset);
        let title = i18n::t("dialog.exportPreset");
        let filter = i18n::t("dialog.presetFilter");
        let file_name = presets::file_name();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title(title)
                        .add_filter(filter, &["json"])
                        .set_file_name(file_name)
                        .save_file()
                    else {
                        return Ok(None);
                    };
                    let path_text = path.display().to_string();
                    ops::save_preset_file(&path_text, &text).map(|_| Some(path_text))
                })
                .await;
            this.update(cx, |this, cx| match result {
                Ok(Some(path)) => {
                    let name = base_name(&path);
                    this.succeed(i18n::tf("toast.presetExported", &[name]), cx);
                }
                Ok(None) => {}
                Err(err) => this.fail_encoded("fail.exportPreset", &err, cx),
            })
            .ok();
        })
        .detach();
    }

    pub fn import_preset(&mut self, cx: &mut Context<Self>) {
        let title = i18n::t("dialog.importPreset");
        let filter = i18n::t("dialog.presetFilter");
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title(title)
                        .add_filter(filter, &["json"])
                        .pick_file()
                    else {
                        return Ok(None);
                    };
                    let path_text = path.display().to_string();
                    let text = ops::load_preset_file(&path_text)?;
                    let preset = presets::parse(&text)?;
                    Ok::<_, String>(Some((path_text, preset)))
                })
                .await;
            this.update(cx, |this, cx| match result {
                Ok(Some((path, preset))) => {
                    this.config.mode = preset.mode;
                    this.config.custom_dir = preset.custom_dir.clone();
                    this.config.per_extension = preset.per_extension.clone();
                    let input = this.custom_dir_input.clone();
                    let dir = this.config.custom_dir.clone();
                    input.update(cx, |input, cx| input.set_text(dir, cx));
                    this.persist();
                    if this.config.mode == IconMode::Custom {
                        this.scan_ico_count(cx);
                    } else {
                        this.ico_count = None;
                    }
                    let mode_label = i18n::t(&format!("mode.{}", this.mode_key()));
                    let count = this.config.per_extension.len();
                    this.push_toast(
                        ToastTone::Ok,
                        i18n::tf(
                            "toast.presetImported",
                            &[mode_label, count.to_string()],
                        ),
                        cx,
                        Some(6000),
                    );
                    let name = base_name(&path);
                    this.log.push(LogLine {
                        key: "log.presetImported".to_string(),
                        params: vec![name],
                        level: LogLevel::Info,
                    });
                    this.maybe_startup_apply(cx);
                    cx.notify();
                }
                Ok(None) => {}
                Err(err) => this.fail_encoded("fail.importPreset", &err, cx),
            })
            .ok();
        })
        .detach();
    }

    // ---------- SVG 转 ICO 工具 ----------

    pub fn pick_svg(&mut self, cx: &mut Context<Self>) {
        let title = i18n::t("dialog.pickSvg");
        let filter = i18n::t("dialog.svgFilter");
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title(title)
                        .add_filter(filter, &["svg"])
                        .pick_file()
                    else {
                        return Ok(None);
                    };
                    let path_text = path.display().to_string();
                    let text = ops::read_svg_file(&path_text)?;
                    Ok::<_, String>(Some((path_text, text)))
                })
                .await;
            match result {
                Ok(Some((path, text))) => {
                    let preview_text = text.clone();
                    let preview = cx
                        .background_spawn(async move { ops::preview_svg(&preview_text, 100) })
                        .await;
                    this.update(cx, |this, cx| {
                        this.svg_ico.svg_path = path;
                        this.svg_ico.svg_text = text;
                        this.svg_ico.bytes = None;
                        this.svg_ico.message.clear();
                        this.svg_ico.error.clear();
                        this.svg_preview = match preview {
                            Ok((width, height, data)) => {
                                ui::image::image_from_rgba(width, height, data)
                            }
                            Err(_) => None,
                        };
                        cx.notify();
                    })
                    .ok();
                }
                Ok(None) => {}
                Err(err) => {
                    this.update(cx, |this, cx| {
                        this.svg_ico.error = i18n::t_encoded(&err);
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// 勾选 / 取消输出尺寸（改动使已有结果失效）
    pub fn toggle_ico_size(&mut self, size: u32, cx: &mut Context<Self>) {
        if let Some(index) = self.svg_ico.sizes.iter().position(|item| *item == size) {
            self.svg_ico.sizes.remove(index);
        } else {
            self.svg_ico.sizes.push(size);
            self.svg_ico.sizes.sort_unstable();
        }
        self.svg_ico.bytes = None;
        self.svg_ico.message.clear();
        cx.notify();
    }

    pub fn convert_svg(&mut self, cx: &mut Context<Self>) {
        if self.svg_ico.svg_text.trim().is_empty() {
            self.svg_ico.error = i18n::t("svg.error.needFile");
            cx.notify();
            return;
        }
        if self.svg_ico.sizes.is_empty() {
            self.svg_ico.error = i18n::t("svg.error.needSize");
            cx.notify();
            return;
        }
        self.svg_ico.converting = true;
        self.svg_ico.error.clear();
        self.svg_ico.message.clear();
        cx.notify();
        let svg = self.svg_ico.svg_text.clone();
        let sizes = self.svg_ico.sizes.clone();
        let size_count = sizes.len();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { ops::convert_svg_to_ico(&svg, &sizes) })
                .await;
            this.update(cx, |this, cx| {
                this.svg_ico.converting = false;
                match result {
                    Ok(bytes) => {
                        let message = i18n::tf(
                            "svg.message.done",
                            &[size_count.to_string(), logic::svg_ico::format_bytes(bytes.len())],
                        );
                        this.svg_ico.bytes = Some(bytes);
                        this.svg_ico.message = message;
                    }
                    Err(err) => {
                        this.svg_ico.bytes = None;
                        this.svg_ico.error = i18n::t_encoded(&err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn save_ico(&mut self, cx: &mut Context<Self>) {
        let Some(bytes) = self.svg_ico.bytes.clone() else {
            self.svg_ico.error = i18n::t("svg.error.save");
            cx.notify();
            return;
        };
        let suggested = suggested_ico_name(&self.svg_ico.svg_path);
        let title = i18n::t("dialog.saveIco");
        let filter = i18n::t("dialog.icoFilterName");
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title(title)
                        .add_filter(filter, &["ico"])
                        .set_file_name(suggested)
                        .save_file()
                    else {
                        return Ok(None);
                    };
                    let path_text = path.display().to_string();
                    ops::save_ico_file(&path_text, &bytes).map(|_| Some(path_text))
                })
                .await;
            this.update(cx, |this, cx| match result {
                Ok(Some(path)) => {
                    let name = base_name(&path);
                    this.push_toast(
                        ToastTone::Ok,
                        i18n::tf("toast.icoSaved", &[name]),
                        cx,
                        None,
                    );
                    this.svg_ico.open = false;
                }
                Ok(None) => {}
                Err(err) => {
                    this.svg_ico.error = i18n::t_encoded(&err);
                }
            })
            .ok();
        })
        .detach();
    }
}

/// 保存 ICO 时的建议文件名：源 SVG 同名，否则 `icon.ico`
fn suggested_ico_name(svg_path: &str) -> String {
    if svg_path.is_empty() {
        return "icon.ico".to_string();
    }
    let name = base_name(svg_path);
    let stem = if name.to_ascii_lowercase().ends_with(".svg") {
        &name[..name.len() - 4]
    } else {
        &name[..]
    };
    format!("{stem}.ico")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ico_name_suggestion() {
        assert_eq!(suggested_ico_name(r"D:\logo\app.SVG"), "app.ico");
        assert_eq!(suggested_ico_name(""), "icon.ico");
        assert_eq!(suggested_ico_name(r"C:\x\thing"), "thing.ico");
    }
}
