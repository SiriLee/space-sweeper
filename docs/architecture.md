# Space Sweeper · 实现架构与契约

> 状态：**冻结（v1.0 实现基线）**。本文是实现与评审的共同依据；规则行为以 [`rules.t1.yaml`](../rules.t1.yaml) 为准，产品判断以 [`design.md`](design.md) 为准。三者冲突时：规则文件 > 本文 > 设计说明。
>
> 本文记录从"设计冻结"到"可运行产品"之间必须做出的决策，包括对原设计的三处修订（见 §1.3）。

---

## 1. 产品边界与关键决策

### 1.1 一句话

扫描 74 条 T1 规则 → 按类别展示可回收范围 → 用户勾选 → 手动清理；只做"不用问用户的事"，不常驻、不定时、不自动提权。

### 1.2 非目标

- 不做开机自启、定时清理、后台守护（用户明确要求）。
- 不做 T2/D/X 规则的自动执行；不做注册表清理、驱动管理、杀毒/恶意软件扫描。
- 不做全盘遍历式"大文件查找"；所有扫描必须能追溯到规则文件中的具体路径。
- 不做"一键清 80G"的营销式承诺；只报测得到的字节，并明确跳过项。

### 1.3 对原设计的三处修订

| 原设计 | 修订 | 理由 |
|---|---|---|
| §4.7 执行默认进入隔离区，保留 7 天可撤销 | **T1 直接删除，不建隔离区**；执行前提供预演与二次确认，逐项报告失败原因 | T1 的定义是 R0/R1、C0/C1，产物可重建；把数 GB 缓存复制/移动到隔离区既不能立刻释放空间，又引入权限、跨卷、容量与清理隔离区的新故障面。可撤销性留给 T2 与回收站规则（回收站仍走系统语义） |
| §4.2 父目录 mtime 早于阈值即可跳过整棵子树 | **不做该剪枝** | NTFS 只在子项创建/删除时更新父目录 mtime，文件内容修改不会更新；用它剪枝会漏掉"老目录里的新文件"，是静默少报 |
| §5.1 每条规则可执行 `command`（DISM/pnputil 等） | **v1 只实现 `file` 与 `api_recycle` 两种执行器** | 命令执行器属于 D 类决策项，不在 T1 内；保留枚举扩展位，不实现 |

另外补充两条实现层的产品规则：

- **不自动扫描、不自动提权。** 启动显示上次结果与扫描入口；是否以管理员身份读取系统项由用户显式选择。
- **浏览器/编辑器/同步客户端运行时整条规则跳过**（规则文件 `owner_process`），而不是强杀进程或逐文件硬试。UI 显示"应用运行中"并禁用选择。

### 1.4 分层

```
┌──────────────────────────────────────────────┐
│ Web UI (React)  —— 只做展示、选择、i18n        │
│   invoke(command)  /  listen(event)           │
├──────────────────────────────────────────────┤
│ Tauri shell (Rust) —— 生命周期、提权、持久化    │
│   命令只接收 rule_id；路径永远由 core 解析      │
├──────────────────────────────────────────────┤
│ core (Rust) —— 规则、解析、扫描、清理、计量     │
│   不知道 Tauri / WebView / 语言                 │
└──────────────────────────────────────────────┘
```

三条铁律：

1. **前端不能传路径。** `clean_start` 只接收 `Vec<rule_id>`；core 用规则文件重新解析，前端即使被 XSS 也无法让程序删除任意文件。
2. **权限三态不可合并。** `hit` / `empty` / `unscanned` 必须分开；`unscanned` 绝不渲染成 0 字节。
3. **规则文件是唯一扫描范围。** 代码中不得出现"顺手多扫一个目录"；新增范围必须改 YAML 并通过校验。

---

## 2. 仓库与模块

```
.
├── rules.t1.yaml                 权威规则（schema v2）
├── Cargo.toml                    Rust workspace
├── crates/
│   ├── core/                     space-sweeper-core
│   │   └── src/
│   │       ├── model.rs          跨边界数据模型（已冻结）
│   │       ├── error.rs          AppError { code, message, detail }
│   │       ├── rules.rs          YAML 加载 + 不变式校验（已实现）
│   │       ├── engine.rs         对外门面（scan / clean / volumes / elevated）
│   │       ├── platform/         Windows 原语 + Unix 测试实现
│   │       ├── resolve.rs        环境变量/卷/已知文件夹/Steam 解析
│   │       ├── glob.rs           scan 与 keep 的通配匹配
│   │       ├── scan.rs           并发扫描、三态、计量
│   │       ├── clean.rs          安全删除、跳过分类、空目录回收
│   │       └── recycle.rs        回收站特殊执行器
│   └── cli/                      sweeper-cli（Windows 真实机验证用）
├── src-tauri/
│   ├── src/                      命令、事件、状态、提权、设置、日志
│   ├── tauri.conf.json           identifier / 窗口 / CSP / 打包
│   └── icons/
├── src/                          React 前端
│   ├── components/               UI 组件（shadcn 风格手写，Radix 原语）
│   ├── store/                    zustand
│   ├── lib/                      backend 适配、格式化、选择算法、catalog
│   ├── locales/                  zh-CN / en-US（含 74 条规则文案）
│   └── generated/                规则 id 清单（由脚本生成）
├── scripts/                      Windows 构建、i18n 校验、截图
└── docs/                         设计、架构、规则参考、截图
```

命名：Rust crate 用 `space-sweeper-*`，二进制 `space-sweeper`，开发 CLI `sweeper-cli`；npm 包名 `space-sweeper`。

---

## 3. 规则模型（schema v2）

### 3.1 字段

```yaml
version: 2
rules:
  - id: SYS-TEMP-USER          # 唯一，DOMAIN-NAME，禁止通配符
    domain: A                  # 生产者域 A-R，用于二级分组
    pack: core                 # UI 一级分组 core|browser|dev|app|cloud|virt
    scope: user                # user|machine；machine 意味着清理需要管理员
    resolver: null             # fixed_volumes|steam_libraries|known_folders
    executor: file             # file|api_recycle
    age_days: 7                # >=1；文件 mtime 早于 now-age_days 才可清理
    paths: ['%LOCALAPPDATA%\Temp\**']
    keep: ['**/*.lock']        # 相对根路径的 glob；命中则保护
    owner_process: []          # 任一进程在运行则整条跳过
    opt_in: false              # true = 扫描展示但默认不勾选（诊断/敏感）
```

### 3.2 不变式（`crates/core/src/rules.rs` 强制）

1. `id` 唯一，形如 `DOMAIN-NAME`；只允许大写字母、数字、连字符，禁止 `*`。
2. `domain` 为单字母 `A`–`R`；`pack`/`scope`/`executor`/`resolver` 必须是枚举值。
3. `age_days ∈ [1, 3650]`。
4. 无 resolver 时，路径必须是 `X:\` 绝对路径或以 `%VAR%` 开头；有 resolver 时必须是相对路径。
5. 通配只允许 `*`（单段）与 `**`（完整段）；`**` 不能是首段；禁止 `? [] {} <> ...`。
6. `keep` 必须是相对路径，禁止盘符、`%VAR%`、`..`。
7. `executor: api_recycle` 必须搭配 `resolver: fixed_volumes`，且路径位于 `$Recycle.Bin\` 下。
8. `owner_process` 只能是进程名，不能含路径分隔符。
9. 未知字段直接报错（`deny_unknown_fields`），防止拼写错误静默失效。
10. `opt_in` 可选，默认 `false`；为 `true` 时仍可清理，但 UI 默认不勾选，必须由用户显式选择。

### 3.3 本次对 YAML 的修订

| 变更 | 说明 |
|---|---|
| `BR-EDGE-*` 等 5 个通配 ID | 改为 `BR-EDGE-CACHE`、`BR-BRAVE-CACHE`、`BR-VIVALDI-CACHE`、`BR-360-CACHE`、`BR-QQ-CACHE`，满足唯一 ID 不变式 |
| `keep` | 临时文件规则增加 `**/*.lock`、`clr-debug-pipe*`、`dotnet-diagnostic-*`；这些是活引用，不能按龄删 |
| `owner_process` | 36 条规则补充生产者进程；运行时整条跳过，避免与浏览器/编辑器抢文件 |
| `opt_in` | 5 条诊断/敏感规则改为默认不勾选：`WIN-CRASH-MEMORY`、`WIN-CRASH-MINIDUMP`、`WIN-CRASH-LIVE`、`WIN-CRASH-USERDUMPS`、`WIN-LOG-IIS` |
| `age_days` | 诊断类：内核/实时/应用转储 30 天；WER 14 天；IIS 30 天；CBS/DISM/WU 日志 7 天；Panther 14 天 |
| `executor` | 回收站改为 `api_recycle`；`APP-OFFICE-LOCK`、`APP-STEAM-DL` 原本误写 `api`，改为 `file` |
| 版本 | `version: 2`；`rules.rs` 拒绝旧版本，防止新旧语义混用 |

规则条数保持 **74**；`pack` 分布：core 31、browser 17、dev 9、app 12、cloud 4、virt 1。

---

## 4. 扫描流水线

```
解析规则 → 展开根 → 去重/遮蔽 → 并发遍历 → 过滤（龄/keep/重解析点）
        → 计量（分配大小/条目/权限三态）→ 汇总 → 报告
```

### 4.1 根解析（resolve）

只有三种 resolver，必须单测：

| resolver | 行为 |
|---|---|
| `fixed_volumes` | `GetLogicalDriveStringsW` + `GetDriveTypeW` 过滤固定卷，返回卷根 |
| `known_folders` | `SHGetKnownFolderPath` 取 Documents/Desktop；不得拼字符串 |
| `steam_libraries` | 从 `HKCU\Software\Valve\Steam\SteamPath` + `libraryfolders.vdf` 解析库根；失败则规则 `absent` |

环境变量展开：手动解析 `%VAR%`，未知变量 → 该规则 `error`，不静默替换为空。路径统一 `\`，去尾分隔符，`..` 规范化；文件操作加 `\\?\` 长路径前缀。

通配展开：按段遍历目录。`*` 只匹配一段；`**` 只在段尾或中段，表示任意深度。`**` 结尾 → 递归目录；否则继续匹配剩余段。解析结果称为 **root**（目录或文件）。

**去重与遮蔽**（防止同一文件被两条规则重复计量）：

- 相同规范路径的 root 只保留优先级最高的一条（规则文件顺序 + 更具体路径优先）。
- 若 root B 是 root A 的真子目录，则扫描 A 时跳过 B 子树，由 B 的规则计数。典型例子：`SYS-TEMP-USER` 与 `APP-ADOBE-SCRATCH`。
- **同 base 不同 tail**：`%TEMP%\**` 与 `%TEMP%\VSGit*\**` 共享 base，不能互相去重；宽 root 在遍历时跳过窄 tail 的非 `**` 前缀，由窄规则计数（防止重复）。
- 遮蔽只做 root 级，不做逐文件去重；跨规则的文件级硬链接去重列为已知限制（见 §9）。

### 4.2 遍历与过滤

- 扫到文件后依次判断：重解析点/云占位 → 跳过并计入 `reparse_skipped`；`keep` 命中 → `protected_skipped`；mtime 不早于阈值 → 不计入；其余计入 `bytes/files`。
- 目录本身永远不计入可回收字节；记录 `dirs` 与 `empty_dirs`（无任何子项的空目录，供清理阶段回收）。
- 权限失败：计入 `denied`，不中断整条规则。若规则所有 root 都不可读 → `unscanned`；部分可读 → `hit` + `denied`。
- 不跟随 reparse point；不进入 `System Volume Information` 等未在规则中的目录。
- 取消：每个目录项检查一次 `AtomicBool`；取消后返回已完成部分，`cancelled=true`。
- 并发：`rayon` 按规则并行；每条规则的进度在完成时回传。最多 74 条规则，事件量可控。
- 计量：默认 `measure: allocation`，Windows 用 `GetCompressedFileSizeW`；失败回退逻辑大小。`Measure::Logical` 供测试/排查。

### 4.3 规则状态

| 状态 | 判定 |
|---|---|
| `absent` | 所有 root 都不存在 |
| `empty` | 至少一个 root 可读，且没有命中文件/字节（可能有被 keep 保护或未到期文件） |
| `hit` | 命中可回收字节或文件 |
| `unscanned` | root 存在但完全不可读（权限不足） |
| `error` | 解析失败（未知环境变量、VDF 损坏等） |

`owner_running` 与 `state` 正交：规则可能 `hit` 但当前应用在运行；UI 将这类规则默认不选。

### 4.4 性能约束

- 不打开文件读内容；只取元数据。
- `GetCompressedFileSizeW` 是每文件一次 syscall；实测若超过 3 秒/10 万文件，允许退回 `metadata.file_size()` 并在报告中标注 `measure: logical`（实现时实测再定）。
- 全量扫描目标：普通机器 < 10 秒；CPU 不高于 10%；可取消。
- 不做全盘遍历、不建索引、不常驻。

---

## 5. 清理流水线

```
校验选择 → 重新解析根 → 管理员/进程检查 → 遍历 → 双重过滤（龄/keep/重解析点）
        → DeleteFileW（退避重试）→ 空目录回收 → 汇总跳过原因
```

### 5.1 安全不变式（评审必查）

1. 只接受 `rule_id`；`rule_id` 必须存在于规则文件；前端传来的路径字段一律忽略。
2. 每次删除前重新判断：路径在 root 内、非 root 本身（**文件 root 例外**：`CBS.log` 这类规则的目标就是该文件本身）、非重解析点、非云占位、mtime 仍早于阈值、keep 不命中。
3. 只删文件；目录只做"空目录回收"，且从叶子向上，永不删 root。
4. 失败不中断：记录 `SkipCode`，继续下一项。
5. 共享冲突（`ERROR_SHARING_VIOLATION`）最多重试 3 次（200/800/2000 ms），仍失败记 `locked`。
6. `scope: machine` 且非管理员 → 整条 `needs_admin`；`owner_process` 命中 → 整条 `owner_running`。
7. 取消后立即停止新删除，保留已删除部分的真实计数。
8. 幂等：连续清理两次，第二次命中应接近 0。

### 5.2 回收站

- 只处理 `$Recycle.Bin\<SID>\` 下 `$I*` + `$R*` 成对项。
- 从 `$I` 头部解析删除时间 FILETIME（偏移 16），**不用文件 mtime**；只清超过 `age_days` 的项。
- 删除前确认 `$R` 对存在；按项汇总字节/条目；失败分类同上。
- 私有 API 不通过 shell 回收站清空接口，避免"无阈值全清"。

### 5.3 报告

`CleanReport` 必须回答：选中多少、删了多少、释放多少、失败多少、跳过多少、按原因分布、最多 20 条样本路径。UI 不允许只显示"已清理 X GB"。

---

## 6. Tauri 边界

### 6.1 命令

| 命令 | 入参 | 返回 | 说明 |
|---|---|---|---|
| `scan_start` | — | `ScanStarted { runId }` | 异步启动；事件推送进度/结果 |
| `scan_cancel` | `runId` | `()` | 仅取消匹配的 run |
| `clean_start` | `ruleIds: string[]` | `CleanStarted` | 使用最近一次扫描；不接受路径 |
| `clean_cancel` | `runId` | `()` | |
| `get_app_context` | — | `AppContext` | 版本、规则版本、提权状态、卷、目录、设置 |
| `get_settings` / `set_settings` | `Settings` | `Settings` | 持久化到 `%APPDATA%\SpaceSweeper\settings.json` |
| `open_logs_dir` | — | `()` | 仅打开自己的日志目录 |
| `relaunch_elevated` | — | `()` | `ShellExecuteW` + `runas`，用户显式触发 |

### 6.2 事件

`scan-progress`、`scan-done`、`scan-error`、`clean-progress`、`clean-done`、`clean-error`。payload 分别是 `ScanProgress`、`ScanReport`、`AppError`、`CleanProgress`、`CleanReport`、`AppError`。

- 同一时间只允许一个扫描或清理任务；再次调用返回 `busy`。
- 扫描完成后把报告保存在内存中，供 `clean_start` 校验选择。
- 事件名与 payload 字段是前端契约；Rust 侧用 `#[serde(rename_all = "camelCase")]`。

### 6.3 提权

- 启动不自动提权。`AppContext.elevated` 驱动 UI 的"管理员/标准权限"徽标。
- 未提权时扫描仍执行，系统项显示 `unscanned` 或 0 命中；顶部提示"系统项目前不可见"，提供显式重启按钮。
- 提权重启只执行 `current_exe`，不传任意参数；退出当前实例。

### 6.4 配置、日志、历史

- `%APPDATA%\SpaceSweeper\settings.json`：语言、主题、是否保留历史、是否显示跳过项。
- `%LOCALAPPDATA%\SpaceSweeper\logs\`：`tracing` 文件日志，按天滚动，保留 14 天。
- `%LOCALAPPDATA%\SpaceSweeper\history\scan-<timestamp>.json`：最近 30 次扫描摘要（为 M3 归因留数据，不在 v1 UI 展示）。
- 路径通过 `AppContext` 返回给 UI，不写死。

### 6.5 Tauri 配置

- `identifier: io.github.sirilee.space-sweeper`；窗口 1040×720，最小 900×640，原生标题栏（720 逻辑高度在 1080p / 125% 缩放下仍能完整显示；内容超出时主区滚动）。
- `frontendDist: ../dist`；`beforeBuildCommand` 由 npm 脚本负责，cargo 构建不依赖 Node。
- CSP 采用最小集合；`devUrl` 不写死在默认配置中，避免 `cargo run` 在无 Vite 时白屏。
- 权限只申请 `core:default` 与 updater 的 `check` / `download-and-install`；不引入 shell/fs/opener 插件；打开日志目录与提权由自有命令完成。

### 6.6 更新

- 使用官方 `tauri-plugin-updater`；清单是 GitHub Release 资产 `latest.json`（`releases/latest/download/`），不经过 `api.github.com`，因此无 token、无限速。
- 公钥编译进 `tauri.conf.json`；签名验证由插件在安装前强制完成，前端无法跳过，也无法绕开清单降级。
- 前端只调度 `check` 与 `downloadAndInstall`：启动时静默一次、设置页手动检查、确认后才安装；下载进度由插件 channel 回报。
- 启动时把 `current_exe` 目录与注册表 `InstallLocation` 比对，结果写入 `AppContext.installed`；不一致的副本不提供更新入口，避免安装器回退到默认目录造成双副本。
- Windows 上安装器以 `/P /UPDATE` 启动后进程立即退出，由 NSIS 重新拉起应用。前端因此没有"安装完成"回调，`installing` 就是终态。
- 详见 [update.md](update.md)；发版与密钥操作见 [release.md](release.md)。

---

## 7. 前端架构

### 7.1 技术选型

| 领域 | 选择 | 理由 |
|---|---|---|
| 框架 | React 19 + TypeScript | 生态与可维护性；Tauri 官方模板一等支持 |
| 构建 | Vite 7 | 轻、快；产物为纯静态资源 |
| 样式 | Tailwind CSS 4 + CSS 变量 | 不引 UI 框架的运行时；设计 token 可控、可换肤 |
| 原语 | Radix UI（Accordion / Checkbox / Dialog / Tooltip / Progress） | 无样式、可访问性成熟；按 shadcn/ui 模式接 Tailwind |
| 图标 | lucide-react | 开源、线性图标与截图风格一致 |
| 状态 | zustand | 单窗口、单任务，无需查询缓存层 |
| i18n | i18next + react-i18next | 成熟；支持插值、复数、语言切换 |
| 通知 | sonner | 轻量 toast，用于错误与"已复制"等 |
| 测试 | Vitest + Playwright（截图） | 纯函数单测 + 浏览器预览截图 |

不引入 Ant Design / MUI：截图风格需要高定制度，重型组件库会带来不必要的包体与主题对抗。复用方式为**Radix 原语 + shadcn 结构 + 自有 token**。

### 7.2 信息架构

- **一级 = pack**：Windows 系统、浏览器、开发者工具、应用、云同步、虚拟化。
- **二级 = domain**：如"临时文件""更新残留""日志""崩溃转储"；只作为分组标题，不折叠，降低层级。
- **三级 = rule**：带复选框、体积、文件数、权限/运行中/不可访问徽标；展开显示解析到的路径与阈值。
- 默认可勾选（`design.md` §2.1 的交互式意图前提），但以下规则默认不选：`opt_in`（诊断/敏感，仍可手动勾选）、`owner_running`、`unscanned`、`needs_admin && !elevated`。其中后三类禁用；`opt_in` 保持可用，只是不替用户做决定。
- 类别复选框三态：全选 / 部分 / 全不选；类别下无可用规则时禁用。
- 顶部大数字 = 全部扫描命中；"选中 X" = 当前选择；Clean 按钮显示选中体积，避免"全选体积"与"实际清理体积"混淆。

### 7.3 四态

1. **idle**：品牌、磁盘概览、上次扫描摘要（若有）、"开始扫描"；明确"手动触发，不后台驻留"。
2. **scanning**：进度条、当前规则、已发现字节/文件、取消；不阻塞窗口。
3. **results**：大数字 + 类别列表 + 底部磁盘条；Rescan / Clean；未提权横幅；运行中/不可访问提示。
4. **cleaning → summary**：进度；完成后显示释放量、删除文件数、跳过原因分布与样本，可返回结果或重新扫描。

### 7.4 设计系统

- 背景 `#f5f6f8` / 深色 `#0e1116`；卡片 `#ffffff` / `#161a21`；分隔线 1px 低对比。
- 主色蓝 `#0b6bcb`（大数字、链接）；清理主按钮翠绿渐变 `#10b981 → #059669`；警告琥珀；危险红。
- 圆角：卡片 16px、按钮 12px、徽标 999px；阴影极轻，靠留白与分隔线。
- 字体：`Segoe UI Variable` / 系统 UI；数字 `font-variant-numeric: tabular-nums`；大数字 44–52px / 600。
- 分类图标：lucide + 类别色底（蓝/青/紫/琥珀/天蓝/玫红），不复制第三方品牌 logo。
- 动效 150–200ms；`prefers-reduced-motion` 关闭。
- 深浅色跟随设置/系统；`<html lang>` 随语言更新。

### 7.5 i18n 规范

- 所有 UI 文案进 `src/locales/{zh-CN,en-US}.json`；组件中禁止中英文字面量（品牌名、单位除外）。
- Rust 只返回 `code` / 枚举；UI 用 `errors.<code>`、`skip.<code>`、`packs.<pack>`、`domains.<A>`、`rules.<RULE_ID>` 映射。
- 规则文案 74 条 × 2 语言，缺失由 `scripts/check-i18n.mjs` 在 CI/构建前阻断。
- 体积格式化用 `Intl.NumberFormat`；日期用 `Intl.DateTimeFormat`；不手拼单位复数。
- 语言选项：跟随系统 / 简体中文 / English；持久化到设置。

### 7.6 后端适配层

`src/lib/backend/index.ts` 暴露 `scanStart / scanCancel / cleanStart / cleanCancel / getAppContext / ...`：

- Tauri 环境：`invoke` + `listen`。
- 浏览器环境（开发/截图）：`mock.ts` 生成真实感的 74 条结果，模拟扫描/清理进度，支持取消与中英切换。
- 组件只依赖适配层，不直接 import `@tauri-apps/api`，保证浏览器可预览、可测试。

---

## 8. 可扩展性

| 扩展 | 预留方式 |
|---|---|
| T2/D 只读归因报告 | 规则文件增加 tier（v3），扫描器复用；UI 增加"深度建议"页 |
| 新包/新类别 | `Pack` 枚举 + 规则 `pack`；前端 `packs` 顺序表与 locale 同步扩展 |
| 新 resolver | `Resolver` 枚举 + `resolve.rs` 单测；YAML 校验同步 |
| 新执行器 | `Executor` 枚举；`clean.rs` 按执行器分派；默认拒绝未实现组合 |
| 远程规则 | 先保持内置；未来加签名与版本号，不接受裸 URL |
| 多用户 | 当前只扫当前用户；`SYS-TEMP-OTHERUSERS` 仍为 D，需会话状态判断 |
| 主题/语言 | 全部 token 与 locale 文件化 |

**纪律：观察到的 ≠ 要做的。** 新增规则必须能回答 R/C/L 与契约违反类型，否则不进 YAML。

---

## 9. 已知限制（必须在文档与 UI 中诚实标注）

1. **硬链接不逐文件去重**：T1 路径通常不含 WinSxS 这类硬链接海；若同一文件被两条规则命中，可能高估。报告注明"估算"。
2. **分配大小**依赖 `GetCompressedFileSizeW`；失败回退逻辑大小并标注。
3. **回收站**只处理当前可读 SID；其他用户/损坏的 `$I` 项跳过。
4. **T1 不覆盖 T2 的无界缓存/版本堆积**；产品定位是"地板干净"，不是"天花板受控"。
5. **直接删除不可撤销**（见 §1.3）；UI 必须在确认框中明确，并在结果中给出跳过原因，避免"看起来删了其实没删"。
7. **长路径**：当前只在分配大小/删除/类型判断等操作使用 `\?\` 前缀；目录遍历仍依赖系统长路径支持。未开启 LongPaths 的机器上，超长路径会以 denied/path_too_long 跳过（不会误删，但会少报）。
8. **TOCTOU 残余风险**：扫描与删除之间存在时间窗口；若本机其他进程在窗口内把祖先目录替换为 junction，词法 root 检查无法完全封死。v1 的威胁模型是单用户手动清理，不把"删除窗口内主动替换 junction"视为攻击面；已在 [verification.md](verification.md) 记录。
9. **预览与执行的时间差**：clean 会重新遍历并重新判断年龄；用户在确认框停留期间跨过阈值的文件可能在执行时被删除。安全复核仍在，但"选中量"与"实际删除量"可能不完全一致。
6. **WebView2 / Windows 10+**；不支持 Win7/8。

---

## 10. 验收

| 项 | 标准 | 验证方式 |
|---|---|---|
| 规则完整性 | 74 条通过校验；无通配 ID；未知字段被拒 | `cargo test -p space-sweeper-core` |
| 计量诚实 | `unscanned` ≠ 0；跳过原因可展开 | Windows 实机 + 合成目录 |
| 零越界删除 | 只删 root 内、非 root、非重解析点、未过期、未被 keep 的文件 | 单测 + 代码审查 |
| 幂等 | 连续清理两次，第二次命中接近 0 | 合成目录集成测试 |
| 可取消 | 扫描/清理中途取消，UI 返回已完成计数 | 前端 mock + 实机 |
| 性能 | 全量扫描 < 10 秒（普通机器）；不卡 UI | Windows 实机计时 |
| i18n | 中英切换无残留；规则文案无缺失 | 脚本检查 + 截图 |
| 可构建 | Windows release exe 可产出并启动 | `scripts/windows/build.ps1` |
| 浏览器预览 | 不依赖 Tauri 可展示完整 UI | Vite + mock + Playwright 截图 |

---

## 11. 实现顺序

1. 规则 schema + 校验（已完成）
2. core：resolve → glob → scan → clean → recycle（可并行开发，但按此顺序评审）
3. Tauri 外壳 + CLI（依赖 core 门面）
4. 前端：设计系统 → 四态 → i18n → mock
5. 集成：Windows 真机只读扫描 → 合成目录清理 → release 构建
6. 独立审查：删除安全、i18n 覆盖、与本文/design.md 一致性
