# Space Sweeper · 验证记录

> 验证对象：v0.1.0 实现基线（74 条 T1 规则、Rust core、Tauri 2 外壳、React UI）。
> 方法：Linux 单测 + Windows 单测 + 真实机只读扫描 + 合成目录清理 + 浏览器/真实 WebView 截图 + 代码审查。
> **本轮没有在真实机上执行清理**；清理安全性由合成目录集成测试覆盖，避免误删真机数据。

---

## 1. 环境

| 项 | 值 |
|---|---|
| 开发环境 | WSL2 Ubuntu 24.04，源码在 WSL；Windows 侧构建 |
| Windows | Windows 11；C: 210 GB / D: 741.6 GB / 另有 E: |
| Rust | Windows stable 1.100，MSVC 14.44，Windows SDK 10.0.26100 |
| Node | 24.22（WSL 前端构建）；WebView2 158 |
| 权限 | 标准用户（非管理员），未触发 UAC |

## 2. 自动化测试

### 2.1 Rust

```text
Linux:   cargo test -p space-sweeper-core -p space-sweeper-cli
         core lib 56 + core integration 4 + CLI 3 = 63 passed, 0 failed
Windows: scripts/windows/cargo.ps1 test -p space-sweeper-core -p space-sweeper-cli
         core lib 52（4 个 cfg(unix) 排除）+ integration 4 + CLI 3 = 59 passed, 0 failed
Clippy:  cargo clippy -p space-sweeper-core -p space-sweeper-cli --all-targets  → 0 warnings
```

覆盖点：

- 规则 schema v2 校验：通配 ID、未知字段、相对路径、`**` 段规则、回收站路径、重复 ID。
- 路径：环境变量展开、未知变量报错、`.`/`..` 规范化、长路径、根去重与遮蔽。
- 扫描：absent / empty / hit / unscanned 四态；部分不可读子目录使规则保留 `denied` 并标记 root `partial`；reparse/symlink 不跟随；年龄边界；`keep` 保护；分配大小回退。
- 清理：只删 root 内、非 root、未过期、未 keep 的文件；空目录回收；二次清理幂等；管理员规则在标准权限下整条跳过；回收站 `$I`/`$R` 成对删除。
- 真实机只读扫描通过 CLI 与 Tauri 两条路径执行；clean 命令在 CLI 中必须显式 `--yes`。

### 2.2 前端

```text
npm run typecheck    ✅
npm run build        ✅  dist/，1811 modules，约 513 kB / gzip 156 kB（仅 Vite 大 chunk 提示）
npm run check:i18n   ✅  74 rules × zh-CN/en-US，无缺失/多余规则文案
npm run test         ✅  4 files / 28 tests
```

覆盖：字节/百分比/时长格式化、类别三态、默认选择（排除 ownerRunning / needsAdmin / unscanned / opt_in）、聚合分组、英文复数。

### 2.3 视觉

- 浏览器 Mock 四态 + 设置 + 清理确认 + 汇总：`docs/assets/screenshot-*.png`。
- 真实 Tauri WebView（通过 WebView2 CDP 驱动，真实 IPC）：`screenshot-app-idle/results/expanded/clean-dialog.png`。
- 1207×980 展示图：`screenshot-results.png`、`screenshot-results-dark-en.png`、`screenshot-summary.png`。
- 900×640 最小窗口无横向溢出（前端自测记录）。

## 3. 真实机只读扫描

命令（Windows CLI）：

```powershell
cargo run -p space-sweeper-cli -- scan --json %TEMP%\sweep-report.json
```

结果（run `scan-1796378174730`）：

| 指标 | 值 |
|---|---|
| 规则 | 74（hit 14 / empty 21 / unscanned 5 / absent 34 / error 0） |
| 可回收 | **2.2 GiB / 6,389 文件** |
| 目录 | 17,966（其中 12,781 个空目录） |
| 跳过 | denied 13、protected 1、reparse/cloud 2 |
| 耗时 | 1,220 ms（标准用户） |
| 提权 | 否 |

Top 命中：

| 规则 | 命中 |
|---|---|
| `DEV-VSC-VSIX` | 645.8 MiB / 23 文件 |
| `DEV-VSC-CACHE` | 407.5 MiB / 1,016 文件 |
| `DEV-VSC-CRASH` | 398.5 MiB / 13 文件 |
| `BR-CHROME-CRX` | 223.7 MiB / 28 文件 |
| `BR-EDGE-CACHE` | 510.8 MiB / 4,215 文件 |
| `BR-CHROME-CODE` | 83.7 MiB / 791 文件 |

诚实性核对：

- 5 条 `unscanned` 均为整条 root 不可读（SYS-TEMP-SVC/NETSVC/LOCALSVC、WIN-UPD-DO2、WIN-CRASH-LIVE），未渲染为 0。
- `SYS-TEMP-USER` 有 4 个不可读子目录，`resolved` 标记 `partial`，`denied=4`；UI 显示“部分可读”。
- 独立 PowerShell 交叉验证：`%LOCALAPPDATA%\Temp` 目录数 **16,634**，与扫描 `dirs=16,634` 一致；该目录 7 天前旧文件 0，与 `bytes=0` 一致。
- 回收站 3 个 `$I` 缺少 `$R`（D: 用户 SID 下确实只有孤立头文件），按损坏项跳过并写 warning；未删除孤立头文件。

## 4. Tauri 端到端

- 真实 exe 启动成功，窗口标题 `Space Sweeper`；`get_app_context` 返回真实卷、规则版本、设置、日志目录。
- 通过 WebView2 远程调试驱动真实 UI：点击“开始扫描” → 真实 IPC → 事件进度 → 约 1.2 s 后结果页显示更新规则后的真实总量；默认选择不包含 opt-in 诊断项。扫描提示（回收站 3 个孤立 `$I`）在结果页可展开查看。
- 打开真实“确认清理”对话框（559 文件 / 226 MB / 4 规则）后取消，**未执行删除**。
- 云占位判定额外覆盖 `FILE_ATTRIBUTE_RECALL_ON_OPEN` 与 `FILE_ATTRIBUTE_OFFLINE`（保守跳过）；回收站根目录也会先做 reparse 检查。
- 启动时规则校验失败会弹原生错误框并退出；设置写 `%APPDATA%\SpaceSweeper\settings.json`，日志写 `%LOCALAPPDATA%\SpaceSweeper\logs\`，扫描历史写 `history/scan-*.json`（已验证文件生成）。
- 生产 CSP 下 WebView 正常加载与 IPC；`favicon.svg` 返回 200；无控制台错误。

## 5. Windows 构建

```text
debug:   %CARGO_TARGET_DIR%\debug\space-sweeper.exe
release: %CARGO_TARGET_DIR%\release\space-sweeper.exe
```

默认 `%TEMP%\space-sweeper-target`；本机通过 `scripts/windows/env.local.ps1`（gitignore）指向 WSL 可访问的原生盘。

`scripts/windows/build.ps1 -SkipFrontend -Release` 复用 WSL 已构建的 `dist/`；原生 Windows 开发可省略 `-SkipFrontend`，由脚本调用 `npm run build`。

v0.1.1 release exe 已启动并通过 WebView2 CDP 驱动真实扫描：**2.2 GB / 6,389 文件 / 0 console errors**；与 CLI 报告一致。

## 6. 规则范围审计（v0.1.1）

触发问题：真实机 `WIN-CRASH-LIVE` 命中 9.4 GB 实时内核转储，且默认勾选，超出用户预期。

审计结论与修订：

| 规则组 | 修订 | 理由 |
|---|---|---|
| `WIN-CRASH-LIVE`、`WIN-CRASH-MEMORY`、`WIN-CRASH-MINIDUMP`、`WIN-CRASH-USERDUMPS` | **`opt_in: true` + 30 天** | 内核/驱动/应用转储是排障证据，不是普通缓存；单文件可达数 GB，删除不可逆。保留展示，但由用户显式勾选 |
| `WIN-LOG-IIS` | **`opt_in: true` + 30 天** | IIS 日志可能是安全审计证据；只在存在 IIS 的机器出现 |
| `WIN-CRASH-WER-MACHINE/USER` | 7 → **14 天** | 错误报告有诊断价值，7 天不足以覆盖一次支持响应周期；体量通常小于内核转储，保留默认勾选 |
| `WIN-LOG-CBS`、`WIN-LOG-DISM` | 1 → **7 天** | 组件/映像维护日志是系统修复的关键证据，1 天过于激进 |
| `WIN-LOG-WU` | 3 → **7 天** | 更新故障排查需要近期日志 |
| `WIN-UPD-PANTHER` | 7 → **14 天** | 安装/升级日志，保留两周便于回溯 |
| 临时文件、浏览器/IDE/应用缓存、云同步日志、虚拟化日志 | 保持 7 天默认勾选 | R0/R1、可再生成、无诊断证据属性；运行时由 `owner_process` 跳过 |
| 回收站 | 保持 30 天、默认勾选 | 原设计决策：内容已被用户删除过一次，30 天保留期把全清变成稳定排水 |
| 缩略图/图标缓存 | 保持 7 天默认 | 可再生成；被 Explorer 占用时只记 `locked` 跳过，不误删 |

真实机 UI 验证截图：[screenshot-app-optin.png](assets/screenshot-app-optin.png)。构造一个 10 MB、40 天前的 `%LOCALAPPDATA%\CrashDumps\sweeper-optin-test.dmp`，v0.1.1 扫描后该规则出现在结果中、复选框为**未选中且可用**，类别显示“含需确认项”；验证后已删除测试文件。

UI 同步：

- `opt_in` 规则在结果页显示“需确认”，类别显示“含需确认项”；默认不勾选，但复选框仍可用。
- 用户手动勾选后，清理确认框显示“其中 N 项为诊断/敏感数据，已由你手动勾选”。
- 默认选择测试覆盖 `opt_in`；CLI 仍可按显式 rule id 清理。

## 7. CI/CD 与内测发布

- **CI**（`.github/workflows/ci.yml`）：push main / PR 触发前端 typecheck/test/build/i18n/version、Rust fmt/clippy/test、Windows `cargo check` + core/CLI 测试。首个 run `47272772154` 全绿（7m13s）。
- **Release**（`.github/workflows/release.yml`）：tag `v*` 或手动触发，Windows runner 构建 NSIS + 便携 exe，创建 prerelease、上传 workflow artifact 与 SHA256 校验和。v0.1.1 由 tag `v0.1.1` 触发，run `47311619143` 全绿。
- v0.1.0 的 release run `47276097415` 全绿（8m34s）；v0.1.1 的 tag run `47311619143` 全绿，并验证了 tag 触发路径与校验和自动生成。发版过程中修复了 artifact 路径（workspace target 在根 `target/`）、PowerShell 数组与资产命名问题。
- 当前 release：`v0.1.1` prerelease；内测下载与验收清单见 [release.md](release.md)。v0.1.0 已被 v0.1.1 取代（后者修正诊断项默认勾选与保留期）。
- 当前安装包未做 Authenticode 签名，SmartScreen 会提示未知发布者；正式发布前补签名。

## 8. 审查结论与已知限制

- 前端不能传路径；`clean_start` 只接受 rule id，core 重新解析。已由集成测试 `clean_is_addressed_by_rule_id_only` 验证。
- 删除前逐项复核；合成目录测试覆盖 root 保护、keep、未过期、幂等、空目录回收。
- 空目录回收只看“是否真空”，不叠加年龄阈值；root 永远保留，目录本身不计入可回收字节。审查判断这与冻结契约不冲突（v1 可接受）；若未来要求“空目录也按龄”，应新增字段。
- 硬链接不做逐文件去重；回收站按 `$I`/`$R` 项处理，`$R` 未删净时保留 `$I`（避免无头 payload），取消时可能留下孤立 `$I`，下次扫描会提示损坏而不删除。
- **长路径**：分配大小/删除使用 `\\?\`，目录遍历仍依赖系统 LongPaths；未开启时超长路径会以 denied/path_too_long 跳过（不会误删，但少报）。
- **TOCTOU 残余风险**：扫描与删除之间若祖先目录被替换为 junction，词法 root 检查无法完全封死；v1 威胁模型不含“删除窗口内主动替换 junction”的本地攻击者。
- **预览与执行的时间差**：clean 重新遍历并重新判断年龄，确认框停留期间跨阈值的文件可能被执行删除；安全复核仍在，但实际集合可能略大于预览。
- 非管理员无法读取其他用户/系统 SID 与系统目录，报 denied/unscanned；提权由用户显式触发。
- 真实机清理未执行（安全考虑）；发布前如需要，建议先在一台可还原的测试机或合成目录上跑完整 clean 流程。
- NSIS 安装包已启用并由 GitHub Actions 发布为 prerelease `v0.1.1`：<https://github.com/SiriLee/space-sweeper/releases/tag/v0.1.1>。
- 安装包为 current-user；v0.1.1 在本机做静默安装/卸载冒烟：安装 exit 0、注册表 Uninstall 项显示 0.1.1、安装版可启动、卸载 exit 0、目录与注册表清理干净。
- release assets：`Space.Sweeper_0.1.1_x64-setup.exe`（约 1.9 MB）、`space-sweeper_windows_x64.exe`（约 5.3 MB）、`checksums.txt`；SHA256 已下载复核（`sha256sum -c` OK）。

## 9. 更新链路（v0.3.0）

- **仓库可见性**：切换为 public。更新源是 Release 资产，匿名读取是前提；私库资产需要 token，不能内置到桌面端。
- **机制**：`tauri-plugin-updater` 2.14.1 / `@tauri-apps/plugin-updater` 2.14.1；清单地址 `https://github.com/SiriLee/space-sweeper/releases/latest/download/latest.json`，全程不访问 `api.github.com`（无 token、无限速、CDN 缓存）。
- **签名**：生成 minisign 密钥对；公钥写入 `tauri.conf.json`，私钥与密码保存在 `~/.tauri/space-sweeper/`（0600）并写入 Actions Secrets。签名验证不可关闭，换钥会让旧客户端无法自动升级。
- **构建**：`bundle.createUpdaterArtifacts: true`；NSIS current-user 安装；updater `installMode: passive`；能力仅 `updater:allow-check` 与 `updater:allow-download-and-install`。
- **发版**：`tauri-action` 设置 `includeUpdaterJson: true`、`prerelease: false`、`uploadPlainBinary: false`；新增 `Verify updater manifest` 步骤，校验 `latest.json` 存在、签名非空、`url` 指向真实资产。便携 exe 不再发布（无法自更新）。
- **本地验证**：typecheck、vitest 28 项、i18n、version（含 updater 配置校验）、生产构建全部通过；浏览器 Mock 以 `?update=0.3.0` 覆盖横幅、设置页、确认弹窗三态，zh-CN / en-US 均正常；扫描或清理期间安装入口被禁用。
- **CI**：run `47336923493` 全绿（Frontend 23s / Rust Linux 48s / Windows check 约 10 分钟），Windows job 的 `cargo check -p space-sweeper` 覆盖插件接入。
- **未验证（需 Windows 真机 + 一次正式发版）**：安装 vN → 发布 vN+1 → 自动更新往返；断网/404/签名不匹配的实际表现。发布第一个带 updater 的版本后应按 [release.md §7](release.md) 跑一遍。
- **升级链起点**：v0.2.0 及更早版本没有 updater，需要手动安装第一个带更新能力的版本（建议 v0.3.0），之后才进入自动更新。

### 9.1 首次正式发版验证（v0.3.0）

- **Release**：tag `v0.3.0` 触发 run `47339242721`，5 分 41 秒全绿，全部步骤通过（含 `Verify updater manifest`）。发布为**正式 release**，`/releases/latest` 开始指向它。
- **资产**：`Space.Sweeper_0.3.0_x64-setup.exe`（2,617,874 B）、`Space.Sweeper_0.3.0_x64-setup.exe.sig`（444 B）、`latest.json`（2,102 B）、`checksums.txt`（101 B）。未上传便携 exe。
- **清单**：匿名 `curl` 拉取 `https://github.com/SiriLee/space-sweeper/releases/latest/download/latest.json` 返回 200，含 `windows-x86_64` 与 `windows-x86_64-nsis` 两个条目，URL 指向 setup.exe、`signature` 非空。
- **校验和**：下载安装包后 `sha256sum` = `cb2684204b579155531f13f0abdfcad15768d373b5e40dc7601bfd4ccf51158d`，与 `checksums.txt` 一致。
- **签名**：`.sig` 资产内容与清单 `signature` 逐字节相同；解码后 minisign key id `6ea1d087eba06277` 与 `tauri.conf.json` 公钥一致；用该公钥做 Ed25519 验证，文件签名（blake2b-512 预哈希）与 trusted comment 签名均通过。
- **仍待实机**：在 Windows 上安装 v0.3.0，再发一个更高版本，观察"启动 → 提示 → 确认 → 退出安装 → 自动重开"完整往返。

### 9.2 v0.3.1 发版验证

- **范围**：`aea0390` 的界面重构（页头更新入口取代横幅、设置更新区块固定行高、移除页头语言与规则数量行）＋ `publisher/homepage` 元数据修正。
- **本地**：`check:version v0.3.1`、i18n、typecheck、vitest 28 项、生产构建全过；浏览器 Mock `?update=0.3.2` 确认页头“更新”入口与设置更新区块布局正常。
- **CI/Release**：run `47347188902`，5 分 17 秒全绿；新增的“遍历校验所有 platform 条目”门禁首次生效并通过。
- **资产**：`Space.Sweeper_0.3.1_x64-setup.exe`（2,618,072 B）、`.sig`（444 B）、`latest.json`（2,102 B）、`checksums.txt`（101 B）。
- **校验**：`sha256sum -c checksums.txt` OK；匿名 `latest.json` 版本为 `0.3.1`；key id 匹配，文件签名（blake2b-512 预哈希）与 trusted comment 签名均通过；`/releases/latest` 指向 `v0.3.1`。
- **用途**：0.3.0 → 0.3.1 是第一次可实测的自动更新往返（0.3.0 已知上残余卸载键不影响 `/UPDATE` 路径）。

### 9.3 v0.3.2 发版验证（更新守卫）

- **范围**：启动时比对 `current_exe` 与注册表 `InstallLocation`，结果写入 `AppContext.installed`；不匹配的副本隐藏更新入口、跳过启动检查，设置页说明原因。文档同步纠正“卸载键 = 更新锚点”的删除边界。
- **CI**：守卫提交 `443a74c` 的 run `47358716320` 全绿（Windows `cargo check` 覆盖注册表读取代码）；发版 run `47364431124`，4 分 28 秒全绿。
- **资产**：`Space.Sweeper_0.3.2_x64-setup.exe`（2,619,917 B）、`.sig`（444 B）、`latest.json`（2,102 B）、`checksums.txt`（101 B）。
- **校验**：`sha256sum -c` OK；匿名 `latest.json` 版本 `0.3.2`（含 `windows-x86_64` 与 `-nsis`）；key id 匹配，文件签名（blake2b-512）与 trusted comment 签名均通过；`/releases/latest` → `v0.3.2`。
- **待实机**：正常安装后页头显示更新入口、日志为 `running from the registered installation`；把 exe 复制到其他目录启动后入口消失、日志为 `running outside the registered installation`。
