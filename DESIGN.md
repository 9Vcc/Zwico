# DESIGN.md — 设计说明与决策记录

对象：`Zwico`（Zed 文件关联图标管理工具，GPUI 原生版）。本文记录**为什么这样设计**。

沿革：egui 版 → Tauri 2 + React 版（2026-10，D1–D43）→ **GPUI 原生版**（2026-12，D44–D48）。D1–D43 仍记录有效约束，涉及实现载体的部分已随 GPUI 迁移重写；D44 起记录本次迁移与后端优化。旧 React/Tauri 代码已从仓库移除（git 历史可查）。

---

## 1. 目标与非目标

**目标**

- 让 Zed 在 Windows 上注册的文件关联不再一律显示通用图标，而是按扩展名区分。
- 全程只改当前用户配置（HKCU），普通权限双击即用。
- 原生 Rust + GPUI 界面（无 WebView），样式与旧 React 版**像素级对齐**（同一设计系统）。

**非目标**

- 不做"改变默认打开程序"（只动图标，不写/改 `UserChoice`）。
- 不做系统级（HKLM）关联管理；不做通用关联编辑器（范围限定为"确实由本通道 Zed 打开"的扩展名）。

---

## 2. 关键约束

| 约束 | 出处 | 后果 |
|---|---|---|
| 文件关联只写 `HKCU\Software\Classes` | `logic/registry.rs::full_path` | 无需 UAC；换用户/换机器需重设 |
| `UserChoice` 只能读不能写 | `logic/association.rs::read_user_choice` | 归属"以实际生效者为准"，工具不越权改写 |
| 其他已批准 HKCU 写入点 | `Run`（自启动）、`RegisteredApplications` / `Software\ZedG`（应用注册） | 均只能用户显式触发 |
| ProgID 形态不唯一 | 安装器 / `Applications\` / 系统命名（`md_auto_file`） | 枚举必须多源合并（D2） |
| Explorer 有图标缓存 | `logic/refresh.rs` 删 `IconCache.db` + `thumbcache_*.db` | 光写注册表看不到变化，需三档刷新（D9） |
| GPUI 主线程只做 UI | 所有注册表/文件系统/对话框经 `cx.background_spawn` | 主线程阻塞会冻结窗口 |
| 关闭 = 隐藏到托盘 | `state/window.rs::hide_to_tray` + `zwico/tray.rs` | 进程常驻；退出只能经托盘菜单 |

---

## 3. 机制基线

- 图标查找链：`HKCU\Software\Classes\<扩展名>` 默认值 → ProgID → `<ProgID>\DefaultIcon` 默认值。
- `DefaultIcon` 语法 `<图标文件>[,索引]`：`imageres.dll,-102`（负数=资源 ID）、`"C:\path\zed.exe",0`（含空格必须加引号）。
- 删除 `<ProgID>\DefaultIcon` 子键即回到"Explorer 自行猜图标"，这就是"恢复默认"的实现，因此**不需要备份原值**。
- GPUI fork（`sonorahq/gpui` `469cee3`）：Windows 后端为 DirectX 11；无边框窗口用 `TitlebarOptions.appears_transparent` + 自绘标题栏；`window_control_area(Drag)` 返回 `HTCAPTION`，由系统处理拖动与双击最大化；`QuitMode::Explicit` 让关闭最后一个窗口不自动退出；`RenderImage` 纹理原生按 BGRA 组织。
- 托盘用 `tray-icon`（右键原生菜单、左键事件），自启动直接读写 `HKCU\...\Run`，单实例用命名互斥体 + `FindWindowW` 唤醒。

---

## 4. 设计决策

### D1 · 注册表访问收口到 `registry.rs`

全部封装在 `logic/registry.rs`：`get_default_value` / `set_default_value` / `delete_key` / `key_exists` / `list_subkeys`（相对 `Software\Classes`，前缀拼接只在 `full_path`），以及 **HKCU 根相对**的 `set_named_value` / `get_named_value` / `remove_named_value` / `value_names` / `delete_key_tree`（供应用注册与自启动）。D45 新增 `key_state`（一次打开同时拿存在性与默认值）。错误统一 `reg_error` 带完整键路径，错误码按 HRESULT 0x80070002 判断不存在。已批准例外：`zed.rs` 卸载表、`association.rs` `FileExts`。

### D2 · 关联枚举"双源合并"，ProgID 归属三规则

`logic/association.rs::list_associations_with_classes`：源 A 遍历扩展名键解析**实际生效** ProgID（`UserChoice` 优先 → 扩展名默认值）；源 B 补通道自有前缀的 ProgID 键；按扩展名去重排序。归属判定 `Channel::owns_prog_id` 三规则：① 自有前缀 ② `Applications\<exe 名>` ③ `<ProgID>\shell\open\command` 含本通道 exe 名（大小写不敏感；覆盖 `md_auto_file` 等系统命名）。D45 增加遍历内缓存（D45）。

### D3 · 共享 ProgID 不拆分，只做醒目提示

`Applications\ZedG.exe` 被所有"用打开方式关联到 Zed"的扩展名共用。不自动创建 per-extension ProgID 隔离（改写用户关联结构超出边界）；用 `is_applications_prog_id` 标记为 `shared_prog_id`，UI 显示橙色"共享 N"标签 + 悬停列出受影响扩展名；写入行为见 D41。

### D4 · 三种图标模式，自定义缺失一律回退系统图标

`resolve_icon_value`（`logic/icon.rs`）：`System` 走 `system_icon_for` 映射（40+ 扩展名 → 5 个 imageres 资源，兜底 `-102`）；`App` 写 `"<zed.exe>",0`；`Custom` 按 `<ext>.ico` → `<ext>.png`（包装为 ICO，D40）→ `default.ico` → `default.png` → 系统图标；**缺失即回退并记录回退清单**（日志 `back.fallback`）。逐项 `custom_icon` 优先级最高。`Custom` 只查单层。

### D5 · Zed 路径检测四级回退 + 手动兜底

`detect_zed_path`（`logic/zed.rs`）：卸载注册表 → 常见目录 → scoop shim 解析（支持自定义根）→ `%USERPROFILE%\scoop\apps\<包>\current[\bin]`（**优先包根 GUI exe**，避免关联指向 console 子系统的 `bin\` shim 导致闪黑窗）。界面"手动选择…"兜底。

### D6 · 通信模型：单进程直接调用 + 后台执行器（取代 Tauri invoke/事件）

- **无 IPC、无 DTO 序列化**：界面直接读写 `state::AppState`（GPUI Entity）；`logic::ops` 的同步操作由 `state::ops_impl` 放进 `cx.background_spawn` 执行，结果经 `this.update(cx, ...)` 写回。
- 批量写入的逐项进度经 `futures::channel::mpsc::unbounded` 送回界面线程（`Progress { current, total, extension }`），驱动进度条。
- 后端唯一跨线程状态是 `logic::ops::BUSY: AtomicBool`（`BusyGuard` 持有），只服务托盘「退出」判断。
- 代价：无（原先的协议同步面消失）；`views` 只能通过 `AppState` 的方法触发动作，保持单向数据流。

### D7 · busy 串行 + 写完自动重扫

写操作期间 `busy = true` 禁用通道/操作/刷新并显示进度条；`apply` / `remove` / `refresh` / `undo` / `register` 在完成后 `reload()` 重扫（复用已检测的 Zed 路径，只重读关联），保证"已设置/默认"徽标与注册表一致。`progress = None` 且 `busy` 时显示不确定进度条。

### D8 · 确认流程与关窗拦截（已随 D39 调整）

确认对话框三类：`remove`（删 DefaultIcon，不可撤销但有快照可撤销一次）、`refresh`（仅勾选重启 Explorer 时，桌面短暂消失）、`undo`（一次性）。关闭窗口（标题栏 × / Alt+F4 / 任务栏关闭）一律 **隐藏到托盘**，不再弹退出确认——关闭已不是退出（D39）。危险/可见副作用操作只能由用户显式触发。

### D9 · 刷新拆三档，默认"通知 + 清缓存"，重启 Explorer 需勾选并确认

`refresh_explorer` 始终 `SHChangeNotify`；清缓存与重启 Explorer 由设置页复选框控制（默认勾清缓存、不勾重启）。清缓存对占用文件"跳过继续"；`taskkill` 非零退出码不算错误；重启后等 2 秒再拉起。

### D10 · 批量操作失败不中断，末尾汇总成一条错误

`batch_set_icons` / `batch_remove_icons` 逐项尝试，失败收进 `failures`，末尾 `failure_log` 汇总"X 项中 Y 项失败（ext: 原因; …）"。回退（`fell_back`）与共享迁移（`migrated`）同样汇总成日志。

### D11 · 布局与样式约定（GPUI 版）

- 布局：根列 = 标题栏（自动）/ 主区（`flex_1`，保底 180px）/ 日志拖拽条 6px / 日志面板；主区行 = 侧栏（`--sidebar-w`）| 6px 拖拽条 | 内容区（进度/提示条常驻 + 滚动卡片区）。无 CSS grid，全部用 flex 等价实现；显式两列卡片容器（D29）。
- 主题：`ui/src/theme.rs` 两套 `Theme`（与旧 CSS 变量逐值对应，含 alpha），组件只通过 `cx.theme()` 取色。
- 分层：`ui`（设计系统 + 通用控件）→ `views`（纯展示 + `AppState` 动作回调）→ `state`（全部状态与异步编排）→ `logic`（纯逻辑，不依赖 GPUI）。
- 交互控件：自绘 tooltip / 右键菜单 / 下拉 / 对话框 / 滚动条（D27/D32/D46）。
- 键盘：GPUI action + key context：全局键绑定在 `"Zwico"`（非输入态用 `"Zwico && !TextInput"`），输入框内编辑键绑定在 `"TextInput"` 上下文且优先级更高。

### D12 · 控制台与日志双轨

release 隐藏控制台（`windows_subsystem`）；逻辑模块保留带前缀 `println!`（debug 可见：`[关联]`/`[图标]`/`[批量]`/`[刷新]`/`[应用注册]`/`[检测]`）；**用户可见日志走 `LogLine { key, params, level }`**，由界面按当前语言渲染并按级别着色。

### D13 · 体积与运行时的取舍（GPUI 版）

无 WebView2 依赖；GPUI/DirectX 11 直接编译进 exe；`.cargo/config.toml` 用 `+crt-static` 静态链接 CRT（单 exe 可分发，便携版仍提供）；release profile 体积优先（`opt-level="s"` + lto + strip + codegen-units=1）。debug 构建较慢（GPUI 未优化），日常可用 `cargo run`。

### D14 · 视觉规范（egui 版定的，逐版沿用，GPUI 版像素级实现）

- **层级**：深色四级灰阶——窗口底 `#0f1115` → 顶栏/日志 `#15181e` → 侧栏 `#1a1d24` → 卡片 `#1a1d24`（输入底 `#0c0e12`、悬停 `#22262e`）；浅色白卡片 + `#f5f6f9` 底，靠 1px 描边区分。
- **统一构件**：卡片（10px 圆角、`10/12/11` 内边距、gap 8）、胶囊徽标（2×9 / 11px）、小标签（1×6 / 10.5px）、列表行（30px 高、整行点击、悬停高亮、选中左侧 3px 强调条 + accent-soft）、主按钮、危险描边/危险实心按钮、注意按钮、工具按钮（accent-soft 底 + accent 描边）。
- **禁用态必须实色**：`disabled-bg` / `disabled-fg`（不给透明度）。
- **布局容量**：窗口 960×720、最小 780×560；日志默认 150px。
- 具体色值、圆角、字号、间距见 `ui/src/theme.rs` 与 `ui/src/metrics.rs`（D46）。

### D15 · 启动自动选择通道

`ops::select_channel`：① 注册表已有该通道 ProgID ② 检测到 exe ③ 回退 stable；`bootstrap` 一次完成"选通道 + 检测 + 枚举"并写自动化日志/提示。当前通道探测不到时再全量扫描一次并自动选用第一个候选。

### D16 · 主题持久化（config.json）

主题随 `Config` 存于 `%APPDATA%\dev.qoder.rsicon\config.json`（取代 WebView `localStorage`）；`Theme::init` 切换全局主题。

### D17 · 迁移到 Tauri 的取舍（历史记录，已被 D44 取代）

旧 React 版因样式生产力从 egui 迁到 Tauri/WebView；GPUI 版证明"原生 Rust 也能有完整样式系统"（Theme、变量驱动、自绘控件），于是再次迁移并去掉 WebView。

### D18 · 五个逻辑模块分叉（历史；单源码后失效）

Tauri 版相对 egui 版分叉（批量汇报、缓存枚举等）。GPUI 版以 Tauri 版源码为基线**单源维护**（`logic` crate），不再有双仓同步问题；此后的优化记为 D45。

### D19 · busy 由 RAII 守卫持有，只读操作不置 busy

`logic::ops::BusyGuard`：`acquire()` 置忙并返回守卫，`Drop` 复位（任何返回路径含 `?` 与 panic 展开）。`bootstrap` / `load` / `scan_ico_count` / `undo_status` 等只读操作不置 busy。

### D20 · 新能力的落点与边界

图标失效检测（`icon::inspect_icon_value`，`IconState::Missing`）、一键修复（前端筛 missing 复用 `apply_icons`）、写入前快照 + 一次性撤销（`logic/undo.rs`，`undo.json`）、逐项图标（`IconTarget.custom_icon` 最高优先）、预设导入导出（仅 `.json` ≤1 MiB，导入只改界面配置，需显式「应用」）、写入后自动通知（仅 `SHChangeNotify` 自动；清缓存/重启 Explorer 仍需显式触发）。**为何只有通知可以自动**：`SHChangeNotify` 无副作用；其余属破坏性/可见副作用。

### D21 · UI 分层与约定（GPUI 版）

- **依赖**：`views → state → logic / paths`；`views → ui → gpui`；`state → ui / i18n / logic`；`ui` 不依赖 `logic`/`state`。
- **状态**：全部在 `state::AppState`（配置、列表、选中、搜索、日志、对话框、菜单、下拉、浮层提示、预览图、SVG 工具、输入框实体…）。视图只读 `app.read(cx)`，事件用 `app.update(cx, |app, cx| app.method(cx))`。
- **输入框**：`ui::input::TextInput`（`EntityInputHandler` 实现，支持中文 IME 组合、选区、复制粘贴）；失焦经 `on_mouse_down_out` 延迟交还根视图焦点（`FocusFallback`），保证全局快捷键。
- **反馈**：每个异步动作都有「忙碌指示 + 进度条 + 浮层提示 + 日志」四重反馈；失败统一 `fail_encoded()`（浮层 + 错误日志同时落地）。
- **配置持久化**：`config.json`（含主题、语言、来源模式、图标目录、逐项图标、两个刷新开关、侧栏宽度、日志高度、折叠态、启动行为、关注列表、关注筛选）；面板尺寸读取/窗口 resize 时都经夹紧；拖动中间值不落盘，松手/双击复位时写入。

### D22 · 无边框窗口 + 自绘标题栏（GPUI）

`WindowOptions { titlebar: TitlebarOptions { appears_transparent: true, title }, window_min_size, .. }`：系统标题栏隐藏，Windows 后端保留 `WS_THICKFRAME`（可缩放 + 系统阴影/圆角），标题栏由 `views/titlebar.rs` 自绘；品牌区用 `.window_control_area(WindowControlArea::Drag)` 走系统 `HTCAPTION` 实现原生拖动；**窗口按钮只有最小化与关闭**（`window.minimize_window()` / `state::window::hide_to_tray`——按要求移除最大化控件）。开窗后 `state::window::disable_maximize` 用 `SetWindowLongPtrW` 去掉 `WS_MAXIMIZEBOX` 样式，使标题栏双击不再最大化（保留 `WS_THICKFRAME`，边缘缩放不受影响）。Alt+F4/任务栏关闭由 `window.on_window_should_close` 拦截并隐藏。窗口 960×720 居中，最小 780×560。

### D23 · 图标预览：GDI 渲染成 BGRA，直接上传纹理

`logic/iconrender.rs`：`SHDefExtractIconW`（支持负数资源 ID）→ `GetIconInfo` → `GetDIBits` 32bpp → alpha/AND 掩码处理 → 面积平均缩放到 32×32，缓存按（值，尺寸）记忆化。GPUI `RenderImage` 原生 BGRA：`state::ops_impl::request_previews` 在后台取位图，前台用 `ui::image::image_from_bgra` 构纹理；**去掉了旧版的 PNG 编码 + base64 + WebView 解码**。列表行显示 16px（请求 32px 一次兼顾悬停放大）；任一步失败返回 `None`，行内显示虚线占位；悬停图标时自绘 tooltip 显示 32px 大图 + 扩展名 + 来源详情。

### D24 · SVG 转 ICO：改为 Rust 侧 resvg（取代前端 Canvas）

`logic/svg_ico.rs`：`usvg` 解析 → `resvg::render` 按尺寸等比光栅化（与旧 Canvas `drawImage(img,0,0,size,size)` 一致）→ 自写 PNG 内嵌 ICO 容器（`ICONDIR + ICONDIRENTRY[] + PNG`，256 用 0 表示）。尺寸 16/24/32/48/64/128/256。预览用 `render_preview`（最长边 ≤100，不放大）转 `RenderImage`。`generated_ico_is_readable_by_system` 用系统 API 读回验证容器可被 Windows 识别。后端只提供受约束的文件命令：`read_svg_file`（`.svg` ≤4 MiB）/ `save_ico_file`（`.ico` ≤4 MiB）。依赖：`resvg 0.49`（与 GPUI 自带同版本）。

### D25 · Zed 安装自动扫描

`zed::scan_installations`：卸载注册表 → 常见目录 → scoop（shim + apps）→ PATH，去重并按通道/路径排序；`scan_zed` 只有一个结果时自动采用，多个时列出供点击选用。

### D26 · 布局尺寸的边界约束（state/config.rs）

`clamp_sidebar_width`（200–420，内容区至少 380）、`clamp_log_height`（72–420，主区至少 260 并扣 `CHROME_HEIGHT` 56）；所有拖拽（`views/root.rs` 的 `DragState` + `on_drag_move`）与窗口 resize（`observe_window_bounds` → `clamp_panel_sizes`）都必须经过；持久化值读取时立即夹紧；`Config::clamp_*` 有单测。双击拖拽条恢复默认（288 / 150）。响应式：宽度 ≤1080 收紧内边距（12→10），≤900 单列 + 侧栏 `min(230, 38vw)` + 隐藏竖向拖拽条 + 隐藏标题栏副标题 + 设置页单列与栏目竖排/安装项换行，高度 ≤620 内边距 8。

### D26b · Grid 子项显式列位（历史）

旧 CSS 的 Grid 自动放置问题在 GPUI 的 flex 布局下不存在；保留此条作为"隐藏一个子项不能让布局顺位漂移"的教训。

### D27 · 交互控件的自绘约定（tooltip / 下拉 / 预览）

- **提示**：`ui::tooltip::Tip`（`text` / `title` / `icon`）+ `tooltip::attach` 挂到带 id 的元素；显示延迟 110ms；内容视图 `TooltipContent` 按旧 `.tooltip` 样式（panel 底、stroke-strong 描边、7px 圆角、阴影、padding 7×10、max-width 340、32px 图标、mono 标题、11.5px 说明）。由 GPUI 的 tooltip 机制托管：**贴着指针显示并在边缘自动翻转/夹紧**（与旧 CSS"相对元素居中在上方"位置略有差异，见 §5）。
- **下拉**：`state.open_select` + `views/overlays.rs::render_select`，按钮位置由 `canvas` 写入 `channel_select_bounds` / `lang_select_bounds`（`Rc<RefCell<Option<Bounds>>>`）测量；浮层菜单右对齐、下移 4px、`min-width 180 / max-width 288`、带描边与阴影；点击遮罩（`occlude`）关闭；↑↓ 移动高亮、Enter 选中、Esc 关闭；当前项 accent-soft + accent 文字，键盘高亮 bg-hover。
- **右键菜单**：`views/overlays.rs::render_menu`（宽 236、行 30px 估算夹在窗口内、`occlude` 遮罩、`menu-backdrop` 点击外部关闭、Esc 关闭；分隔/禁用/危险项样式同旧 `.ctxmenu`）。
- **卡片高度**：内容列 `align-items: start`（`items_start`），卡片高度贴合内容。

### D28 · 操作卡片的元素编排

「操作」卡：应用到选中（主按钮，带数量）→ 应用到全部 / 恢复默认（并排）→ 分隔 → 撤销上次操作 + 说明 → 分隔 → SVG 转 ICO（工具按钮）。刷新与修复卡：失效徽标 + 一键修复（attention）→ 立即刷新（主按钮）→ 附加动作摘要 + 「调整」链接 → 重启警告条。

### D29 · 卡片区显式两列容器

内容区 `.content` = flex row + 两个 flex col（左 = 图标设置；右 = 操作 / 刷新与修复），窄屏（≤900）自动堆叠单列（`flex-col`，列 `flex_none w_full`）。进度条与失效提示条在滚动容器之外常驻。

### D30 · 控件的视觉层级

刷新卡主操作是"立即刷新"主按钮，清缓存/重启 Explorer 开关移到设置页、卡片只显示摘要；开关选中态"轻"：浅底（accent-soft）+ 强调色边框/滑块（`ui/switch.rs`）。

### D31 · 设置页与应用内视图切换

`AppState.view: Main | Settings`（不新开窗口）；两列设置网格（主列 flex-grow 1.12 / 侧列 0.88，`max-w 1280`，整体 `max-w 1180` 页头；≤900 单列）。左列 = 外观与布局（含语言、日志折叠、面板尺寸重置）/ 启动行为 / 应用注册（仅 zedg）/ Zed 安装；右列 = 刷新行为 / 配置与数据 / 快捷键 / 关于。两处保留"尾巴"：图标卡里的 Zed 状态行 +「管理」跳转；刷新卡附加动作摘要 +「调整」。

### D32 · 右键菜单统一自绘

列表行菜单：选中/取消选中、指定专属图标…、清除专属图标、复制 ProgID（hint 显示值）、复制当前图标值（无值时禁用）。日志行菜单：复制本条 / 复制全部 / 清空日志（危险色）。两者都带点击外部/Esc 关闭与遮罩 `occlude`（防止点击穿透——实测踩坑：未 `occlude` 时点遮罩会穿透触发下方单选卡）。

### D34 · 国际化：字典 JSON + 后端 key

- 字典：`src/assets/i18n/{zh,en}.json`（编译期嵌入，键集一致由 `i18n::tests::dictionaries_have_same_keys` 校验，当前 434 条）。`t(key)` 取当前语言（缺失回退中文再回退 key）；`tf(key, params)` 替换 `{0}` 占位；**参数值本身是编码串（含 `\u{1}`）时递归翻译**；`t_encoded` 还原后端错误；`render(key, params)` 渲染日志行。
- 后端：日志与错误只返回 key（`LogLine { key, params, level }` 或 `text::encoded(key, &[参数])`）。D45 修复了旧版把未翻译 key 塞进日志参数的问题（`channel.zedg` / `actionLabel.apply` / `source.*` 现在在 `logic` 侧先用 `i18n::t` 翻译）；补上了旧版硬编码在组件里的文案 key（失效提示条、`toast.icoSaved`、`toast.dismiss`、滚动条/拖拽提示、SVG/预设错误、关于页存储说明改为 config.json）。
- 语言：`LangPref = auto | zh | en` 存配置；`auto` 用 Win32 `GetUserDefaultUILanguage` 判断主语言是否为中文；切换语言时同步更新输入框 placeholder、关闭打开中的菜单并重绘整树。

### D35 · 关联注册（边界扩张的唯一例外）

`logic/register.rs`：仅用户显式触发（设置页按钮 / 应用注册），只写 HKCU `Software\Classes`，绝不碰 `UserChoice`；扩展名已指向其他程序一律跳过（`TakenByOther`）；已指向本通道视为已关联；ProgID 描述写 `"<大写扩展名> 文件"`（资源管理器"类型"列友好显示）。

### D36 · UserChoice 的优先级，与「为何不改写它」

双击按 `UserChoice` → `Classes\<ext>` 默认值解析。`UserChoice` 带 Hash 完整性保护，程序写入会被忽略甚至重置。本工具选择不改写它：`inspect_extension` 报告真实状态，设置页用颜色徽标（生效/被覆盖/未关联）统计，并提供「打开 Windows 默认应用设置」按钮（唯一官方途径）。已评估但暂不做自行实现 Hash 算法改写 `UserChoice`。

### D38 · 应用注册（仅 zedg 通道）

四层写入（全部 HKCU）：`RegisteredApplications` 条目 `ZedG → Software\ZedG\Capabilities`；Capabilities；每个扩展名的 `ZedG.<ext>` ProgID（类型描述 + DefaultIcon + 打开命令）；`Classes\.<ext>\OpenWithProgids` 挂候选 + `Classes\Applications\ZedG.exe`。只做候选注册，不写 UserChoice、不改 `Classes\<ext>` 默认值。移除注册清理上述全部条目。注册表 `values()` 迭代器直接产出 `(String, Value)`（无 Result 包装），`open` 默认只读——写操作一律走 `create`（旧经验 D40）。

### D39 · 托盘常驻、开机自启动、状态同步（GPUI 原生实现）

- **托盘**（`zwico/tray.rs`，`tray-icon 0.26`）：左键显示主窗口；右键原生菜单「显示主窗口 / 退出」。托盘事件经 `futures::mpsc` 无界通道送入 GPUI 前台任务；`TrayIcon` 放全局（`TrayHolder`）保活。
- **关窗 = 隐藏到托盘**：标题栏 × 调 `hide_to_tray`；Alt+F4/任务栏关闭由 `on_window_should_close` 拦截并隐藏；`QuitMode::Explicit` 保证 GPUI 不因"窗口关闭"自动退出。隐藏/显示经 Win32 `ShowWindowAsync(SW_HIDE / SW_SHOW)` 在后台线程发出（避免重入 GPUI 消息派发）；显示后调 `window.activate_window()`。
- **退出**：只有托盘菜单「退出」调 `cx.quit()`；若 `logic::ops::is_busy()` 为真，只把主窗口拉回前台让用户看到进度，不退出。旧的"busy 关窗确认"流程移除（关闭已不是退出）。
- **开机自启动**（`logic/autostart.rs`）：以系统为准、不存应用配置；`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `Zwico` 值 = `"<exe 路径>"`；启动时读、切换即写/删。
- 托盘菜单文案硬编码中文（系统级 UI，暂缓跟随语言）。

### D40 · 默认图标目录、PNG 支持与启动自动应用

- **默认目录**（`paths::default_icon_dir`）：exe 同级 `icon` → CWD `icon` → CWD 父目录 `icon`（dev 的 CWD 是仓库根）。配置留空 = 跟随默认（运行时传生效目录，不写回配置）；`iconDir` 输入的 placeholder 显示默认目录，输入框实际值仍为空（同旧行为）。
- **PNG 支持**：`icon.rs` 中 `<ext>.png` / `default.png` 原样嵌入 ICO 容器（`iconrender::png_to_ico`，宽高取自 IHDR，1–256）缓存到 `appData\generated-icons\`，关联指向缓存文件。
- **启动自动应用**：`startup_apply` 开启且自定义模式下，应用启动 / 切模式 / 换目录时自动执行一次「应用到全部」；`last_auto_apply` 记录 `(channel|目录)` 组合防止重扫后死循环（`state::app::maybe_startup_apply`）。边界：只写 DefaultIcon，不建 ProgID、不碰 UserChoice。

### D41 · 共享 ProgID 的图标串台与独立 ProgID 迁移

`set_icon` 检测 `Applications\` 前缀（大小写不敏感）→ 图标写到按扩展名独立的 `ZedG.<ext>` ProgID（类型描述 + DefaultIcon + 打开命令），**跳过共享 ProgID 的 DefaultIcon 写入**；`BatchReport.migrated` 记录并在日志提示用户到系统「默认应用」重新设为默认。

### D42 · 单实例保护（命名互斥体 + 唤醒）

`zwico/single.rs`：进程启动即 `CreateMutexW("Local\\dev.qoder.rsicon.zwico.instance")`；`ERROR_ALREADY_EXISTS` 时 `FindWindowW(null, "Zwico")` 找已有主窗口并 `ShowWindow(SW_SHOW/SW_RESTORE)` + `SetForegroundWindow`，新进程退出。首个进程持有互斥体句柄直到退出（`OnceLock`）。无 IPC 协议（暂不需要"打开文件唤起"）。

### D43 · 版本号单一数据源与覆盖安装保护

- **版本号**：唯一来源 = 根 `Cargo.toml` 的 `[workspace.package].version`；`paths::version()` 返回 `env!("CARGO_PKG_VERSION")`，标题栏/设置页/关于页直接用；`build.rs` 把版本写入 exe 的 VERSIONINFO（`winresource`）。发布流程 = 更新 `.github/workflows/CHANGELOG.md` 的 `## vX.Y.Z` 段落 + 改 workspace version → 提交 → 打同名 tag `vX.Y.Z`。`release.yml` 先校验 tag 与 `cargo metadata` 的 zwico 版本一致，再跑 `cargo test --workspace --locked` 与 `cargo clippy --workspace --all-targets --locked -- -D warnings`，安装 NSIS 后 `cargo build-installer`（`xtask`：`cargo build --release --locked` → 暂存 → `makensis installer/zwico.nsi`）产出 `Zwico_X.Y.Z_x64-setup.exe`，并另存便携版 `Zwico-vX.Y.Z.exe` 与 `SHA256SUMS.txt`；从 CHANGELOG 提取说明并用 `gh release` 幂等发布（tag 重推时更新说明、覆盖附件）。
- **NSIS 每用户安装包（`installer/zwico.nsi`）**：`RequestExecutionLevel user` 装到 `$LOCALAPPDATA\Programs\Zwico`，无需管理员、不弹 UAC；界面语言按 `GetUserDefaultUILanguage` 自动选中/英；创建开始菜单文件夹（程序 + 卸载）与桌面快捷方式；写 `HKCU\...\Uninstall\Zwico` 登记（DisplayName/DisplayVersion/Publisher/DisplayIcon/InstallLocation/URLInfoAbout/UninstallString/QuietUninstallString/NoModify/NoRepair/EstimatedSize）并保留 `InstallDirRegKey` 记忆安装路径。
- **覆盖安装保护**：应用关窗即隐藏到托盘常驻，安装 / 卸载前用 `taskkill /F /T` 结束运行中的 `Zwico.exe` / `zed-file-assoc-gui.exe` 再覆盖文件。安装时可从旧版 Tauri（≤ v0.0.4）升级：清理 `$LOCALAPPDATA\Zwico`（或旧卸载登记里的自定义目录，仅当确实含旧 exe 且不是本次安装目录）、旧卸载键 `...\Uninstall\dev.qoder.rsicon`、旧 WebView 数据 `$LOCALAPPDATA\dev.qoder.rsicon` 与旧开始菜单快捷方式；保留 `%APPDATA%\dev.qoder.rsicon` 配置。若 `Run\Zwico` 已存在则改写为新路径。静默安装 / 卸载（`/S`）不弹提示框；卸载删除程序目录、快捷方式、卸载登记与 Run 值，但保留 `%APPDATA%\dev.qoder.rsicon`（仅非静默时提示用户）。

### D44 · GPUI 迁移与 workspace 结构（对齐 WispMusic）

2026-12 将前端从 React/Tauri 整体替换为 GPUI 原生界面，**像素级对齐**旧版设计系统，并重组为与 WispMusic 一致的 workspace：

- 根 `Cargo.toml`（`members = ["src/crates/*", "xtask"]`、`default-members = ["src/crates/zwico"]`、workspace 依赖统一版本；GPUI 用同一个 `sonorahq/gpui` fork 提交）；`rust-toolchain.toml` 固定 1.100.0；`.cargo/config.toml` 静态 CRT + `build-installer` 别名；`xtask/` 负责 release 构建与 NSIS 打包（对齐 WispMusic）。
- crates 分层：`zwico`（二进制：入口/快捷键/托盘/单实例/AssetSource）→ `views`（GPUI 视图）→ `state`（`AppState`）→ `logic`（纯逻辑）+ `paths` + `i18n`；`ui` 仅依赖 gpui/serde/image/anyhow。
- 资源集中 `src/assets/`：`icons/*.svg`（26 个内联图标转文件，`ui::icons::Assets` 实现 `AssetSource`）、`i18n/*.json`、`windows/zwico.ico`（winresource）、`tray.png`、`logo*.svg`。
- **配置存储从 `localStorage` 改为 `%APPDATA%\dev.qoder.rsicon\config.json`**（旧 WebView 配置不自动迁移；`about.storage` 文案同步更新为 config.json）。读写为原子写（临时文件 + rename）；读取时按视口夹紧面板尺寸；拖动条中间值不落盘，松手/双击复位才写。
- 移除了 Node/pnpm/Vite/React/Tauri 全部依赖与目录；`CODE_REVIEW.md`（针对旧代码）一并移除。
- 像素级迁移方法见 D46；原生能力替换见 D47。

### D45 · 后端逻辑优化（GPUI 迁移同期）

1. **枚举缓存（`association.rs`）**：一次遍历内 `LookupCache` 记忆化三类查询——① `owns_prog_id` 规则 3 的 `shell\open\command` 读取（按 ProgID 小写）② DefaultIcon 快照（`has_default_icon` / `current_icon` / `icon_state`，按 ProgID 小写；共享 `Applications\ZedG.exe` 的几十个扩展名只读一次注册表）③ 图标可达性 `Path::exists`（按 DefaultIcon 原始值；`imageres.dll,-102` 只 stat 一次）。`build_association` 原来是"判存在 + 读默认值"两次 `open`，新增 `registry::key_state` 一次打开同时取回；`inspect_extension` 复用同一缓存。
2. **`bootstrap` 只枚举一次 `Software\Classes`**：`list_associations_with_classes` 复用 `select_channel` 已经读到的子键列表（旧实现枚举两次）。
3. **`load` 复用已知 Zed 路径**：`ops::load(channel, known_zed)` 在已知路径仍存在时跳过 `detect_zed_path`（旧实现每次重载都扫卸载注册表 + scoop/PATH）；同时修复"手动选择的 Zed 路径在下次重载被检测结果覆盖"的问题（`reload()` 传入当前 `zed_path`）。
4. **预览管线去 PNG/base64**：GDI 产出的 BGRA 直接构 `RenderImage`（D23），缓存命中返回 `Arc<Rgba>`；前端请求去重（值 → 32px）。
5. **`scan_ico_count` 序号守卫**：异步结果回来时校验 `ico_scan_seq`，旧目录的结果不会覆盖新目录。
6. **日志参数翻译修复**：`back.autoChannel` / `back.zedMissing` / `back.autoUseZed` / `back.undoDone` 的参数由 key 预先 `i18n::t`；`actionLabel.*` 同理；修复 `undo_last` 在无快照时返回硬编码中文"没有可撤销的操作"的 bug（改为 `back.noUndo` key）；`short_reason` 未知错误返回 `back.unknownError`。
7. **预设解析错误 key 化**：`preset.err.{json,shape,format,version}`、`svg.err.{empty,parse,encode,size}`、`toast.icoSaved` 等新 key（旧版是硬编码中文 thrown Error，英文界面会中英混杂）。
8. **DTO/协议层移除**：不再序列化 `AssociationDto` 等结构跨 IPC；`logic` 直接返回 `FileAssociation` / `LogLine` / `UndoStatus` 等结构体。`serde` 仅用于 `config.json` / `undo.json` / 预设 / 主题/语言枚举。
9. **原生能力去插件**：rfd 取代 tauri-plugin-dialog（同样的原生对话框 + 标题/过滤器）；GPUI 剪贴板取代 plugin-clipboard-manager；`tray-icon` 直接使用；自启动直写注册表；单实例用互斥体（D47）。

### D46 · 像素级迁移方法与验证

- 颜色：`styles.css` 的 CSS 变量逐值转成 `Theme` 的 `Rgb/Rgba`（`rgba(...)` 的 alpha 按 0.14→0x24、0.45→0x73、0.62→0x9e 等换算）；组件只从 `cx.theme()` 取色。
- 排版与间距：字号 / 行高 / padding / gap / 圆角 / 边框宽度全部按 CSS 原值写入（`metrics.rs` 存公共常量）；根视图统一 `Segoe UI` 13px、行高 1.33（≈ normal），等宽 `Cascadia Mono`；中文由 DirectWrite 系统回退到微软雅黑。
- 布局映射：CSS grid/`position:fixed` → GPUI flex + 根容器相对定位的绝对浮层；`box-shadow: inset 3px 0 0 accent` → 选中行左侧 3px 强调条；`::after` 伪元素拖拽条 → 子元素 + `group_hover`；开关、单选、复选框用等价几何自绘。
- 滚动条：`ui/scrollbar.rs` 自绘（9px 轨道内 5px 圆角滑块，`stroke_strong`），覆盖列表 / 内容区 / 设置页 / 日志；滚动时由 `on_scroll` 触发 `refresh_windows` 重绘。
- 响应式：断点 1080 / 900 / 620 与 CSS 媒体查询一一对应（内边距、单列布局、侧栏宽度、隐藏拖拽条与标题栏副标题、设置页栏目竖排等）。
- 验证方式：迁移期间用旧 React 版（浏览器 dev-mock）与 GPUI 版逐屏截图对比（`target/` 下脚本，未入库）；并用鼠标/键盘自动化覆盖下拉、右键菜单、确认框、SVG 对话框、搜索输入、快捷键、拖拽条、隐藏到托盘与单实例唤醒、最大化/还原、浅色主题、780×560 窄窗口。差异项记录在 §5。

### D47 · 原生能力替换清单（Tauri 插件 → 直接依赖 / Win32）

| 旧（Tauri 插件） | 新（GPUI 版） |
|---|---|
| tauri-plugin-dialog | `rfd 0.15`（`state::ops_impl` 后台线程调用；标题/过滤器来自 i18n） |
| tauri-plugin-clipboard-manager | GPUI `cx.write_to_clipboard(ClipboardItem::new_string(..))` |
| tauri-plugin-autostart | `logic/autostart.rs`（HKCU Run 项，`registry::*_named_value`） |
| tauri-plugin-single-instance | `zwico/single.rs` 命名互斥体 + `FindWindowW` 唤醒 |
| tray-icon feature | `tray-icon 0.26` + `Menu`/`MenuEvent`/`TrayIconEvent` + 无界通道 |
| WebView 窗口 API | `Window::minimize_window / zoom_window / activate_window` + `state::window` 的 Win32 隐藏/显示 |
| WebView 的 `navigator.language` | `GetUserDefaultUILanguage` 主语言判断 |
| JS `Date.toLocaleString` 等 | `logic/clock.rs`（Win32 `GetLocalTime` / `FileTimeToSystemTime` / `SystemTimeToTzSpecificLocalTime`） |
| Canvas 光栅化 SVG | `resvg 0.49`（D24） |
| 资源 `app-icon.png`/`icons/` | winresource（`src/assets/windows/zwico.ico`，版本资源） |

### D48 · `unsafe` 审批清单与托盘/弹层约定

- 允许 `unsafe` 的模块（每处带 `// SAFETY：`）：`logic/refresh.rs`、`logic/iconrender.rs`、`logic/clock.rs`、`state/window.rs`（隐藏/显示 + `disable_maximize` 改窗口样式 + 单实例唤醒）、`zwico/single.rs`。其他模块出现 `unsafe` 需先更新本表。
- 自绘浮层（右键菜单、下拉、对话框遮罩、提示条）必须 `occlude` 或 `stop_propagation`，否则点击会穿透到下方控件（实测：未 `occlude` 的下拉遮罩点击"关闭"的同时点中了下面的"自定义图标目录"单选卡）。
- 行列表不用虚拟化（旧 HTML 也是整表 DOM；≤500 行 GPUI 每帧渲染无压力），换得与旧版完全一致的布局/右键/悬停行为（曾试 `uniform_list`：行宽不随侧栏拉伸，标签无法右对齐）。
- 图标子元素与行主区都带 tooltip 时嵌套 tooltip 可用（子级命中优先）。

---

## 5. 已知限制

| 限制 | 影响 | 位置 |
|---|---|---|
| 安装包未签名 | NSIS 每用户安装包无代码签名，SmartScreen 可能提示未知发布者 | `installer/zwico.nsi` |
| 工具提示位置 | GPUI 内置 tooltip 贴指针显示并自动翻转，不是旧版"相对元素居中在上方" | `ui/tooltip.rs` |
| 滚动条不可拖拽 | 自绘滚动条仅显示位置（滚轮/触控板可用）；旧 HTML 可拖 | `ui/scrollbar.rs` |
| 托盘菜单硬编码中文 | 不随界面语言切换 | `zwico/tray.rs` |
| 共享 ProgID 无法逐项隔离 | 仍按 D3/D41 提示 + 迁移 | D41 |
| 旧版 localStorage 配置不迁移 | 首次启动为默认配置 | D44 |
| 真机写操作回归未做 | 为避免改动本机真实关联，未执行应用/恢复/撤销/应用注册/自启动切换的实测；这些路径由单测（预设/配置/SVG ICO/守卫）与只读路径真机验证覆盖，需用户在安全环境点验 | 验证待办 |
| titlebar 右键 | `HTCAPTION` 区域右键可能弹出系统窗口菜单（旧版无） | D22 |
| 不支持最大化 | 按用户要求移除最大化控件并去掉 `WS_MAXIMIZEBOX`；Win+Up/贴靠等系统快捷键不再能最大化该窗口 | D22 |
| 高 DPI 图标预览 | 固定按 32px 提取；>100% 缩放下系统可能选更大图标源 | D23 |
| 无自动更新 | 同旧版 | — |

---

## 6. 待决问题

1. 是否引入代码签名（NSIS 安装包与便携版 exe 目前均未签名，SmartScreen 会提示未知发布者）；安装包形态（NSIS 每用户安装 + 便携版）已恢复，见 D43。
2. 自绘 tooltip 是否改为"相对元素居中 + 上下翻转"以完全对齐旧版位置（当前用 GPUI 内置机制）。
3. 自绘滚动条是否支持拖拽滑块与悬停变亮（`text_weak`）。
4. 托盘菜单与 `prog_id_description` 是否跟随界面语言（需要跨层同步 i18n 到系统级 UI）。
5. `icon/` 样例目录（本机数据）是否入库或移到示例目录。
