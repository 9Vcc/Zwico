# Zwico

Zed 文件关联图标管理工具（Windows，GPUI 原生版）。

Windows 上安装 Zed 后，由 Zed 打开的各类型文件在资源管理器里往往只显示同一种图标，难以分辨。本工具按扩展名管理 Zed 关联的 DefaultIcon：

- **只改当前用户配置**（`HKCU\Software\Classes`），普通权限双击即用，无需管理员；
- **不改变"默认打开程序"**：只读 `UserChoice`，绝不改写；
- 原生 Rust + [GPUI](https://gpui.rs) 界面（同一个作者维护的 `sonorahq/gpui` fork），无 WebView 依赖。

## 功能

- 按通道（稳定版 / 预览版 / 每夜版 / 汉化版 ZedG）枚举关联到 Zed 的扩展名，识别共享 ProgID（`Applications\ZedG.exe`）
- 三种图标来源：**系统内置图标**（imageres.dll 映射）/ **Zed 应用图标** / **自定义图标目录**（`<扩展名>.ico` 或 `<扩展名>.png`，缺失回退目录内 `default.ico` / `default.png`，仍缺失才回退系统图标并提示）；支持为单个扩展名指定**专属图标**
- 应用图标 / 恢复默认（均先记录快照，可**撤销一次**）/ 一键修复失效图标
- 刷新资源管理器：广播通知 →（可选）清图标缓存 →（可选，二次确认）重启 Explorer
- **SVG 转 ICO** 工具：resvg 光栅化为多尺寸 PNG，打包为 PNG 内嵌 ICO（16/24/32/48/64/128/256）
- **关注列表**、搜索、逐项筛选；列表行显示真实图标预览（GDI 提取，悬停放大）
- **应用注册**（仅 ZedG）：让 ZedG 出现在系统「默认应用」与右键「打开方式」（候选注册，不改默认打开方式）
- 中 / English 双语界面、深 / 浅主题
- **托盘常驻**（关闭窗口 = 隐藏到托盘）、开机自启动、单实例保护、启动时自动应用图标 / 刷新系统图标缓存
- 预设导入导出（只含图标来源与逐项图标，不写注册表，导入后需手动「应用」）

## 构建与运行

环境：Windows 10/11 x64 · Rust `1.100.0`（`rust-toolchain.toml` 固定）· 无需 Node。

```bash
cargo run                              # 开发运行
cargo build --release                  # 产出 target/release/Zwico.exe（静态 CRT，单文件）
cargo build-installer                  # release 构建 + NSIS 安装包（target/installer/Zwico_<版本>_x64-setup.exe）
cargo test --workspace                 # 单元测试（logic / state / i18n）
cargo clippy --workspace --all-targets # 静态检查
```

发布：更新 `.github/workflows/CHANGELOG.md` 并改根 `Cargo.toml` 的版本号，提交后推送同名 tag（`vX.Y.Z`），CI 会自动校验、测试、构建 NSIS 安装包并发布 Release（`Zwico_X.Y.Z_x64-setup.exe`、便携版 `Zwico-vX.Y.Z.exe` 与 `SHA256SUMS.txt`）。本地可用 `cargo build-installer` 产出安装包（需要 `makensis`，`scoop install nsis` / `choco install nsis`）。

## 项目结构

Cargo workspace，结构与 WispMusic 一致：

```text
Cargo.toml                     workspace（members = src/crates/* + xtask）
rust-toolchain.toml            固定 Rust 1.100.0
.cargo/config.toml             MSVC 静态 CRT；别名 build-installer
installer/zwico.nsi            每用户 NSIS 安装包脚本（语言自动、覆盖安装清理、卸载保留配置）
xtask/                         打包工具：release 构建 → 暂存 → makensis（cargo build-installer）
src/assets/
  windows/zwico.ico            exe 图标 / 版本资源（build.rs 嵌入）
  tray.png                     托盘图标
  icons/*.svg                  内嵌 SVG 图标
  i18n/{zh,en}.json            中英字典（键集一致，有单测）
  logo.svg / logo-mono.svg     品牌图形
src/crates/
  zwico   二进制：入口、快捷键绑定、托盘、单实例、资源源
  views   GPUI 视图：标题栏、侧栏列表、卡片、设置页、日志、对话框、浮层、根视图
  state   AppState 实体（配置、异步编排、动作、窗口控制）
  ui      设计系统与通用控件（主题、按钮、开关、徽标、输入框、提示、滚动条…）
  logic   纯逻辑核心（注册表、通道检测、关联枚举、图标写入、渲染、刷新、应用注册、撤销、预设、SVG→ICO、自启动）
  i18n    字典、语言探测与 t()/tf()/t_encoded()
  paths   应用数据目录、配置/撤销/缓存路径、默认图标目录、版本号
```

依赖方向：`zwico → views → state → logic / paths`，`views → ui → gpui`；`logic` 不依赖 GPUI，`ui` 不持有业务状态。

## 数据位置

| 内容 | 位置 |
|---|---|
| 界面配置（主题 / 语言 / 模式 / 目录 / 逐项图标 / 面板尺寸 / 关注列表…） | `%APPDATA%\dev.qoder.rsicon\config.json` |
| 撤销快照（一次性） | `%APPDATA%\dev.qoder.rsicon\undo.json` |
| PNG 包装为 ICO 的缓存 | `%APPDATA%\dev.qoder.rsicon\generated-icons\` |
| 默认自定义图标目录 | 可执行文件同级 `icon\`（开发时回退当前目录 `icon\`） |

## 安全边界

- 文件关联只写 `HKCU\Software\Classes`；绝不触碰 `FileExts\<ext>\UserChoice`（系统完整性保护，只读）。
- 应用注册只写 `Software\RegisteredApplications` 与 `Software\ZedG\Capabilities`（仅 ZedG 通道，用户显式触发）。
- 开机自启动写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `Zwico` 项。
- 「重启 Explorer」「删除 DefaultIcon」等破坏性操作只能由用户显式触发并经过确认对话框。

## 文档

- [AGENTS.md](AGENTS.md) — 协作与操作规范（约束、命令、改动落点、验证清单）
- [DESIGN.md](DESIGN.md) — 设计决策记录（D1–D45+）
- [PROJECT_MAP.md](PROJECT_MAP.md) — 结构与符号地图
- [README.en.md](README.en.md) — English README
