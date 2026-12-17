# PROJECT_MAP.md — 结构与调用地图

`Zwico` · GPUI 原生版（Rust 1.100 / edition 2024）· 平台限定 Windows。
引用格式统一为「**文件 + 符号名**」（行号会漂移，符号名不会）。

---

## 1. 目录树

```text
Zwico/
├── Cargo.toml / Cargo.lock        workspace（members = src/crates/* + xtask，default = zwico）
├── rust-toolchain.toml            固定 Rust 1.100.0
├── .cargo/config.toml             MSVC 静态 CRT（单 exe 分发）；别名 build-installer
├── .github/workflows/
│   ├── release.yml                tag v* → 版本校验 → 测试 + clippy → 构建 NSIS 安装包 → GitHub Release
│   └── CHANGELOG.md               更新日志（发布流水线按 `## vX.Y.Z` 提取 Release 说明）
├── scripts/changelog-notes.mjs    CHANGELOG 段落提取（纯函数 + 读取封装）
├── installer/zwico.nsi            每用户 NSIS 安装脚本（UTF-8 BOM；语言自动 / 覆盖安装清理 / 卸载保留配置）
├── xtask/src/main.rs              打包助手 package()：release 构建 → 暂存 → makensis（cargo build-installer）
├── README.md / README.en.md / AGENTS.md / DESIGN.md / PROJECT_MAP.md
├── app-icon.png                   图标源图（占位）
├── icon/                          本机演示用图标目录（gitignore）
├── src/assets/
│   ├── windows/zwico.ico          exe 图标 + 版本资源（zwico/build.rs 经 winresource 嵌入）
│   ├── tray.png                   托盘图标（zwico/tray.rs include_bytes!）
│   ├── icons/*.svg                26 个内嵌 SVG 图标（ui/icons.rs 注册）
│   ├── i18n/{zh,en}.json          中英字典（434 条 / 份，i18n crate include_str!）
│   └── logo.svg / logo-mono.svg   品牌图形
└── src/crates/
    ├── zwico/                     二进制：入口 / 快捷键 / 托盘 / 单实例 / 资源源
    │   └── src/{main.rs, actions.rs, assets.rs, tray.rs, single.rs}
    ├── views/                     GPUI 视图层
    │   └── src/{lib.rs, root.rs, titlebar.rs, sidebar.rs, content.rs, settings.rs,
    │             log_panel.rs, dialogs.rs, overlays.rs}
    ├── state/                     应用状态与异步编排
    │   └── src/{lib.rs, app.rs, ops_impl.rs, config.rs, actions.rs, window.rs}
    ├── ui/                        设计系统与通用控件
    │   └── src/{lib.rs, theme.rs, metrics.rs, icons.rs, image.rs, button.rs, card.rs,
    │             pill.rs, switch.rs, spinner.rs, toast.rs, tooltip.rs, input.rs, scrollbar.rs}
    ├── logic/                     纯逻辑核心（不依赖 GPUI）
    │   └── src/{lib.rs, registry.rs, zed.rs, association.rs, icon.rs, iconrender.rs,
    │             register.rs, refresh.rs, undo.rs, ops.rs, autostart.rs, presets.rs,
    │             svg_ico.rs, icon_info.rs, clock.rs, text.rs}
    ├── i18n/                      src/lib.rs（字典、Lang/LangPref、t/tf/t_encoded/render）
    └── paths/                     src/lib.rs（app_data_dir / config_path / undo_path /
                                    generated_icons_dir / default_icon_dir / version）
```

依赖方向（无环）：

```text
zwico ─► views ─► state ─► logic ─► paths
  │        │        │        │
  │        └──► ui ─┘        └──► i18n（t()/语言探测）
  │              │
  └──────────────┴──► gpui / gpui_platform（sonorahq/gpui fork 469cee3）
logic 不依赖 gpui；ui 不依赖 logic/state/views。
```

---

## 2. 符号索引

### `src/crates/zwico/`

| 符号 | 作用 |
|---|---|
| `main()` | 单实例检查 → `gpui_platform::application().with_assets(Assets).run`：`set_quit_mode(Explicit)`、`actions::bind_keys`、`open_window`（无边框 960×720 居中、最小 780×560、`appears_transparent`、`app_id`）→ `state::init` → `Root::new` → `window::install` + `window::disable_maximize` → `on_window_should_close`（隐藏到托盘）→ 初始焦点 → `tray::install` |
| `WINDOW_TITLE` | `"Zwico"`（窗口标题 / 单实例唤醒查找用） |
| `actions::bind_keys` | 全局键绑定（`Zwico` / `Zwico && !TextInput` 上下文）+ `ui::input::bindings()` |
| `tray::install` | `tray-icon` 托盘：左键=显示主窗口；右键菜单「显示主窗口 / 退出」；事件经 `futures::mpsc` 进 GPUI 任务；退出时 `ops::is_busy()` 则只拉回窗口；`TrayHolder` 全局保活 |
| `single::is_second_instance` / `wake_existing` | `CreateMutexW("Local\\dev.qoder.rsicon.zwico.instance")` + `FindWindowW("Zwico")` + `ShowWindow/SetForegroundWindow` |
| `assets::Assets` | `AssetSource`：委托 `ui::icons::Assets` |

### `src/crates/state/`

| 符号 | 作用 |
|---|---|
| `lib::init(cx, viewport)` / `lib::app(cx)` | 创建 `AppState` 实体、注册全局 `Installed(Entity<AppState>)`、启动 `start()` |
| `app::AppState` | **全部状态**：`config` `view` `channel` `zed_path` `associations` `search` `selected` `ico_count` `busy` `progress` `loaded` `log` `dialog` `undo_status` `previews` `installations` `scanning` `ext_status` `default_icon_dir` `autostart` `app_reg` `toasts` `menu` `open_select` `select_active` `svg_ico` `svg_preview` + 三个 `Entity<TextInput>` + `channel_select_bounds` / `lang_select_bounds`（canvas 测量） |
| `app::AppState::visible` / `selected_list` / `stats` / `effective_custom_dir` / `to_targets` | 派生数据 |
| `app::AppState::push_toast` / `dismiss_toast` / `fail_encoded` / `succeed` / `append_logs` | 提示与日志出口（错误同时进浮层与日志） |
| `app::AppState::set_theme` / `toggle_theme` / `set_lang_pref` / `set_mode` / `set_custom_dir` / `use_default_dir` / `set_clear_cache` / `set_restart_explorer` / `set_startup_apply` / `set_startup_refresh_cache` / `set_watched_only` / `toggle_log_collapsed` / `set_sidebar_width` / `set_log_height` / `clamp_panel_sizes` | 配置变更 + 持久化 + 关联副作用（重新扫描/自动应用） |
| `app::AppState::set_search` / `clear_search` / `toggle` / `select_all_visible` / `invert_visible` / `clear_selection` | 列表与选择 |
| `app::AppState::add_watched` / `toggle_watched` / `add_custom_extensions` / `custom_watched` | 关注列表 |
| `app::AppState::set_dialog` / `confirm_dialog` / `open_row_menu` / `open_log_menu` / `close_menu` / `handle_menu_action` / `toggle_select` / `close_select` / `select_move` / `select_confirm` / `select_choose_channel` / `select_choose_lang` / `set_svg_ico_open` | 对话框 / 菜单 / 下拉 / SVG 工具开合 |
| `app::{AppView, DialogKind, SelectKind, Progress, Toast, MenuAction, MenuItem, MenuState, SvgIcoState, Stats, CHANNELS, LANGS, LANG_KEYS}` | 状态结构 |
| `ops_impl::AppState::start` / `refresh_environment` / `apply_loaded` / `after_loaded` / `maybe_startup_apply` / `reload` / `load_state` / `change_channel` / `refresh_undo_status` / `scan_ico_count` / `request_previews` / `inspect_watched` / `refresh_app_reg` / `toggle_autostart` | 启动与后台加载 |
| `ops_impl::run_icon_batch` / `run_apply` / `apply_selected` / `apply_all` / `repair_invalid` / `remove_selected` / `request_refresh` / `run_refresh` / `run_undo` | 批量写入 / 恢复 / 刷新 / 撤销（进度通道 + `BusyGuard` + 完成重扫） |
| `ops_impl::register_app` / `unregister_app` / `unregister_one` / `open_default_apps` | 应用注册与单扩展名移除 |
| `ops_impl::scan_zed` / `use_installation` / `pick_zed` / `pick_custom_dir` / `pick_icon_for` / `clear_icon_for` | 扫描与文件对话框 |
| `ops_impl::export_preset` / `import_preset` / `pick_svg` / `toggle_ico_size` / `convert_svg` / `save_ico` | 预设与 SVG→ICO |
| `config::Config` / `load` / `save` / `clamp_panel_sizes` / `clamp_sidebar_width` / `clamp_log_height` | `config.json`（serde camelCase，缺失字段默认）；面板尺寸夹紧（含单测） |
| `actions::{SelectAllVisible, UndoLast, ReloadList, Escape, Confirm, MenuUp, MenuDown, MinimizeWindow, HideWindow}` | 全局动作定义（GPUI `actions!`；无最大化动作） |
| `window::{MainWindow, hwnd, install, disable_maximize, hide_to_tray, show_main, wake_existing_window}` | 主窗口 Win32 控制（去 `WS_MAXIMIZEBOX` / ShowWindowAsync / FindWindowW；`unsafe` 已审批） |

### `src/crates/views/`

| 文件 | 入口 | 说明 |
|---|---|---|
| `root.rs` | `Root`（`new`, `render`） | 根视图：全局动作处理、拖拽状态 `DragState` / `ResizeGrab`、`observe_window_bounds` 夹紧、组合标题栏 / 主界面或设置页 / 日志 / 浮层；四类滚动 `ScrollHandle` |
| `titlebar.rs` | `render`, `channel_select` | 品牌区（`window_control_area(Drag)` 原生拖动，窗口无最大化样式）、忙碌徽标、通道下拉按钮（canvas 测量 bounds）、主题/设置/最小化/关闭按钮（`win_button`）；窄屏隐藏副标题 |
| `sidebar.rs` | `render`, `render_row`, `render_empty` | 搜索框（`TextInput` 实体 + 清除按钮）、关注筛选、纯 DOM 式滚动列表（自绘滚动条）、行（勾选/图标预览 + 图标 tooltip/扩展名/标签组/悬停动作/右键菜单）、空状态、底部动作与计数 |
| `content.rs` | `render`, `render_icon_card`, `render_actions_card`, `render_maintenance_card` | 进度条（确定/不确定动画）、失效提示条、两列卡片（图标来源单选 + 自定义目录字段；应用/恢复/撤销/SVG 入口；刷新/修复/附加动作摘要） |
| `settings.rs` | `render` | 设置页：外观与布局（主题/语言下拉/日志折叠/面板尺寸重置）、启动行为、应用注册（仅 zedg：状态/移除/手动扩展名/诊断/完整注册）、Zed 安装（路径/检测/选择/扫描结果）、刷新行为、配置与数据（预设）、快捷键、关于 |
| `log_panel.rs` | `render` | 日志面板：折叠/展开、计数、复制/清空、分级着色、行右键菜单、自绘滚动条（自动吸底由 Root 触发） |
| `dialogs.rs` | `render`, `render_confirm`, `render_svg_ico` | 确认框（remove/refresh/undo）与 SVG 转 ICO 对话框（遮罩点击关闭、`occlude`、卡片阻止冒泡） |
| `overlays.rs` | `render_toasts`, `render_menu`, `render_select` | 提示条栈（右上，宽 min(340, vw-32)）、右键菜单（236 宽、夹在窗口内）、通道/语言下拉浮层 |
| `lib.rs` | `tone`, `tipped`, `eid` | 色调映射与小工具 |

### `src/crates/ui/`

| 文件 | 导出 | 说明 |
|---|---|---|
| `theme.rs` | `Theme`, `ThemeKind`, `ActiveTheme`, `Theme::init`, `tone`, `pop_shadow` | 深/浅两套色值（`styles.css` 变量逐值对应）、透明度色、阴影 `0 14px 36px` |
| `metrics.rs` | 常量 | `RADIUS` 10 / `RADIUS_SM` 7 / `RADIUS_DIALOG` 12、`FONT_UI` Segoe UI / `FONT_MONO` Cascadia Mono、窗口 960×720 / 最小 780×560、`SIDEBAR_*` 200/288/420、`CONTENT_MIN` 380、`LOG_*` 72/150/420、`MAIN_MIN` 260、`CHROME_HEIGHT` 56、`RESIZER` 6 |
| `icons.rs` | 常量（`CHECK`…）+ `Assets` | 26 个内嵌 SVG 图标 |
| `image.rs` | `image_from_bgra`, `image_from_rgba` | 像素缓冲 → `Arc<RenderImage>`（GPUI 纹理 BGRA） |
| `button.rs` | `Button`, `ButtonVariant` | `.btn` 全系列：Default / Primary / Danger / DangerSolid / Attention / Tool / On；`icon_only`（30×30）/ `mini`（11.5px）/ `tiny`（22×22）/ `wide` / `dialog`（min-w 88）/ `spinner` / `tooltip` / `on_click`；禁用实色灰 |
| `pill.rs` | `Pill`, `Tag`, `Tone` | 胶囊（2×9 / 11px）与小标签（1×6 / 10.5px，可带图标） |
| `card.rs` | `Card` | 卡片：title / hint / action / child，10px 圆角、`10/12/11` 内边距、gap 8 |
| `switch.rs` | `Switch` | 32×18 轨道 + 12×12 滑块，选中 accent-soft + accent 滑块；整行可点，悬停标签变亮 |
| `spinner.rs` | `Spinner` | `loader-circle.svg` + 0.7s 旋转动画 |
| `toast.rs` | `ToastItem`, `ToastTone` | 左侧 3px 色条 + 文本 |
| `tooltip.rs` | `Tip`, `TooltipContent`, `attach`, `build` | 自绘 tooltip 内容（32px 图标 / mono 标题 / 说明），110ms 延迟，GPUI tooltip 机制定位 |
| `input.rs` | `TextInput`, `InputEvent`, `FocusFallback`, `bindings`, `INPUT_CONTEXT` | 单行输入（`EntityInputHandler`：IME、选区、鼠标、复制粘贴、Ctrl+A 等）；`set_text` / `with_text` / `is_focused` / `set_placeholder` |
| `scrollbar.rs` | `overlay` | 自绘滚动条（`ScrollHandle` 驱动的 Element，9px 轨道内 5px 圆角滑块） |

### `src/crates/logic/`

| 文件 | 符号 | 作用 |
|---|---|---|
| `registry.rs` | `get_default_value` `set_default_value` `delete_key` `key_exists` `key_state` `list_subkeys` `KeyState`；`set_named_value` `get_named_value` `remove_named_value` `value_names` `delete_key_tree` | HKCU 封装；Classes 相对路径前缀只在 `full_path`；错误 `reg_error`（key `back.regError`） |
| `zed.rs` | `Channel`（`ALL`, `name_key`, `prog_id_prefix`, `app_name`, `exe_name`, `as_key`, `from_key`, `scoop_app_name`, `owns_prog_id`）、`detect_zed_path`、`scan_installations`、`Installation`、`find_from_uninstall_registry` / `find_from_common_paths` / `find_from_scoop` / `prefer_gui_exe` / `read_shim_target`、`scan_from_*` | 通道定义、安装探测与全量扫描 |
| `association.rs` | `list_associations` `list_associations_with_classes` `inspect_extension` `read_user_choice` `is_applications_prog_id` `FileAssociation` `ProgIdSource` `ExtStatus` `LookupCache` `build_association` `read_icon_snapshot` | 双源枚举（带缓存：归属/图标快照/可达性）、UserChoice 只读、扩散影响面 `shared_with` |
| `icon.rs` | `IconTarget` `IconMode`（serde lowercase）`IconState` `IconOutcome` `BatchReport` `system_icon_for` `parse_icon_value` `inspect_icon_value` `resolve_icon_value` `set_icon` `remove_icon` `batch_set_icons` `batch_remove_icons` | 图标解析与批量写入；`Applications\` 迁独立 ProgID（D41）；PNG→ICO 回退链（D40） |
| `iconrender.rs` | `Rgba` `render_icon(value, size) -> Option<Arc<Rgba>>` `png_to_ico` | GDI 取图标 → BGRA；缓存（值+尺寸）；`unsafe` 已审批 |
| `register.rs` | `normalize_extension` `is_valid_extension` `prog_id_for` `prog_id_description` `register_application` `unregister_application` `unregister_one_extension` `application_registration_status` `AppRegistration` `SingleRemoval` | 应用注册（仅 zedg，候选注册） |
| `refresh.rs` | `notify_system` `clear_icon_cache` `restart_explorer` | SHChangeNotify / 清缓存 / 重启 Explorer；`unsafe` 已审批 |
| `undo.rs` | `UndoSnapshot` `UndoEntry` `UndoStatus` `status` `capture` `read` `save` `clear` `restore` | 撤销快照（`undo.json`，一次性） |
| `ops.rs` | `is_busy` `BusyGuard` `LogLevel` `LogLine` `info/info_p/warn_p/error_p` `action_label` `failure_log` `select_channel` `load` `bootstrap` `ApplyRequest` `apply_icons` `remove_icons` `refresh_explorer` `undo_status` `undo_last` `scan_ico_count` `scan_zed_installations` `inspect_extensions` `preview_icon` `default_icon_dir` `notify_icon_refresh` `open_default_apps_settings` `is_autostart_enabled/set_autostart` `inspect_application_registration` `register_application` `unregister_application` `unregister_extension` `read_svg_file` `save_ico_file` `save_preset_file` `load_preset_file` `build_preset_text` `convert_svg_to_ico` `preview_svg` | 应用级同步操作（原 Tauri command 层） |
| `autostart.rs` | `is_enabled` `set_enabled` | HKCU Run 项 |
| `presets.rs` | `PRESET_FORMAT/VERSION` `PRESET_GROUPS` `all_preset_extensions` `is_valid_extension` `split_extensions` `Preset` `build` `to_text` `parse` `file_name` | 预置扩展名与预设包（解析错误 key 化） |
| `svg_ico.rs` | `ICO_SIZES` `rasterize_svg` `pack_ico` `build_ico` `render_preview` `format_bytes` | resvg 光栅化 + PNG 内嵌 ICO |
| `icon_info.rs` | `Tone` `IconDescription` `base_name` `channel_exe_name` `describe_icon` `source_kind_key` | 展示推断（图标来源标签/色调/详情） |
| `clock.rs` | `timestamp_slug_now` `format_timestamp` | 本地时间（Win32 时间 API；`unsafe` 已审批） |
| `text.rs` | `encoded` `encoded_str` `short_reason` | i18n key + 参数的字符串编码 |

### `src/crates/i18n/` 与 `paths/`

| 符号 | 作用 |
|---|---|
| `i18n::{Lang, LangPref, set, get, detect, resolve}` | 语言状态与系统语言探测（`GetUserDefaultUILanguage`） |
| `i18n::{t, tf, t_encoded, render}` | 翻译 / 占位替换（参数内嵌编码串递归翻译） / 错误还原 / 日志行渲染 |
| `paths::{APP_IDENTIFIER, CONFIG_FILE, UNDO_FILE, app_data_dir, config_path, undo_path, generated_icons_dir, default_icon_dir, version}` | `%APPDATA%\dev.qoder.rsicon` 路径与默认图标目录 |
| `ui::Theme`（由 state 初始化） | 全局主题；`i18n::set` 在配置加载后立即生效保证首帧语言正确 |

---

## 3. 运行时调用链

```text
启动   main() → single::is_second_instance（第二实例：wake_existing 后退出）
       → application().with_assets().run:
           set_quit_mode(Explicit) → actions::bind_keys
           → open_window(appears_transparent, 960×720) → state::init(cx, viewport)
             → AppState::new（Config::load + clamp、i18n::set、Theme::init、创建三个 TextInput 并订阅）
             → AppState::start：refresh_environment（默认图标目录/自启动/应用注册/关注状态/ico 计数）+ bootstrap 任务
             → Root::new（FocusFallback、observe app、observe_window_bounds）
             → window::install(handle, hwnd) → window.on_window_should_close(隐藏到托盘)
             → 初始焦点 → tray::install
           → cx.activate(true)

后台   cx.spawn(async |this, cx| { cx.background_spawn(ops::xxx).await; this.update(...) })
       - 批量写入/恢复额外建 futures::mpsc 进度通道，前台任务逐条更新 AppState.progress

加载   ops::bootstrap：list_subkeys("") → select_channel → load_with_classes（复用 classes + 检测/复用 Zed 路径）
       → list_associations_with_classes（LookupCache）→ Loaded → apply_loaded（清理选中、追加日志、预取预览、after_loaded：启动刷新 + 自动应用）
       → 自动通道提示（toast 5s）+ refresh_undo_status

应用   ActionsCard → app.apply_selected/apply_all/repair_invalid → run_apply → run_icon_batch
       → 后台：BusyGuard → ops::apply_icons（undo::capture → icon::batch_set_icons（每项前回调进度）→ 日志行
         → undo::save → notify_log）
       → 前台：busy=false、progress=None、追加日志/提示 → reload()（复用 zed_path）→ refresh_undo_status

恢复   reset 按钮 → DialogKind::Remove → confirm_dialog → remove_selected → run_icon_batch(ops::remove_icons…)

撤销   Ctrl+Z/按钮 → DialogKind::Undo → confirm_dialog → run_undo → 后台 ops::undo_last（undo::restore + clear_undo）
       → reload() + refresh_undo_status

刷新   request_refresh（勾选重启则 DialogKind::Refresh → confirm → run_refresh）
       → 后台 BusyGuard + ops::refresh_explorer（notify →〔清缓存〕→〔重启〕）

预览   apply_loaded/set_search/toggle_watched_only → request_previews：对可见行的 current_icon 去重
       → 后台 ops::preview_icon(value, 32)（GDI → BGRA 缓存）
       → 前台 ui::image::image_from_bgra → previews[value]（None 显示虚线占位）
       → 行内 16px 显示；悬停图标 tooltip 用 32px 原图 + 标题 + 详情

扫描   settings「自动检测」→ app.scan_zed → 后台 ops::scan_zed_installations → installations；单结果自动采用
       「手动选择」→ rfd FileDialog(.exe) → zed_path；日志 manualZed

预设   export_preset：后台 rfd save_file(.json) + ops::save_preset_file（presets::build/to_text）
       import_preset：后台 rfd pick_file + ops::load_preset_file + presets::parse → 写 Config.mode/custom_dir/per_extension
       （只改界面配置，不写注册表）

SVG    ActionsCard「SVG 转 ICO」→ set_svg_ico_open(true) → 对话框
       pick_svg：rfd(.svg) + ops::read_svg_file → ops::preview_svg(100) → svg_preview
       convert_svg：后台 ops::convert_svg_to_ico（svg_ico::build_ico：rasterize_svg×N + pack_ico）
       save_ico：rfd save(.ico) + ops::save_ico_file → toast icoSaved，关闭对话框

关窗   标题栏 × → state::window::hide_to_tray（后台线程 ShowWindowAsync SW_HIDE）
       Alt+F4 / 任务栏关闭 → on_window_should_close → hide_to_tray + false（不关闭窗口）
       托盘左键 / 菜单「显示主窗口」→ show_main（ShowWindowAsync SW_SHOW + activate_window）
       托盘「退出」→ ops::is_busy() ? show_main : cx.quit()

拖拽   竖向/横向 resizer：on_mouse_down（记录 DragState，双击复位）→ on_drag(ResizeGrab) + on_drag_move
       → app.set_sidebar_width/set_log_height(persist=false)（状态更新重绘）
       → on_mouse_up/out → app.persist()
       窗口 resize → observe_window_bounds → app.clamp_panel_sizes（变更才写盘）

快捷键 Root（key_context "Zwico", track_focus）on_action：
       SelectAllVisible / UndoLast（打开撤销确认）/ ReloadList / Escape（对话框→SVG→菜单→下拉→清空选择）
       / Confirm（对话框→下拉→应用选中）/ MenuUp/MenuDown / Minimize/Hide
       TextInput（key_context "TextInput"）内：Backspace/Delete/Left/Right/Shift+方向/Home/End/Ctrl+A/V/C/X
```

---

## 4. 注册表键位图

相对 `HKCU\Software\Classes`（拼接发生在 `logic/registry.rs::full_path`）；★ = 已批准的其他 HKCU 写入/读取例外。

| 键 / 值 | 操作 | 位置 |
|---|---|---|
| `<扩展名>` 默认值 | 读（传统 ProgID） | `association.rs::effective_prog_id` |
| ★ `Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\<ext>\UserChoice` → `ProgId` / `OpenWithProgids` | 读（实际生效关联，**禁写**） | `association.rs::read_user_choice` / `register.rs` |
| `<ProgID>\shell\open\command` 默认值 | 读（归属规则 3） | `zed.rs::owns_prog_id` |
| `<ProgID>` 键 | 判存在（写前校验，避免造孤儿键） | `icon.rs::set_icon` / `remove_icon` |
| `<ProgID>\DefaultIcon` 键 | 建 / 判存在（`key_state` 一次打开）/ **递归删** | `registry.rs` / `icon.rs::remove_icon` |
| `<ProgID>\DefaultIcon` 默认值 | 读 / 写（三种来源 + 逐项图标 + 迁移写入独立 `ZedG.<ext>`） | `association.rs::read_icon_snapshot`、`icon.rs::set_icon` |
| `<ProgID>\DefaultIcon` 原值 | 读（写前快照，供撤销） | `undo.rs::capture` |
| `Classes` 子键列表 | 读（源 A 扩展名键、源 B 通道 ProgID，**每次加载只枚举一次**） | `ops::bootstrap` / `ops::load` |
| ★ `Software\Microsoft\Windows\CurrentVersion\Uninstall\<子键>` 的 DisplayName / InstallLocation | 读（安装路径探测） | `zed.rs::find_from_uninstall_registry` / `scan_from_uninstall` |
| ★ `Software\RegisteredApplications` → `ZedG`；`Software\ZedG\Capabilities` | 读/写（应用注册，仅 ZedG） | `register.rs` |
| ★ `Software\Microsoft\Windows\CurrentVersion\Run` 的 `Zwico` 值 | 读/写（开机自启动） | `autostart.rs` |

文件系统侧：`refresh.rs` 删 `%LOCALAPPDATA%\IconCache.db` 与 `…\Explorer\thumbcache_*.db`；起停 `explorer.exe`。
应用数据侧：`%APPDATA%\dev.qoder.rsicon\{config.json, undo.json, generated-icons\}`。

---

## 5. 依赖

**workspace crates**：gpui / gpui_platform（`sonorahq/gpui` fork `469cee3`，git 依赖）· anyhow 1 · serde 1 / serde_json 1 · futures 0.3 · unicode-segmentation 1 · raw-window-handle 0.6 · image 0.25（png）· resvg 0.49 · tray-icon 0.26 · rfd 0.15 · windows-registry 0.2 · windows-result 0.2 · windows 0.58（Shell / WindowsAndMessaging / Gdi / Foundation / Threading）· windows-sys 0.61（Foundation / Globalization / Security / SystemInformation / Threading / Time / UI_Shell / UI_WindowsAndMessaging）· winresource 0.1（build）

**工具链**：rust-toolchain.toml 固定 `1.100.0`；`.cargo/config.toml` MSVC `+crt-static` 与别名 `build-installer`（`cargo run -p xtask --release -- package`）；打包需本机或 CI 的 `makensis`（NSIS 3.x，`xtask::find_makensis` 查 PATH / scoop / Program Files）。

---

## 6. 已知不一致 / 限制（详见 DESIGN §5）

1. 安装包为每用户 NSIS（`%LOCALAPPDATA%\Programs\Zwico`，`RequestExecutionLevel user`，无代码签名）；卸载保留 `%APPDATA%\dev.qoder.rsicon`；便携版 `Zwico-vX.Y.Z.exe` 照常提供。
2. 版本号唯一来源：根 `Cargo.toml` 的 `[workspace.package].version`。
3. 工具提示贴指针显示（非元素居中）；自绘滚动条不响应拖拽；托盘菜单硬编码中文；标题栏无最大化按钮（窗口不支持最大化，双击标题栏不会最大化）。
4. exe 图标为 `src/assets/windows/zwico.ico`（占位图来源 `app-icon.png`）。
5. 旧版 `localStorage` 配置不迁移；首次启动为默认配置。
