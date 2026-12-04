# Space Sweeper

[![CI](https://github.com/SiriLee/space-sweeper/actions/workflows/ci.yml/badge.svg)](https://github.com/SiriLee/space-sweeper/actions/workflows/ci.yml)
[![Release](https://github.com/SiriLee/space-sweeper/actions/workflows/release.yml/badge.svg)](https://github.com/SiriLee/space-sweeper/actions/workflows/release.yml)

轻量、原理驱动的 Windows 磁盘清理器。目标不是"一键清 80G"，而是**让磁盘占用长期保持稳定水位**：先扫描、看清范围，再由用户决定清理什么。

**只做 T1 基础档，74 条规则，仅手动触发。** 不常驻、不开机自启、不定时清理，也不做"顺手多扫一个目录"。

![Space Sweeper 扫描结果](docs/assets/screenshot-results.png)

## 它解决什么问题

Windows 上的"垃圾"不是某个目录，而是**被违反的生命周期契约**：生产者在创建产物时承诺了删除条件，条件已成立，产物却还在。

- **过期未删**：`%TEMP%`、更新下载、崩溃转储、安装日志
- **无主残留**：卸载后的数据目录、断链快捷方式（只报告，不自动删）
- **策略过期**：`Windows.old`、还原点（D 类，只报告）
- **可再生存活**：浏览器/IDE/应用缓存（T2 类，不在本产品自动清理范围）

T1 的边界严格等于"重建是否需要成本"：只收 R0/R1、误删后果 C0/C1、无活引用的项。产品的诚实边界是**保证地板干净，不保证天花板受控**；深度清理留给用户手动或 AI 辅助。

## 功能

- **扫描 74 条规则**：Windows 系统、浏览器、开发者工具、应用、云同步、虚拟化 6 个一级分类，14 个生产者域二级分组。
- **范围可审计**：每条规则显示可回收体积、文件数、解析路径、年龄阈值、受保护/不可读项；`unscanned` 绝不渲染成 0 字节。
- **按需清理**：默认全选（交互式确认本身构成意图），可逐类/逐条取消；执行前二次确认，执行后给出实际释放量与跳过原因分布。
- **活引用保护**：浏览器、编辑器、同步客户端运行时整条规则跳过；重解析点、云占位、`keep` 模式永远不删。
- **权限透明**：标准权限下系统项显示为不可访问；显式点击"以管理员身份重启"补全，不自动提权。
- **统一青绿色主题 + 中英双语**：品牌色取自应用图标，深浅色共用一套设计令牌；所有 UI 文案与 74 条规则名称都有 zh-CN / en-US 两套，规则名与规则文件由脚本校验。
- **应用内更新**：安装版启动时静默检查一次 GitHub Releases 清单，用户确认后才下载安装；更新包签名由 Tauri updater 强制校验，无需额外服务端。
- **可预览**：不启动 Tauri 也能用 Mock 后端在浏览器里完整体验扫描/清理/设置流程。

## 安全设计

清理路径永远由 Rust core 从 `rules.t1.yaml` 解析，**前端只能传 `rule_id`，不能传路径**。删除前逐项复核：

1. 路径在规则 root 内，且不是 root 本身；
2. 不是 reparse point / junction / 云占位文件；
3. 文件 mtime 仍早于规则阈值；
4. 未命中规则 `keep` 模式；
5. 规则声明的所有者进程未在运行（浏览器、VS Code、OneDrive 等）。

失败不中断，逐项记录 `locked / denied / needs_admin / owner_running / reparse_point / cloud_placeholder / path_too_long / io_error / not_found / protected / cancelled / root_missing`，最终报告选中量、实际释放量、失败与跳过明细。

> **T1 直接删除，不建隔离区。** 缓存类内容可重建；把数 GB 文件搬进隔离区既不能立刻释放空间，又引入跨卷、权限与隔离区清理的新故障面。执行前会明确提示"删除不可撤销"。可撤销性属于 T2。

## 架构

```
React 19 + Tailwind 4 + Radix/shadcn      Web UI（展示、选择、i18n）
        │  invoke / events（只传 rule_id）
Tauri 2 shell（Rust）                     生命周期、提权、设置、日志、历史
        │  Engine::scan / Engine::clean
space-sweeper-core（Rust）                规则、路径解析、扫描、清理、计量
```

- `crates/core` 不知道 Tauri / WebView / 语言，可单测、可被 CLI 复用。
- 规则唯一权威是 [`rules.t1.yaml`](rules.t1.yaml)；校验器在启动时拒绝任何越界路径、通配 ID、未知字段。
- 扫描按规则并行、可取消；回收站是唯一特殊执行器（按 `$I` 中的删除时间，只清 30 天前项目）。
- 详见 [docs/architecture.md](docs/architecture.md)。

## 目录

```
.
├── rules.t1.yaml              权威规则（schema v2，74 条）
├── crates/
│   ├── core/                  space-sweeper-core（规则/扫描/清理）
│   └── cli/                   sweeper-cli（validate / scan / 受控 clean）
├── src-tauri/                 Tauri 2 外壳
├── src/                       React 前端（组件/store/i18n/mock）
├── scripts/                   Windows 构建、i18n/版本校验、截图
├── .github/workflows/         CI 与 Windows 发版（NSIS）
├── docs/
│   ├── design.md              产品原理与判断
│   ├── ui.md                  界面设计说明（令牌/组件/文案）
│   ├── architecture.md        实现架构与契约
│   ├── release.md             CI/CD 与内测发版
│   ├── verification.md        验证记录
│   └── rule-reference.md      191 条规则参考（含 T2/D/X）
└── tools/windows-audit.ps1    只读审计脚本（真实机校准用）
```

## 构建与运行

### 前置

- Windows 10/11 + WebView2 Runtime
- Rust stable（MSVC toolchain）+ Visual Studio Build Tools（C++ 桌面开发）
- Node.js 20+ 与 npm

### 一次性安装

```powershell
npm install
```

### 开发预览（浏览器，无需 Tauri）

```bash
npm run dev
```

浏览器会自动使用 Mock 后端（点击"开始扫描"即可看到完整结果页），方便调样式与截图。

### 构建 Windows 应用

原生 Windows 检出：

```powershell
npm install
powershell -ExecutionPolicy Bypass -File scripts\windows\build.ps1 -Release
```

产物：`%CARGO_TARGET_DIR%\release\space-sweeper.exe`（默认 `%TEMP%\space-sweeper-target`，可用 `SWEEPER_TARGET_DIR` 覆盖）。

WSL 检出（前端在 WSL 构建，Rust 在 Windows 构建）：

```bash
npm run build
powershell.exe -NoProfile -ExecutionPolicy Bypass \
  -File "$(wslpath -w scripts/windows/cargo.ps1)" build -p space-sweeper --release
```

`scripts/windows/env.ps1` 会自动发现 Visual Studio/MSVC，并把 `CARGO_TARGET_DIR` 放到 Windows 原生盘（UNC 路径不支持 Cargo 增量锁）。便携工具链或自定义 target 目录写在 `scripts/windows/env.local.ps1`（已 gitignore），或用 `SWEEPER_MSVC_ROOT` / `SWEEPER_TARGET_DIR` 环境变量。

### 安装与更新（GitHub Releases）

发版由 GitHub Actions 完成：推送 `v*` tag（或手动触发 **Release** workflow）会在 Windows runner 上构建 NSIS 安装包、签名更新包并发布正式 release。

- 下载：<https://github.com/SiriLee/space-sweeper/releases/latest>
- 安装包为 **current-user**（安装不需要管理员权限）；系统项清理仍由应用内按钮显式提权。
- 安装包**未签名**，SmartScreen 可能提示“未知发布者”；请核对 `checksums.txt` 的 SHA256。
- **安装版会自行更新**：启动时静默检查一次清单，用户确认后下载安装；应用自动退出并在安装完成后重新打开。便携 exe 不再发布（没有安装器就无法自更新）。
- **T1 清理是永久删除**，请使用可还原的测试机或合成目录。

更新链路（清单、签名、失败模式）见 [应用内更新](docs/update.md)；发版流程、密钥管理与验收清单见 [CI/CD 与发版](docs/release.md)。

### 开发 CLI

```powershell
cargo run -p space-sweeper-cli -- validate
cargo run -p space-sweeper-cli -- scan --json D:\tmp\sweep-report.json
cargo run -p space-sweeper-cli -- clean --rules WIN-LOG-CBS,WIN-LOG-DISM --yes
```

CLI 的 `clean` 必须显式 `--yes`；扫描是只读的，可随时运行。

## 维护规则

1. 改 [`rules.t1.yaml`](rules.t1.yaml)：遵守 schema v2（见文件头或 `docs/architecture.md` §3）。
2. `npm run check:i18n`：确认 74 条规则在两种语言里都有名称，且 `src/generated/rules.json` 未过期。
3. `cargo test -p space-sweeper-core`：规则校验 + 路径/清理安全单测。
4. 新增规则必须回答：对应哪类契约违反、R/C/L 是什么、为什么不需要用户意图。回答不了就不进清单。

## 已知限制

- 硬链接不做逐文件去重（T1 路径基本不涉及 WinSxS 硬链接海）；报告为估算值。
- 只处理当前可读用户的回收站项；其他用户/损坏的 `$I` 项跳过。
- 直接删除不可撤销；不覆盖 T2 的浏览器无界缓存、包管理器版本堆积、`Windows.old` 等策略项。
- 仅支持 Windows 10/11；不支持 Win7/8。
- 多用户、规则远程热更新、趋势归因报告尚未实现（架构已留位）。

## 文档

- [设计说明：原理、判定模型、范围决策](docs/design.md)
- [界面设计说明：品牌、设计令牌、布局与组件约定](docs/ui.md)
- [实现架构与契约：数据模型、扫描/清理流水线、IPC、UI、i18n](docs/architecture.md)
- [规则参考：191 条规则的完整说明](docs/rule-reference.md)
- [验证记录：单测、真实机扫描、Tauri 联调、构建结果](docs/verification.md)
- [应用内更新：清单、签名、安装时序、失败模式](docs/update.md)
- [CI/CD 与发版：工作流、tag、安装包、密钥管理](docs/release.md)

## 状态

v1 已实现并完成第一轮验证：74 条规则、只读扫描、按类选择、直接清理、跳过原因报告、中英双语与深浅色、Tauri Windows 构建，并通过 GitHub Actions 发布 NSIS 安装包与应用内更新。诊断类转储（内核/实时/应用崩溃）与 IIS 日志默认不勾选。真实机只读扫描 2.2 GiB / 6,389 文件 / 1.22 秒；清理安全性由合成目录集成测试覆盖（本轮未在真机执行删除）。详见 [验证记录](docs/verification.md)。

下一步：T2/D 只读归因报告、空目录年龄策略、Authenticode 签名、硬链接去重。
