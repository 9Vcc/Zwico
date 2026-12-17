# AGENTS.md — 协作与操作规范（GPUI 版）

给在这个仓库里干活的 AI / 开发者。设计**为什么**见 `DESIGN.md`，**东西在哪**见 `PROJECT_MAP.md`，用法见 `README.md`。

---

## 1. 项目速览

`Zwico`：Zed 文件关联图标管理工具，Windows 专用。技术栈：Rust 1.100（edition 2024）+ GPUI（`sonorahq/gpui` fork，提交固定在根 `Cargo.toml` 的 `[workspace.dependencies]`）。Cargo workspace，目录结构对齐 WispMusic：

```text
installer/   NSIS 安装脚本（zwico.nsi）：每用户安装、语言自动、覆盖安装清理旧 Tauri、卸载保留配置
xtask/       打包助手：cargo build-installer = release 构建 → 暂存 → makensis
src/crates/
  zwico   二进制：入口 / 快捷键绑定 / 托盘 / 单实例 / 资源源
  views   GPUI 视图：titlebar / sidebar / content(卡片) / settings / log_panel / dialogs / overlays / root
  state   AppState 实体：配置、异步编排、动作、窗口控制
  ui      设计系统与通用控件：theme / button / switch / pill / card / input / tooltip / toast / spinner / scrollbar / icons
  logic   纯逻辑核心（不依赖 GPUI）：registry / zed / association / icon / iconrender / register / refresh / undo / + ops / autostart / presets / svg_ico / icon_info / clock / text
  i18n    中英字典、语言探测、t()/tf()/t_encoded()
  paths   应用数据目录、默认图标目录、版本号
src/assets/   内嵌资源（icons/*.svg、i18n/*.json、windows/zwico.ico、tray.png、logo*）
```

只写 HKCU，无需管理员；无 WebView、无 Node 依赖。

---

## 2. 命令

```bash
cargo run                                # 开发运行
cargo build                              # 调试构建（target/debug/Zwico.exe）
cargo build --release                    # 发布构建（体积优先 + 静态 CRT，单 exe）
cargo build-installer                    # release 构建 + NSIS 安装包（target/installer/Zwico_<版本>_x64-setup.exe，需 makensis）
cargo test --workspace                   # 单元测试（logic 53 / state 4 / i18n 2）
cargo clippy --workspace --all-targets   # 静态检查（保持零告警）
```

**发布流程**（`.github/workflows/release.yml` 按 tag 触发）：把 `.github/workflows/CHANGELOG.md` 的「未发布」改成 `## vX.Y.Z` 段落 → 改根 `Cargo.toml` 的 `[workspace.package].version`（构建同步 `Cargo.lock`）→ 提交后打同名 tag `git tag vX.Y.Z && git push origin vX.Y.Z`。CI 会校验 tag 与 `cargo metadata` 的 zwico 版本一致（不一致直接失败），再跑 `cargo test --workspace --locked` 与 clippy `-D warnings`，安装 NSIS 后 `cargo build-installer` 生成 `Zwico_X.Y.Z_x64-setup.exe`，并上传安装包、便携版 `Zwico-vX.Y.Z.exe` 与 `SHA256SUMS.txt`；更新说明从 CHANGELOG 对应版本段落提取；tag 重推幂等。不要手动改 Release 附件，改 tag/重推即可。

界面自查：`cargo run` 后人工点验（无法在无头环境验证）。临时截图脚本曾放在仓库外，不入库。
单元测试中的 `iconrender` / `association` / `zed` 用例会读取本机注册表或系统图标（存在则验证、不存在不失败），不要在测试里执行**写操作**。

---

## 3. 硬约束（违反即错误）

1. **文件关联只写 `HKCU\Software\Classes`**。禁 HKLM / HKCR / 提权（不要加 manifest、不要 `requestedExecutionLevel`）。已批准的其他 HKCU 写入点仅限：
   - `Software\Microsoft\Windows\CurrentVersion\Run`（开机自启动，`logic/src/autostart.rs`）；
   - `Software\RegisteredApplications` 与 `Software\ZedG\Capabilities`（应用注册，`logic/src/register.rs`，仅 ZedG 通道、用户显式触发）；
   - `%APPDATA%\dev.qoder.rsicon\` 下的 `config.json` / `undo.json` / `generated-icons\`（`paths`）；
   - 安装 / 卸载脚本（`installer/zwico.nsi`）写 `HKCU\...\Uninstall\Zwico`、`Run` 的 `Zwico` 值、开始菜单 / 桌面快捷方式，程序文件装到 `$LOCALAPPDATA\Programs\Zwico`（`RequestExecutionLevel user`，无管理员）。
2. **绝不写 `FileExts\<扩展名>\UserChoice`**（只读，`logic/src/association.rs::read_user_choice`）。Windows 对该键有完整性保护，写了要么失败要么破坏用户的默认应用设置。
3. **注册表路径一律相对路径**：`Software\Classes` 前缀的拼接只发生在 `logic/src/registry.rs::full_path`；已批准的例外：`zed.rs`（卸载表 `UNINSTALL_KEY`）、`association.rs`（`FileExts`）、`registry.rs` 的 HKCU 根相对函数（`set_named_value` 等，供 autostart / 应用注册使用）。新增例外要记入 DESIGN.md。
4. **耗时/阻塞操作必须在后台执行器里跑**：所有注册表 / 文件系统 / 原生对话框 / 批量写入经 `state/src/ops_impl.rs` 用 `cx.background_spawn(...)` 调度；禁止在 GPUI 主线程同步执行。视图层（`views`）不得直接调用 `logic` 的写操作或对话框，只能通过 `Entity<AppState>` 的动作方法。
5. **`restart_explorer` 与 `delete_key` 是破坏性/可见副作用操作**：只能由用户显式触发且必须经过确认对话框（`state::DialogKind` + `views::dialogs`）。禁止出现在任何"自动流程""启动即执行""测试用例"里。
6. **不按单一安装形态收窄逻辑**：安装器（`Zed.<ext>`）/「打开方式」（`Applications\ZedG.exe`）/ 系统命名（`md_auto_file`）都要覆盖；自定义图标缺失要**回退并说明**（回退清单进日志），不要静默跳过或整批失败。共享 ProgID（`Applications\*`）不得写 DefaultIcon，迁移到独立 ProgID 并在日志提示（D41）。
7. **busy 只能经 `logic::ops::BusyGuard` 置位**（RAII，`Drop` 时复位）。只读操作不置 busy（只读命令不阻塞退出/隐藏）。
8. **用户可见的信息必须经状态/日志/提示送到界面**：release 隐藏控制台，`println!` 只是调试手段。回退、跳过、失败明细都要出现在日志面板（`LogLine` 的 `level` 分 info/warn/error）或浮层提示里。
9. **关联注册（`register.rs`）是唯一会改变「打开方式」的功能**：只能由用户在设置页显式触发并经过确认对话框 / 明确按钮，禁止进入自动流程 / 启动流程 / 测试用例；扩展名已指向其他程序时必须跳过并报告，不得覆盖（DESIGN D35）。**应用注册（D38）只做候选注册，不写 UserChoice、不改扩展名默认值**。
10. **一切用户可见文案必须走 i18n**：字典在 `src/assets/i18n/{zh,en}.json`（两份键集必须一致，有单测）；后端日志/错误只返回 key（`logic::text::encoded(key, &[参数])`，或直接 `"back.xxx"` key），界面用 `i18n::t / tf / t_encoded / render` 还原。新增文案两份字典都要加（当前 434 条）。
11. **`unsafe` 只允许出现在已批准的模块**：`logic/src/refresh.rs`（SHChangeNotify）、`logic/src/iconrender.rs`（GDI/Shell 取图标）、`logic/src/clock.rs`（Win32 时间 API）、`state/src/window.rs`（ShowWindowAsync / FindWindowW 等）、`zwico/src/single.rs`（命名互斥体）。每处调用点都要配 `// SAFETY：` 说明；新增 unsafe 模块要记入 DESIGN.md。
12. **系统托盘**是唯一的退出入口（`zwico/src/tray.rs`）；关窗（标题栏 × / Alt+F4）只能「隐藏到托盘」。busy 时托盘「退出」只把窗口拉回前台，不退出。托盘菜单文案硬编码中文（系统级 UI，暂不跟 i18n，沿用旧决定）。

---

## 4. 代码风格

**Rust 侧：**

- 中文注释；模块顶部 `//!` 说明职责与系统机制；不写复述代码的注释。
- `anyhow::Result` 用于底层逻辑；跨层错误用 `logic::text::encoded`（带 i18n key 的字符串），界面用 `i18n::t_encoded` 还原。
- 纯函数测试放被测文件底部；依赖本机注册表的用例写成"存在则验证、不存在不失败"。
- 数据在 crate 间直接传递 Rust 结构体（无 serde 协议层）；仅 `config.json` / `undo.json` / 预设文件走 `serde`。需要存 JSON 的结构体用 `#[serde(rename_all = "camelCase")]`。

**GPUI / 前端侧：**

- **状态只存在于 `state::AppState` 一处**；`views` 只读状态、通过 `app.update(cx, |app, cx| app.method(cx))` 触发动作；`ui` 不依赖 `state`/`logic`。
- 颜色一律走 `ui::Theme`（`cx.theme()`，深/浅两套），禁止在视图里写死颜色；`rgba(0x00000000)` 仅作透明占位。语义色按 `-soft` / `-border` 成对使用；禁用态给显式实色（DESIGN D14）。字号、间距、圆角对齐 `src/styles.css` 迁移来的数值（见 DESIGN D44）。
- 所有可交互控件配自绘 tooltip（`ui::tooltip::Tip` / `Button::tooltip`），不用原生 title。
- 异步动作必须有「忙碌 + 结果」反馈：`busy` 驱动进度条与全禁用，失败一律 `fail_encoded()`（浮层提示 + 错误日志同时落地），成功 `succeed()`。
- 自绘浮层（右键菜单 / 下拉 / 对话框遮罩 / 提示条）必须 `.occlude()` 或阻止事件传播，避免点击穿透。
- SVG 图标放 `src/assets/icons/*.svg` 并在 `ui/src/icons.rs` 注册常量；`svg().path(icons::XXX)` 着色用 `.text_color(...)`（不继承父级 hover 色，需显式设置）。
- 窗口关闭/隐藏：视图只调用 `state::window::hide_to_tray`；开窗时 `main.rs` 注册 `on_window_should_close` 拦截。
- 布局尺寸的边界约束在 `state/src/config.rs`（`clamp_sidebar_width` / `clamp_log_height`），所有拖拽与窗口 resize 都必须经过；`lib/layout.ts` 的数值已迁入 `ui/src/metrics.rs`。
- i18n 的 `t` / `tf` 的参数替换会自动递归翻译内嵌的编码错误串；日志参数里不要塞未翻译的 key。

---

## 5. 改动放哪里

| 需求 | 落点 |
|---|---|
| 新增 Zed 通道 | `logic/src/zed.rs` 的 `Channel` 枚举 + 属性方法 + `tests::channel_key_roundtrip` + `views` 标题栏选项（`CHANNELS` 用 `Channel::ALL` 自动覆盖）+ i18n `channel.*` |
| 新注册表操作语义 | `logic/src/registry.rs` 加函数，别在调用方直接 `CURRENT_USER` |
| 关联枚举规则调整 | `logic/src/association.rs::list_associations_with_classes`（缓存结构 `LookupCache`）与 `zed.rs::owns_prog_id`（归属三规则） |
| 新图标模式 / 改映射表 | `logic/src/icon.rs` 的 `IconMode` + `resolve_icon_value` + `logic/src/icon_info.rs` + `views/src/content.rs` 的 `MODES` + i18n `mode.*` |
| 新系统图标映射 | `logic/src/icon.rs::system_icon_for` 的 match 分支 + `tests::system_icon_mapping` 断言 |
| 新的图标状态判定 | `logic/src/icon.rs::inspect_icon_value` + `views/src/sidebar.rs` 的标签渲染 |
| 新的刷新强度 / 缓存路径 | `logic/src/refresh.rs` + `state::ops_impl::run_refresh` + `views/src/content.rs::render_maintenance_card` |
| 图标预览的渲染细节 | `logic/src/iconrender.rs`（GDI 链 → BGRA，直接交 `ui::image::image_from_bgra` 上传纹理）；改完跑 `cargo test iconrender` |
| SVG → ICO 相关 | `logic/src/svg_ico.rs`（resvg 光栅化 + `pack_ico`）+ `state::ops_impl` 的 `pick_svg/convert_svg/save_ico` + `views/src/dialogs.rs`；改容器结构后**必须**跑 `svg_ico::tests::generated_ico_is_readable_by_system` |
| 窗口控制 / 标题栏 | `views/src/titlebar.rs` + `state/src/window.rs`；按钮只有最小化 / 关闭；关闭务必走「隐藏到托盘」（`hide_to_tray`），不要 `remove_window`；不要恢复最大化按钮 / 双击最大化 |
| 快捷键 / 全局动作 | `state/src/actions.rs` 定义动作 + `zwico/src/actions.rs` 绑键 + `views/src/root.rs` 的 `on_action` 处理 |
| 托盘 / 单实例 / 开机自启动 | `zwico/src/tray.rs` / `zwico/src/single.rs` / `logic/src/autostart.rs` + `schemas`（无） |
| 面板尺寸与拖拽边界 | `ui/src/metrics.rs` 常量 + `state/src/config.rs` 夹紧 + `views/src/root.rs` 的拖拽处理（`ResizeGrab` + `on_drag_move`） |
| 新命令 / 新异步动作 | `logic/src/ops.rs`（同步实现）+ `state/src/ops_impl.rs`（后台调度 + 状态写回）；不要把 `logic` 调用塞进视图 |
| 界面样式 | `ui/src/theme.rs`（色值）+ 对应控件/视图；禁止视图内硬编码颜色 |
| 界面结构 / 状态 / 流程 | 状态与流程改 `state/src/app.rs` / `ops_impl.rs`；纯展示改 `views/src/*` |
| 新增可撤销写操作 | 参考 `ops::apply_icons`：写前 `undo::capture` → 写 → `undo::save`（新写入路径要自己接上） |
| 新增文案 | `src/assets/i18n/zh.json` + `en.json` 同时加；日志 key 以 `back.` 开头 |
| exe 图标 / 版本资源 | `src/assets/windows/zwico.ico` + `src/crates/zwico/build.rs`；换图后同步 `app-icon.png` |
| 安装包 / 打包 | `xtask/src/main.rs`（`package`：release 构建 → 暂存 → `makensis`）+ `installer/zwico.nsi`（NSIS MUI2，脚本需 UTF-8 BOM）；改完跑 `cargo build-installer` 并真机装 / 卸验证；CI 产物名 `Zwico_<版本>_x64-setup.exe` |
| 新增依赖 | 根 `Cargo.toml` 的 `[workspace.dependencies]` + 成员 crate `xxx.workspace = true`；**先问** |

---

## 6. 验证清单（改完必做）

1. `cargo build` 无警告；`cargo test --workspace` 全绿；`cargo clippy --workspace --all-targets` 无新增告警。
2. `cargo run` 启动真实应用做真机回归（未做真机验证的改动不得声称完成）：
   - 主界面：列表图标预览、标签、悬停行显示动作按钮与提示、搜索（含中文输入）、关注筛选；
   - 标题栏：拖拽移动、最小化、主题切换、设置开关、通道下拉（点击外部关闭、↑↓ Enter Esc）；双击标题栏不应最大化（无最大化控件，已去 `WS_MAXIMIZEBOX`）；
   - 列表右键菜单（选中/专属图标/清除/复制）、日志右键菜单（复制/清空）、点击外部关闭、Esc 关闭；
   - 确认对话框（恢复默认 / 撤销 / 重启 Explorer）与 SVG 转 ICO 对话框（选择文件 → 转换 → 保存）；
   - 侧栏与日志拖拽条：拖动、边界夹紧、双击复位；
   - 快捷键：Ctrl+A（输入框内为全选文本）、Ctrl+Z（打开撤销确认）、Ctrl+R、Enter、Esc；
   - 窗口：关闭（标题栏 × 与 Alt+F4）= 隐藏到托盘且进程仍在；托盘左键/菜单恢复；托盘退出；busy 时托盘退出只拉回窗口；二次启动唤醒已有窗口；
   - 设置页：各开关、语言切换（中/英）、重置面板尺寸、自动检测 Zed、手动选择、预设导入导出、应用注册（仅 zedg 通道）、手动添加扩展名；
   - 浅色主题、最小窗口 780×560（单列布局、隐藏标题栏副标题与拖拽条）、日志折叠、滚动条显示与拖动内容。
3. **文档一致性**：`PROJECT_MAP.md` 的符号索引能对上代码；DESIGN 的新决策要有编号（从 D45 起）。
4. 若动了写入逻辑，用 `reg query` 读回（`<ProgID>\DefaultIcon`、扩展名键、`UserChoice` 的 `ProgId`）确认值与预期格式一致；**执行撤销后同样读回**，验证恢复正确。
5. 真机写操作会改本机注册表：仅在你自己的测试扩展名或用户明确同意时执行；不要触碰真实用户关联。

---

## 7. 已知不一致 / 限制 —— 先问，别自作主张

| 现象 | 说明 |
|---|---|
| 安装包 | 交付每用户 NSIS 安装包（`%LOCALAPPDATA%\Programs\Zwico`，无管理员、无代码签名）+ 单文件便携版；卸载保留 `%APPDATA%\dev.qoder.rsicon` 用户数据；`release.yml` 上传安装包、便携版与 `SHA256SUMS.txt` |
| 版本号唯一来源 | 根 `Cargo.toml` 的 `[workspace.package].version`（UI 读 `paths::version()`，即 `CARGO_PKG_VERSION`）；升级只需改这一处并同步 `Cargo.lock` |
| exe 图标 | `src/assets/windows/zwico.ico`（由 `app-icon.png` 生成）；换图后需重新导出 ico |
| 托盘菜单文案 | 硬编码中文（系统级 UI，不随界面语言切换），沿用旧决定（DESIGN D39） |
| 共享 ProgID | 列表里带「共享」提示，但仍无法逐项隔离（D3 / D41） |
| 工具提示位置 | 自绘 tooltip 贴着指针显示（旧版 CSS 是相对元素居中在上方）；内容与样式一致 |
| 滚动条 | 自绘显示（9px 轨道 / 5px 圆角滑块），只随滚动重绘，不支持鼠标拖拽滑块（滚轮可用） |
| 旧 egui / Tauri 仓库关联 | 本仓库为独立 GPUI 实现；`logic` 五个模块源自 Tauri 版并已进一步优化（D18 已失效，不再有双仓同步） |

---

## 8. 不要做的事

- 不引入 UI 组件库 / CSS 框架；保持 `ui` 的自绘控件与 `Theme` 变量驱动。
- 不把注册表逻辑搬进 `views` / `state` 之外的 UI 代码；保持 `logic` 的边界与不依赖 GPUI。
- 不在视图组件里直接读文件系统 / 注册表 / 弹原生对话框（一切经 `AppState` 动作）。
- 不手写 `busy = true/false` 代替 `BusyGuard`（写操作）；只读命令不置 busy。
- 不新增 npm / cargo 依赖不问。
- 不提交 `target/`、截图与日志产物（`.gitignore` 已覆盖）。
- 不顺手改动 `icon/` 样例目录（本机演示数据，已 gitignore）。
