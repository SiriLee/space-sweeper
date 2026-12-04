# Space Sweeper · 规则参考

> **说明文档，非规格。** 全量规则库，按**生产者域**组织（同一生产者的契约一致、风险一致）。
> 档位定义见 [design.md](design.md) §1.4：`T1` 基础档 · `T2` 高级档 · `D` 决策项 · `X` 禁止项。
>
> **本文件是说明文档，不是规格。** 实现用的权威定义在 [`rules.t1.yaml`](../rules.t1.yaml)，只含 74 条 T1；两者冲突时以 YAML 为准。

| 档 | 条数 | 产品行为 |
|---|---|---|
| **T1** | 74 | 扫描、预演、清理（**产品实现范围**）|
| T2 | 52 | 仅识别，用于归因报告 |
| D | 46 | 只报告体量，建议手动处理 |
| X | 19 | 不扫描 |

T2/D/X 保留为**参考手册**：深度清理由用户手动或 AI 辅助完成，本清单提供判定依据与风险说明。

## 阅读说明

- `%VAR%` 按当前用户环境展开；`<Profile>` 表示 Chrome/Edge 的 `Default`、`Profile 1` 等。
- `...` 表示承接同组上一条的完整路径前缀，不参与实际解析。
- 所有规则**只清理目录内容，不删除目录骨架**。
- 所有路径在匹配前必须做规范化（展开、去 `..`、解析 junction），且**不跟随 reparse point**。
- `R0` 零成本 · `R1` 本地重算 · `R2` 需重下/重算 · `R3` 不可再生。
- 备注里的"锁"表示运行时通常被占用，需要跳过或走专用机制，不是失败。

---

## A. 系统临时文件

**生产者**：Windows 组件、安装器（MSI/Inno/NSIS）、几乎全部应用。
**契约**：进程退出或安装结束后即应删除；实际上大量残留。
**判据**：年龄 + 独占探测。

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `SYS-TEMP-USER` | `%LOCALAPPDATA%\Temp\**`、`%TEMP%\**` | 过期 | R0 | **T1** | 默认 7 天。两个路径在默认系统上是同一目录，运行期按 resolved path 去重；保留两条是为了覆盖 `TEMP` 被重定向到其他盘的情况。保留 `*.lock`、`clr-debug-pipe*`、`dotnet-diagnostic-*`；正在跑的安装器/构建会占用，靠独占探测跳过。**这是收益最大也最容易出事的规则**，阈值不要低于 3 天。注意此处**目录数远多于文件数**（浏览器残留的 `scoped_dir*` 等空目录），只按体积排序会漏掉它们，需同时统计条目数 |
| `SYS-TEMP-MACHINE` | `C:\Windows\Temp\**` | 过期 | R0 | **T1** | 需管理员。含 MSI 日志、驱动安装解压 |
| `SYS-TEMP-SVC` | `C:\Windows\SystemTemp\**` | 过期 | R0 | **T1** | 较新 Win11 引入，服务经 `GetTempPath2` 取到；需管理员 |
| `SYS-TEMP-SYSTEM` | `C:\Windows\System32\config\systemprofile\AppData\Local\Temp\**` | 过期 | R0 | **T1** | 需管理员。SYSTEM 账户临时文件，常见 GB 级残留 |
| `SYS-TEMP-NETSVC` | `C:\Windows\ServiceProfiles\NetworkService\AppData\Local\Temp\**` | 过期 | R0 | **T1** | 需管理员 |
| `SYS-TEMP-LOCALSVC` | `C:\Windows\ServiceProfiles\LocalService\AppData\Local\Temp\**` | 过期 | R0 | **T1** | 需管理员 |
| `SYS-TEMP-OTHERUSERS` | `C:\Users\*\AppData\Local\Temp\**` | 过期 | R0 | **D** | 删除**其他登录用户**的临时文件会打断他们正在运行的程序、可能丢失未保存内容。需要先判定该用户会话是否已卸载，属于运行时状态判断 |
| `SYS-TEMP-BOOST` | `C:\ProgramData\boost_interprocess\**` | 过期 | R0 | **T1** | Boost 进程间共享内存残留，按 PID 建子目录，从不回收；需管理员 |

> **实现要点**：不要把 `%TEMP%` 下的目录整体删掉。Inno Setup 的解压目录、MSI 的 `~DF*.tmp`、浏览器的 `scoped_dir*` 都是**运行中**的，靠 `L2 活性检测` 而非路径过滤来保护。
>
> **权限陷阱**：`C:\Windows\Temp`、`C:\Windows\SystemTemp`、`spool\PRINTERS` 对非管理员是**不可读**的。未提权时它们会静默返回 0 字节——「0」不等于「干净」。UI 必须区分「未扫描」与「已扫描且为空」，否则整体回收量会被系统性低估。

---

## B. Windows 更新与升级残留

**生产者**：Windows Update、Servicing Stack、功能更新（Setup）、传递优化。
**契约**：更新落地或升级完成后即可清理。

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `WIN-UPD-DOWNLOAD` | `C:\Windows\SoftwareDistribution\Download\**` | 过期 | R1 | **T1** | 更新包缓存，常见数 GB。被 `wuauserv` 占用时跳过；更稳的做法是 `net stop wuauserv` 后处理再启动 |
| `WIN-UPD-DO` | `C:\Windows\SoftwareDistribution\DeliveryOptimization\**` | 过期 | R1 | **T1** | 传递优化点对点缓存 |
| `WIN-UPD-DO2` | `C:\Windows\ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache\**` | 过期 | R1 | **T1** | 同上，另一位置 |
| `WIN-UPD-DATASTORE` | `C:\Windows\SoftwareDistribution\DataStore\Logs\**` | — | R1 | **D** | Windows Update 的 ESE 事务日志，服务运行时删除可能损坏 `DataStore.edb`；收益低（实测常为空）、风险不对称。**不做自动清理**；确需处理时停 `wuauserv` 后整体重置 |
| `WIN-UPD-BT` | `C:\$WINDOWS.~BT\**` | 过期 | R1 | **T1** | 功能更新暂存区，升级完成/取消后残留可达 10 GB+。**若 `setup.exe` 正在运行则跳过** |
| `WIN-UPD-WS` | `C:\$WINDOWS.~WS\**` | 过期 | R1 | **T1** | 同上 |
| `WIN-UPD-REAGENT` | `C:\$WinREAgent\**` | 过期 | R1 | **T1** | WinRE 更新暂存，系统通常自行删除 |
| `WIN-UPD-PANTHER` | `C:\Windows\Panther\**` | 过期 | R1 | **T1** | 安装/升级日志，保留 `setupact.log` 可选；阈值 14 天 |
| `WIN-UPD-OLD` | `C:\Windows.old\**` | **策略** | **R3** | **D** | 删了失去回滚到旧版本的能力。Windows 会在 10 天后自动删。只报告体量，交给用户/`cleanmgr` |

---

## C. 日志与诊断

**生产者**：CBS（组件服务）、DISM、Windows Update、WMI、Setup、打印后台。
**契约**：保留期到；实际上从不自动轮转。

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `WIN-LOG-CBS` | `C:\Windows\Logs\CBS\CBS.log`（T1；`CbsPersist_*.log`、`*.cab` 为候选，尚未入 v1） | 过期 | R0 | **T1** | 组件损坏的机器上可到 10 GB+。**单条收益最高的日志规则**。可能被 TrustedInstaller 持有，失败重试即可 |
| `WIN-LOG-DISM` | `C:\Windows\Logs\DISM\dism.log` | 过期 | R0 | **T1** | 同上，可增长到数 GB |
| `WIN-LOG-WU` | `C:\Windows\Logs\WindowsUpdate\*.etl` | 过期 | R0 | **T1** | 保留最近 3 天 |
| `WIN-LOG-MOSETUP` | `C:\Windows\Logs\MoSetup\*.log` | 过期 | R0 | **T1** | 就地升级日志 |
| `WIN-LOG-SIH` | `C:\Windows\Logs\SIH\*.log` | 过期 | R0 | **T1** | 服务初始化日志 |
| `WIN-LOG-NET` | `C:\Windows\System32\LogFiles\<白名单子目录>\**` | 过期 | R0 | **D** | **禁止整目录删除**。9 个子目录性质各异（`WMI\RtBackup` 活动 ETW、`Scm` 活动 `.evtx`、`Firewall` 可能是审计证据）。**白名单未确认前不进 T1**——未定义集合不满足"可精确定位"，见 design.md §1.4 |
| `WIN-LOG-SPOOL` | `C:\Windows\System32\spool\PRINTERS\**` | 过期 | R0 | **D** | 删除会取消排队中的打印任务；且必须停 `Spooler` 服务才能动。既非"随时可清"，也可能造成用户可感知的损失 |
| `WIN-LOG-IIS` | `C:\inetpub\logs\LogFiles\**` | 过期 | R0 | **T1** | 仅当存在 IIS；可能是安全审计证据，**默认不勾选（opt_in），30 天** |
| `WIN-LOG-WMI` | `C:\Windows\System32\LogFiles\WMI\RtBackup\**` | — | — | **X** | ETW 实时备份，被系统独占，**不可删** |
| `WIN-EVTX` | `C:\Windows\System32\winevt\Logs\*.evtx` | 策略 | — | **D** | 活动日志被锁；正确方式是 `wevtutil cl <name>`。删文件会破坏事件日志服务状态，且丢失取证信息 |
| `WIN-SRU` | `C:\Windows\System32\sru\*.dat` | — | — | **X** | 系统资源使用统计，被锁，不可删 |

---

## D. 崩溃转储与错误报告

**生产者**：内核崩溃、WER、应用 Crashpad。

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `WIN-CRASH-MEMORY` | `C:\Windows\MEMORY.DMP` | 过期 | R1 | **T1** | 单个文件常为 1–30 GB；是排障证据，**默认不勾选（opt_in），30 天** |
| `WIN-CRASH-MINIDUMP` | `C:\Windows\Minidump\*.dmp` | 过期 | R1 | **T1** | 小文件，数量多；蓝屏排障证据，**默认不勾选（opt_in），30 天** |
| `WIN-CRASH-LIVE` | `C:\Windows\LiveKernelReports\**\*.dmp` | 过期 | R1 | **T1** | 驱动/硬件实时转储，单文件可达 9 GB+；**默认不勾选（opt_in），30 天** |
| `WIN-CRASH-WER-MACHINE` | `C:\ProgramData\Microsoft\Windows\WER\ReportQueue\**`、`ReportArchive\**`、`Temp\**` | 过期 | R0 | **T1** | 需管理员；阈值 14 天 |
| `WIN-CRASH-WER-USER` | `%LOCALAPPDATA%\Microsoft\Windows\WER\ReportQueue\**`、`ReportArchive\**`、`Temp\**` | 过期 | R0 | **T1** | 阈值 14 天 |
| `WIN-CRASH-USERDUMPS` | `%LOCALAPPDATA%\CrashDumps\*.dmp` | 过期 | R0 | **T1** | 应用崩溃转储；**默认不勾选（opt_in），30 天** |

---

## E. 系统缓存（可再生成）

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `WIN-CACHE-THUMB` | `%LOCALAPPDATA%\Microsoft\Windows\Explorer\thumbcache_*.db` | 再生 | R1 | **T1** | 被 `explorer.exe` 持有，直接删会失败。策略：跳过，或提示"重启资源管理器后生效" |
| `WIN-CACHE-ICON` | `%LOCALAPPDATA%\Microsoft\Windows\Explorer\iconcache_*.db` | 再生 | R1 | **T1** | 同上 |
| `WIN-CACHE-THUMBDEL` | `%LOCALAPPDATA%\Microsoft\Windows\Explorer\ThumbCacheToDelete\**` | 过期 | R0 | **T1** | 缩略图删除暂存，无锁 |
| `WIN-CACHE-INET` | `%LOCALAPPDATA%\Microsoft\Windows\INetCache\**` | 再生 | R1 | **T1** | WinINet 缓存（旧 IE/部分桌面程序）|
| `WIN-CACHE-VIRTUALSTORE` | `%LOCALAPPDATA%\VirtualStore\**` | 策略 | **R3** | **D** | 这不是缓存：UAC 文件虚拟化把老程序对 `Program Files` 的写入重定向到这里，它是那些程序**实际的数据位置**。删了程序读不到自己的配置，且无法再生 |
| `WIN-CACHE-WEBCACHE` | `%LOCALAPPDATA%\Microsoft\Windows\WebCache\**`、`WebCacheV01.dat` | 策略 | **R3** | **D** | 这不是纯缓存：`WebCacheV01.dat` 是 WinINet 的统一存储，含缓存**以及 cookies、历史**。删除等于清除浏览数据、会让旧应用掉登录态 |
| `WIN-CACHE-COOKIES` | `%LOCALAPPDATA%\Microsoft\Windows\INetCookies\**` | **策略** | R2 | **D** | 是登录态，不是缓存 |
| `WIN-CACHE-FONT` | `C:\Windows\ServiceProfiles\LocalService\AppData\Local\FontCache\**` | 再生 | R1 | **T2** | 需停 `FontCache` 服务；常见数百 MB |
| `WIN-CACHE-PREFETCH` | `C:\Windows\Prefetch\*.pf` | 再生 | R1 | **T2** | 删了短期启动变慢，SSD 上收益很小。默认**不开**，仅作为"隐私"可选 |
| `WIN-CACHE-ASPNET` | `C:\Windows\Microsoft.NET\Framework64\v4.0.30319\Temporary ASP.NET Files\**` | 再生 | R1 | **T2** | 需管理员 |
| `WIN-CACHE-NGEN` | `C:\Windows\assembly\NativeImages_*\**` | 再生 | R2 | **X** | 需 `ngen` 重建，手动删会导致应用启动失败 |
| `WIN-CACHE-CONNECTED` | `%LOCALAPPDATA%\ConnectedDevicesPlatform\**` | 过期 | R1 | **T2** | 活动历史本地库 |
| `WIN-CACHE-EXPLORER-DB` | `%LOCALAPPDATA%\Microsoft\Windows\Explorer\*.db`（其余） | 再生 | R1 | **T2** | 需确认具体文件，避免误伤 |

---

## F. 组件存储与安装源（保护区）

> 这一组是"绝对不能用删文件解决"的典型。正确做法是调用官方机制。

| ID | 路径 / 机制 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `WIN-COMP-WINSXS` | `C:\Windows\WinSxS\**` | — | — | **X** | 组件存储，硬链接海。手动删会破坏系统。**只能用 DISM** |
| `WIN-COMP-DISM` | `DISM /Online /Cleanup-Image /StartComponentCleanup` | 策略 | R2 | **D** | 可回收数 GB。`/ResetBase` 会阻止卸载已装更新，需单独确认 |
| `WIN-COMP-INSTALLER` | `C:\Windows\Installer\**` | — | — | **X** | MSI/MSP 缓存，删了无法修复/卸载/更新。孤儿项只能通过 MSI API 判定 |
| `WIN-COMP-PATCHCACHE` | `C:\Windows\Installer\$PatchCache$` | — | — | **X** | 旧补丁缓存，Win10+ 已基本废弃 |
| `WIN-COMP-DRIVERSTORE` | `C:\Windows\System32\DriverStore\FileRepository\**` | — | — | **X** | 只能 `pnputil /delete-driver` |
| `WIN-COMP-DRV-OLD` | `pnputil /enum-drivers` → 删除旧版 `oem*.inf` | 策略 | R3 | **D** | 删错驱动会导致设备失效，必须用户确认 |
| `WIN-COMP-WINRE` | `C:\Windows\System32\Recovery\Winre.wim` | — | — | **X** | 恢复环境 |
| `WIN-COMP-ASSEMBLY` | `C:\Windows\Microsoft.NET\assembly\**` | — | — | **X** | GAC |

---

## G. 空间策略项（不是垃圾，是取舍）

| ID | 对象 | 机制 | R | 档 | 代价 |
|---|---|---|---|---|---|
| `WIN-POL-RECYCLE` | `C:\$Recycle.Bin\<SID>\**`、各盘 `$Recycle.Bin` | 过期 | R0 | **T1** | **只清超过 30 天的项**，基于 `$I<id>` 中的删除时间戳（不是文件 mtime）。交互式运行时默认勾选、可取消；无人值守默认不勾选。`SHQueryRecycleBin` 取总量、`IShellFolder` 枚举。稳态占用 ≈ 30 天的删除量 |
| `WIN-POL-HIBER` | `C:\hiberfil.sys` | `powercfg /h off` | R3 | **D** | 失去休眠 + 快速启动，文件大小≈内存 40–100% |
| `WIN-POL-PAGE` | `C:\pagefile.sys` | 系统属性 | R3 | **X** | 不是垃圾，动它有蓝屏风险 |
| `WIN-POL-SWAP` | `C:\swapfile.sys` | — | R3 | **X** | 同上 |
| `WIN-POL-VSS` | `System Volume Information\**` | `vssadmin resize shadowstorage` | R3 | **D** | 失去系统还原点；常是 5–15% 磁盘 |
| `WIN-POL-SEARCH` | `C:\ProgramData\Microsoft\Search\Data\Applications\Windows\Windows.edb` | 重建索引 | R3 | **D** | 常为 5–20 GB；删后需长时间重建 |
| `WIN-POL-DOWNLOADS` | `%USERPROFILE%\Downloads\**` | — | R3 | **D** | **用户文件**，最多提示"30 天未动的大文件" |
| `WIN-POL-OLDUSER` | `C:\Users\<已删除账户>` | `ProfileList` 比对 | R2 | **D** | 孤儿用户配置，可能含用户文件 |
| `WIN-POL-RESERVED` | `C:\Windows\System32\config\**` | — | R3 | **X** | 注册表配置单元 |

---

## H. 浏览器

**生产者**：Chromium 系（Chrome / Edge / Brave / Vivaldi / 360 / QQ）、Gecko（Firefox）。
**契约**：缓存可随时重建；**站点数据不可删**。
**关键边界**：`Cache` / `Code Cache` / `GPUCache` 可删；`Local Storage` / `IndexedDB` / `Cookies` / `Login Data` / `History` **绝对不可删**。

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `BR-CHROME-CACHE` | `%LOCALAPPDATA%\Google\Chrome\User Data\<Profile>\Cache\**` | 再生 | R1 | **T1** | 含 `Cache_Data` |
| `BR-CHROME-CODE` | `...\<Profile>\Code Cache\**` | 再生 | R1 | **T1** | JS 编译缓存 |
| `BR-CHROME-GPU` | `...\<Profile>\GPUCache\**`、`...\GrShaderCache\**`、`...\ShaderCache\**`、`...\GraphiteDawnCache\**`、`...\GPUPersistentCache\**` | 再生 | R1 | **T1** | 显卡/着色器缓存。注意新旧版本命名不一：新版拆成 `DawnGraphiteCache` 与 `DawnWebGPUCache`，旧版是 `DawnCache`，必须按存在性探测而非写死 |
| `BR-CHROME-AI` | `...\OptGuideOnDeviceModel\**`、`...\OptGuideOnDeviceClassifierModel\**`、`...\optimization_guide_model_store\**` | 再生 | R2 | **T2** | 端侧 AI 模型（Gemini Nano 一类），单机实测可达数 GB。删后按需重下，可用于"我没开 AI 功能却占了 4G"场景 |
| `BR-CHROME-CRX` | `...\component_crx_cache\**`、`...\extensions_crx_cache\**` | 再生 | R1 | **T1** | 组件与扩展的 CRX 包缓存 |
| `BR-CHROME-MEDIA` | `...\<Profile>\Media Cache\**` | 再生 | R1 | **T1** | 音视频分片缓存 |
| `BR-CHROME-SW` | `...\<Profile>\Service Worker\CacheStorage\**`、`ScriptCache\**` | 再生 | R2 | **T2** | PWA 离线内容，删了离线应用需重新加载 |
| `BR-CHROME-CRASH` | `...\Crashpad\**`（`reports`/`pending`/`completed`）| 过期 | R0 | **T1** | |
| `BR-CHROME-METRICS` | `...\BrowserMetrics\*.pma` | 过期 | R0 | **T1** | 遥测数据，常见数百 MB |
| `BR-CHROME-SWREP` | `...\SwReporter\**` | 过期 | R0 | **T1** | 软件报告器旧版本 |
| `BR-CHROME-OPT` | `...\OptimizationHints\**` | 再生 | R1 | **T1** | |
| `BR-EDGE-*` | `%LOCALAPPDATA%\Microsoft\Edge\User Data\<Profile>\Cache`、`Code Cache`、`GPUCache`、`Media Cache`、`DawnCache`、`DawnGraphiteCache`、`DawnWebGPUCache`；根级 `component_crx_cache`、`extensions_crx_cache`、`Crashpad`、`BrowserMetrics`、`DeferredBrowserMetrics` | 再生 | R1 | **T1** | 子目录档位同 Chrome（`Service Worker` 属 T2，见 `BR-CHROME-SW`）。Edge 独有的 `ProvenanceData`、`Edge Entity Extraction` 需单独判定，未列入本行 |
| `BR-BRAVE-*` | `%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\<Profile>\<同 Chrome 子目录>` | 再生 | R1 | **T1** | 仅覆盖 T1 子目录；`Service Worker` 等按 Chrome 档位归 T2 |
| `BR-VIVALDI-*` | `%LOCALAPPDATA%\Vivaldi\User Data\<Profile>\<同 Chrome 子目录>` | 再生 | R1 | **T1** | 同上 |
| `BR-360-*` | `%LOCALAPPDATA%\360Chrome\Chrome\User Data\<Profile>\<同 Chrome 子目录>` | 再生 | R1 | **T1** | 国产 Chromium，路径需按版本探测；仅覆盖 T1 子目录 |
| `BR-QQ-*` | `%LOCALAPPDATA%\Tencent\QQBrowser\User Data\<Profile>\<同 Chrome 子目录>` | 再生 | R1 | **T1** | 同上 |
| `BR-FF-CACHE` | `%LOCALAPPDATA%\Mozilla\Firefox\Profiles\<p>\cache2\**` | 再生 | R1 | **T1** | |
| `BR-FF-STARTUP` | `...\<p>\startupCache\**`、`shader-cache\**`、`thumbnails\**` | 再生 | R1 | **T1** | |
| `BR-FF-CRASH` | `%APPDATA%\Mozilla\Firefox\Crash Reports\**`、`Pending Pings\**` | 过期 | R0 | **T1** | |
| `BR-X` | `...\Local Storage\**`、`IndexedDB\**`、`Session Storage\**`、`Cookies`、`Login Data`、`History`、`Bookmarks` | — | — | **X** | 登录态与用户数据，删了等于退出所有账号 |

> **注意**：浏览器必须关闭才能可靠清理 `Cache`。运行中删除会得到大量 `ERROR_SHARING_VIOLATION`，应跳过而非强杀进程。

---

## I. 开发工具链 · 包管理器

**生产者**：npm / pnpm / yarn / pip / uv / cargo / go / gradle / maven / nuget / conda / scoop / choco / vcpkg / composer。
**契约**：包缓存可重下；**版本堆积**是老版本从不淘汰。
**这是开发者机器上最大的隐性增长源**，单机动辄 20–60 GB。

| ID | 路径 / 命令 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `DEV-NPM-CACHE` | `%LOCALAPPDATA%\npm-cache\_cacache\**` | 再生 | R2 | **T2** | 优先 `npm cache clean --force` |
| `DEV-PNPM-STORE` | `%LOCALAPPDATA%\pnpm\store\**` | 再生 | R2 | **T2** | 用 `pnpm store prune`（删活链接会破坏 node_modules）|
| `DEV-YARN-CACHE` | `%LOCALAPPDATA%\Yarn\Cache\**` | 再生 | R2 | **T2** | |
| `DEV-PIP-CACHE` | `%LOCALAPPDATA%\pip\Cache\**` | 再生 | R2 | **T2** | `pip cache purge` |
| `DEV-UV-CACHE` | `%LOCALAPPDATA%\uv\cache\**` | 再生 | R2 | **T2** | `uv cache clean` |
| `DEV-CARGO-REG` | `%USERPROFILE%\.cargo\registry\cache\**`、`src\**` | 再生 | R2 | **T2** | 源码与 crate 包，常见 5–20 GB |
| `DEV-CARGO-GIT` | `%USERPROFILE%\.cargo\git\db\**` | 再生 | R2 | **T2** | |
| `DEV-GO-MOD` | `%USERPROFILE%\go\pkg\mod\cache\download\**` | 再生 | R2 | **T2** | `go clean -modcache`（会连带清理已解压模块）|
| `DEV-GO-BUILD` | `%LOCALAPPDATA%\go-build\**` | 再生 | R1 | **T2** | `go clean -cache` |
| `DEV-GRADLE-CACHE` | `%USERPROFILE%\.gradle\caches\**` | 再生 | R2 | **T2** | 常见 5–30 GB |
| `DEV-GRADLE-DISTS` | `%USERPROFILE%\.gradle\wrapper\dists\<old>\**` | 无主 | R2 | **T2** | 只删非当前使用的旧版本 |
| `DEV-GRADLE-DAEMON` | `%USERPROFILE%\.gradle\daemon\**` | 过期 | R1 | **T1** | 守护进程日志 |
| `DEV-MAVEN` | `%USERPROFILE%\.m2\repository\**` | 再生 | R2 | **D** | 技术上可重下，但离线构建会直接失败；只建议清理 30 天未用的 SNAPSHOT |
| `DEV-NUGET` | `%USERPROFILE%\.nuget\packages\**`、`%LOCALAPPDATA%\NuGet\v3-cache\**`、`http-cache\**` | 再生 | R2 | **T2** | `dotnet nuget locals all --clear` |
| `DEV-CONDA` | `%USERPROFILE%\anaconda3\pkgs\**`、`miniconda3\pkgs\**` | 再生 | R2 | **T2** | `conda clean -a`；常见 10 GB+ |
| `DEV-VCPKG` | `%USERPROFILE%\vcpkg\buildtrees\**`、`downloads\**` | 再生 | R2 | **T2** | |
| `DEV-SCOOP` | `%USERPROFILE%\scoop\cache\**` | 再生 | R1 | **T2** | `scoop cache rm *` |
| `DEV-CHOCO` | `C:\ProgramData\chocolatey\lib-bad\**`、`%TEMP%\chocolatey\**` | 无主 | R0 | **T1** | 失败安装残留 |
| `DEV-COMPOSER` | `%LOCALAPPDATA%\Composer\cache\**` | 再生 | R2 | **T2** | |
| `DEV-RUSTUP-OLD` | `%USERPROFILE%\.rustup\toolchains\<old>\**` | 无主 | R3 | **D** | 用 `rustup toolchain uninstall`，别手删 |

---

## J. 开发工具链 · IDE 与构建缓存

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `DEV-VSC-CACHE` | `%APPDATA%\Code\Cache\**`、`CachedData\**`、`Code Cache\**`、`GPUCache\**`、`DawnGraphiteCache\**` | 再生 | R1 | **T1** | Electron 缓存 |
| `DEV-VSC-LOGS` | `%APPDATA%\Code\logs\**` | 过期 | R0 | **T1** | 保留最近 3 个会话 |
| `DEV-VSC-CRASH` | `%APPDATA%\Code\Crashpad\**` | 过期 | R0 | **T1** | |
| `DEV-VSC-VSIX` | `%APPDATA%\Code\CachedExtensionVSIXs\**` | 过期 | R0 | **T1** | 扩展安装包缓存，装完即无用，常达数百 MB |
| `DEV-VSC-WEBSTORAGE` | `%APPDATA%\Code\WebStorage\**` | 再生 | R2 | **T2** | Webview 的 IndexedDB/localStorage（如各类 AI 插件、笔记本 UI）。**常是整个 Code 目录最大的一项**，删后插件需重新登录或重建本地数据 |
| `DEV-VSC-WORKSPACE` | `%APPDATA%\Code\User\workspaceStorage\**` | 再生 | R2 | **T2** | 删了丢失每个工作区的 UI 状态与部分撤销历史 |
| `DEV-VSC-EXT-OLD` | `%USERPROFILE%\.vscode\extensions\<name>-<oldver>\**` | 无主 | R2 | **T2** | 只删同扩展的旧版本 |
| `DEV-CPPTOOLS-IPCH` | `%LOCALAPPDATA%\Microsoft\vscode-cpptools\**` | 再生 | R2 | **T2** | C/C++ 扩展的 IntelliSense 预编译头数据库（`ipch`）。**写过 C++ 的机器上轻松 5 GB+**，删后在打开项目时重建 |
| `DEV-JB-CACHE` | `%LOCALAPPDATA%\JetBrains\<Product><Ver>\caches\**`、`index\**`、`log\**` | 再生 | R2 | **T2** | 删了需要重新索引，大项目要几分钟 |
| `DEV-JB-OLD` | `%APPDATA%\JetBrains\<Product><OldVer>\**` | 无主 | R2 | **T2** | **版本堆积**重灾区，常有多个残留版本 |
| `DEV-VS-CMC` | `%LOCALAPPDATA%\Microsoft\VisualStudio\<ver>\ComponentModelCache\**` | 再生 | R1 | **T1** | |
| `DEV-VS-LOG` | `%TEMP%\VSTest\**`、`%TEMP%\VSGit*\**`、`%LOCALAPPDATA%\Temp\VSFeedbackVSRTCLogs\**` | 过期 | R0 | **T1** | |
| `DEV-VS-PKG` | `C:\ProgramData\Microsoft\VisualStudio\Packages\**`、`%LOCALAPPDATA%\Package Cache\**` | — | R3 | **D** | 修复/卸载/更新需要它。**极易被误判为垃圾**，常见 10 GB+ |
| `DEV-DOTNET-TEMP` | `%TEMP%\.net\**`、`%TEMP%\dotnet-diagnostic-*\**` | 过期 | R0 | **T1** | 诊断管道可能是活动的，靠独占探测 |
| `DEV-UNITY-CACHE` | `%LOCALAPPDATA%\Unity\cache\**`、`%APPDATA%\UnityHub\logs\**` | 再生 | R2 | **T2** | |
| `DEV-UNREAL-DDC` | `%LOCALAPPDATA%\UnrealEngine\Common\DerivedDataCache\**` | 再生 | R2 | **T2** | 常见 10–50 GB，删后重新编译着色器 |
| `DEV-ANDROID-CACHE` | `%USERPROFILE%\.android\cache\**` | 再生 | R2 | **T2** | **不要**动 `avd\*.img`（虚拟设备数据）|
| `DEV-DOCKER-CLI` | `%USERPROFILE%\.docker\**`（config 除外）| 再生 | R1 | **T2** | |

> **项目级产物另立模式**：`**\node_modules`、`**\target`、`**\build`、`**\dist`、`**\.next`、`**\CMakeFiles`、`**\bin\Debug`、`**\obj`、`**\.venv`、`**\__pycache__`、`**\.pytest_cache`。
> 这些是**开发者自己项目的产物**，删除会破坏工作区、且需项目上下文判断。**不进入自动清理**，作为独立的"项目深度清理"模式，要求用户显式选择目录并二次确认。

---

## K. 通讯与办公

> 这一组风险最高：聊天软件的"缓存"里可能存着用户**唯一的**图片、视频、文件副本。

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `APP-TEAMS-CACHE` | `%APPDATA%\Microsoft\Teams\Cache\**`、`Code Cache\**`、`GPUCache\**`、`logs\**`、`tmp\**` | 再生 | R1 | **T2** | 经典 Teams |
| `APP-TEAMS-NEW` | `%LOCALAPPDATA%\Packages\MSTeams_8wekyb3d8bbwe\LocalCache\**` | 再生 | R1 | **T2** | 新版 Teams |
| `APP-SLACK` | `%APPDATA%\Slack\Cache\**`、`Code Cache\**`、`GPUCache\**`、`logs\**` | 再生 | R1 | **T1** | Electron |
| `APP-DISCORD` | `%APPDATA%\discord\Cache\**`、`Code Cache\**`、`GPUCache\**`、`logs\**` | 再生 | R1 | **T1** | Electron |
| `APP-ZOOM` | `%APPDATA%\Zoom\logs\**`、`%LOCALAPPDATA%\Zoom\data\**`（缓存子目录）| 再生 | R1 | **T1** | |
| `APP-WECHAT-CACHE` | `%USERPROFILE%\Documents\WeChat Files\<id>\FileStorage\Cache\**`、`Temp\**` | 再生 | **R3** | **D** | **可能含唯一图片/文件副本**。只报告体量，不自动删 |
| `APP-WECHAT4` | `%USERPROFILE%\Documents\xwechat_files\<id>\...\Cache\**` | 再生 | **R3** | **D** | 4.x 新路径布局，同上 |
| `APP-WEWORK` | `%USERPROFILE%\Documents\WXWork\<id>\Cache\**`、`Temp\**` | 再生 | **R3** | **D** | 企业微信，同上 |
| `APP-QQ` | `%USERPROFILE%\Documents\Tencent Files\<qq>\...\Cache\**` | 再生 | **R3** | **D** | 同上 |
| `APP-DINGTALK` | `%APPDATA%\DingTalk\...\cache\**`、`%USERPROFILE%\Documents\DingTalk\...\cache\**` | 再生 | R2 | **T2** | 仅缓存子目录 |
| `APP-FEISHU` | `%LOCALAPPDATA%\Feishu\...\cache\**`、`%APPDATA%\Lark\**`（缓存子目录）| 再生 | R2 | **T2** | |
| `APP-OFFICE-FILECACHE` | `%LOCALAPPDATA%\Microsoft\Office\16.0\OfficeFileCache\**` | 再生 | R2 | **T2** | OneDrive/SharePoint 同步缓存，可从云端重下 |
| `APP-OFFICE-UNSAVED` | `%LOCALAPPDATA%\Microsoft\Office\UnsavedFiles\**` | — | R3 | **D** | **崩溃恢复数据**，删了丢失未保存文档 |
| `APP-OFFICE-ASD` | `%APPDATA%\Microsoft\Word\**\*.asd`、`Excel\**`、`PowerPoint\**` | — | R3 | **D** | 自动恢复文件，同上 |
| `APP-OFFICE-ROAM` | `%LOCALAPPDATA%\Microsoft\Outlook\RoamCache\**` | 再生 | R1 | **T1** | |
| `APP-OUTLOOK-OST` | `%LOCALAPPDATA%\Microsoft\Outlook\*.ost` | 策略 | R3 | **D** | 删了需全量重新同步，离线邮件不可用。大邮箱常 20–50 GB |
| `APP-OFFICE-LOCK` | `~$*.docx`、`~$*.xlsx`（已注册的用户文档目录内）| 无主 | R0 | **T1** | 必须先确认对应 Office 进程未运行；否则是正常锁文件 |
| `APP-WPS-BACKUP` | `%APPDATA%\kingsoft\office6\backup\**` | — | R3 | **D** | 备份中心，可能是唯一副本 |
| `APP-PDF-CACHE` | `%LOCALAPPDATA%\Adobe\Acrobat\*\Cache\**` | 再生 | R1 | **T1** | |

---

## L. 媒体、创作与游戏

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `APP-ADOBE-MEDIA` | `%APPDATA%\Adobe\Common\Media Cache Files\**`、`Media Cache\**` | 再生 | R2 | **T2** | Premiere/AE 的峰值缓存，常见 10–100 GB。删后重新 conform 耗时 |
| `APP-ADOBE-SCRATCH` | `%LOCALAPPDATA%\Temp\Adobe\**` | 过期 | R0 | **T1** | |
| `APP-DAVINCI-CACHE` | `%PROGRAMDATA%\Blackmagic Design\DaVinci Resolve\Support\...\CacheClip\**` | 再生 | R2 | **T2** | 优化媒体缓存 |
| `APP-OBS-LOG` | `%APPDATA%\obs-studio\logs\**` | 过期 | R0 | **T1** | |
| `APP-SPOTIFY` | `%LOCALAPPDATA%\Spotify\Storage\**` | **策略** | R2 | **D** | 离线下载的曲目，删了离线不可用 |
| `APP-TG-CACHE` | `%APPDATA%\Telegram Desktop\tdata\user_data\cache\**` | 再生 | R2 | **T2** | 媒体缓存，可从服务器重下 |
| `APP-STEAM-DL` | `...\steamapps\downloading\**`、`temp\**` | 过期 | R1 | **T1** | 未完成下载 |
| `APP-STEAM-CACHE` | `...\appcache\httpcache\**`、`depotcache\**`、`logs\**` | 再生 | R1 | **T2** | **不要**动 `steamapps\common`（游戏本体）|
| `APP-EPIC` | `%LOCALAPPDATA%\EpicGamesLauncher\Saved\Logs\**`、`webcache\**`、`VaultCache\**` | 再生 | R1 | **T2** | |
| `APP-BNET` | `C:\ProgramData\Battle.net\Agent\...\Logs\**` | 过期 | R0 | **T1** | |
| `APP-NV-DOWNLOADER` | `C:\ProgramData\NVIDIA Corporation\NVIDIA App\**`（旧版为 `Downloader\**`）| 过期 | R2 | **T2** | 驱动安装包与更新缓存，常达数 GB。新版接管为 `NVIDIA App` 目录，**不要写死旧路径**；只清缓存/下载子目录，`DisplayDriverRAS`、`NvTelemetry` 等遥测目录另计 |
| `APP-JIANYING` | `%LOCALAPPDATA%\JianyingPro\User Data\Cache\**` | 再生 | R3 | **D** | 剪映草稿缓存可能含唯一素材 |
| `APP-THUNDER` | `%APPDATA%\Thunder Network\...\cache\**` | **策略** | R3 | **D** | 下载器缓存可能含用户未转存的资源 |
| `APP-NETDISK` | `%APPDATA%\baidu\BaiduYunGuanjia\cache\**`、夸克/阿里云盘同类 | 再生 | R2 | **T2** | 仅纯缓存子目录 |

---

## M. 显卡与着色器缓存

**生产者**：驱动（NVIDIA/AMD/Intel）、D3D、游戏引擎。
**契约**：可完全重建，代价是首次运行卡顿。

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `GPU-D3D` | `%LOCALAPPDATA%\D3DSCache\**` | 再生 | R1 | **T2** | |
| `GPU-NV-DX` | `%LOCALAPPDATA%\NVIDIA\DXCache\**`、`GLCache\**`、`ComputeCache\**` | 再生 | R1 | **T2** | |
| `GPU-NV-PROG` | `C:\ProgramData\NVIDIA Corporation\NV_Cache\**` | 再生 | R1 | **T2** | 需管理员 |
| `GPU-AMD` | `%LOCALAPPDATA%\AMD\DxCache\**`、`GLCache\**`、`VkCache\**` | 再生 | R1 | **T2** | |
| `GPU-INTEL` | `%LOCALAPPDATA%\Intel\ShaderCache\**` | 再生 | R1 | **T2** | |

---

## N. 商店应用（UWP / MSIX）

**原则**：`LocalCache` / `TempState` 是缓存，`LocalState` / `RoamingState` 是应用数据，二者必须严格区分。

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `UWP-LOCALCACHE` | `%LOCALAPPDATA%\Packages\<PFN>\LocalCache\**` | 再生 | R2 | **T2** | 仅对**白名单包族**执行；部分应用把唯一数据放这里 |
| `UWP-TEMPSTATE` | `%LOCALAPPDATA%\Packages\<PFN>\TempState\**` | 过期 | R0 | **T1** | |
| `UWP-AC-TEMP` | `%LOCALAPPDATA%\Packages\<PFN>\AC\Temp\**` | 过期 | R0 | **T1** | |
| `UWP-LOCALSTATE` | `%LOCALAPPDATA%\Packages\<PFN>\LocalState\**` | — | — | **X** | 应用数据（存档、聊天库、账户）|
| `UWP-ROAMING` | `%LOCALAPPDATA%\Packages\<PFN>\RoamingState\**` | — | — | **X** | 同上 |

---

## O. 安装器与卸载残留

**生产者**：MSI / Inno / NSIS / VS Installer / 各类卸载程序。
**契约**：卸载时删除，实际大量遗漏 → **孤儿累积**。

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `INS-DL-INSTALL` | `%LOCALAPPDATA%\Downloaded Installations\**` | 过期 | R1 | **T2** | 已安装完成的安装包副本 |
| `INS-ORPHAN-APPDATA` | `%APPDATA%\<厂商>`、`%LOCALAPPDATA%\<厂商>` | 无主 | R2 | **D** | 需与 `Uninstall` 注册表项 + 已安装程序列表交叉比对 |
| `INS-ORPHAN-PROGRAMDATA` | `C:\ProgramData\<厂商>` | 无主 | R2 | **D** | 同上 |
| `INS-ORPHAN-PROGRAMFILES` | `C:\Program Files\<厂商>`、`C:\Program Files (x86)\<厂商>` | 无主 | R2 | **D** | 同上 |
| `INS-LNK-BROKEN` | 开始菜单 / 桌面 `*.lnk` 目标不存在 | 无主 | R0 | **D** | 用 `IShellLink::GetPath` 校验；删除是低风险但仍需确认 |
| `INS-SVC-ORPHAN` | 服务 `ImagePath` 指向不存在的 exe | 无主 | R2 | **D** | **不要自动删服务**，只报告 |
| `INS-TASK-ORPHAN` | 计划任务指向不存在的程序 | 无主 | R2 | **D** | 同上 |
| `INS-REG-ORPHAN` | `HKLM\...\Uninstall\*` 的 `InstallLocation` 不存在 | 无主 | R2 | **D** | 报告式，注册表操作必须可回滚 |

---

## P. 云同步

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `CLOUD-ONEDRIVE-LOG` | `%LOCALAPPDATA%\Microsoft\OneDrive\logs\**`、`setup\**` | 过期 | R0 | **T1** | 日志可达数 GB |
| `CLOUD-ONEDRIVE-TMP` | `%USERPROFILE%\OneDrive\.849C9593-D756-4E56-8D6E-42412F2A707B\**` | 过期 | R0 | **T1** | 同步临时区 |
| `CLOUD-PLACEHOLDER` | 带 `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` 的文件 | — | — | **X** | **云占位文件，删除会删云端真实文件** |
| `CLOUD-GDRIVE-LOG` | `%LOCALAPPDATA%\Google\DriveFS\Logs\**` | 过期 | R0 | **T1** | |
| `CLOUD-DROPBOX-LOG` | `%LOCALAPPDATA%\Dropbox\instance*\logs\**` | 过期 | R0 | **T1** | |

> 占位文件的判定是实现的关键：必须检查 `FILE_ATTRIBUTE_REPARSE_POINT` + reparse tag 属于 `IO_REPARSE_TAG_CLOUD_*`，或属性含 `RECALL_ON_DATA_ACCESS`。**这类文件在 `FindFirstFile` 里大小可能显示为真实大小，但本地占用为 0。**

---

## Q. 虚拟化与容器

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `VIRT-WSL-VHDX` | `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss\<GUID>\BasePath` 下的 `ext4.vhdx` | 策略 | R3 | **D** | 只增不减，单文件可达数十上百 GB。**必须从注册表 `Lxss` 读 `BasePath`**——`wsl --import` 或迁移后可位于任意盘；写死 `%LOCALAPPDATA%\Packages` 会完全漏掉。回收用 `wsl --manage <d> --set-sparse true` 或 `Optimize-VHD` |
| `VIRT-DOCKER-VHDX` | `%LOCALAPPDATA%\Docker\wsl\data\ext4.vhdx` | 策略 | R3 | **D** | 用 `docker system prune -a` + 压缩 vhdx |
| `VIRT-HYPERV-CKPT` | Hyper-V 检查点 | 策略 | R3 | **D** | 用 `Remove-VMSnapshot` |
| `VIRT-VBOX-LOG` | `%USERPROFILE%\VirtualBox VMs\*\Logs\**` | 过期 | R0 | **T1** | |
| `VIRT-VBOX-SNAP` | `*.vdi` 差异盘 / `Snapshots\**` | 策略 | R3 | **D** | 合并快照是危险操作 |
| `VIRT-VMWARE-SNAP` | `*.vmdk` 快照链 | 策略 | R3 | **D** | 同上 |

---

## R. 其他通用残留

| ID | 路径 | 契约 | R | 档 | 备注 |
|---|---|---|---|---|---|
| `MISC-DL-PARTIAL` | 已注册应用目录下的 `*.crdownload`、`*.part`、`*.partial`、`*.download` | 过期 | R0 | **D** | "已注册应用目录"这个集合尚未定义；无定义时等价于全盘按扩展名扫，违反 design.md §1.4 否决规则。**待定义后升 T1** |
| `MISC-LOG-ROTATE` | 已注册应用目录下的 `*.log.[0-9]`、`*.old.log` | 过期 | R0 | **D** | 同上：集合未定义。禁止全盘按扩展名匹配 |
| `MISC-ETL` | `%ProgramData%\Microsoft\Windows\**\*.etl` | 过期 | R0 | **D** | 按扩展名跨子目录匹配，违反"可精确定位"要求；活动跟踪会话的文件同样命中。目前只确认 `WER\Temp` 可清（已由 `WIN-CRASH-WER-*` 覆盖） |
| `MISC-AV-QUAR` | 杀软隔离区 / 定义库 | — | — | **X** | 永不触碰 |
| `MISC-EDR` | EDR 遥测缓存 | — | — | **X** | 同上 |
| `MISC-SQL` | `C:\ProgramData\Microsoft\SQL Server\**` | — | — | **X** | 实例数据 |
| `MISC-CRASHPLAN` | 任意 Electron 应用 `Crashpad\**` | 过期 | R0 | **D** | "任意 Electron 应用"未枚举；需先有应用白名单。已登记的 Electron 应用（Slack/Discord/Teams/Code）各有条目覆盖 |

---

## 汇总矩阵

| 域 | T1 | T2 | D | X |
|---|---|---|---|---|
| A 系统临时文件 | 7 | 0 | 1 | 0 |
| B Windows 更新与升级残留 | 7 | 0 | 2 | 0 |
| C 日志与诊断 | 6 | 0 | 3 | 2 |
| D 崩溃转储与错误报告 | 6 | 0 | 0 | 0 |
| E 系统缓存（可再生成） | 4 | 5 | 3 | 1 |
| F 组件存储与安装源（保护区） | 0 | 0 | 2 | 6 |
| G 空间策略项（不是垃圾，是取舍） | 1 | 0 | 5 | 3 |
| H 浏览器 | 17 | 2 | 0 | 1 |
| I 开发工具链 · 包管理器 | 2 | 16 | 2 | 0 |
| J 开发工具链 · IDE 与构建缓存 | 7 | 10 | 1 | 0 |
| K 通讯与办公 | 6 | 5 | 8 | 0 |
| L 媒体、创作与游戏 | 4 | 7 | 3 | 0 |
| M 显卡与着色器缓存 | 0 | 5 | 0 | 0 |
| N 商店应用（UWP / MSIX） | 2 | 1 | 0 | 2 |
| O 安装器与卸载残留 | 0 | 1 | 7 | 0 |
| P 云同步 | 4 | 0 | 0 | 1 |
| Q 虚拟化与容器 | 1 | 0 | 5 | 0 |
| R 其他通用残留 | 0 | 0 | 4 | 3 |
| **合计** | **74** | **52** | **46** | **19** |

共 **191** 条规则，其中 T1 **74** 条为产品扫描范围。

---

## 首轮实现建议（仅 T1）

按"收益 × 安全 × 实现成本"排序。以下均为完整规则 ID，可直接据此生成扫描清单：

| # | 规则 ID | 说明 |
|---|---|---|
| 1 | `WIN-LOG-CBS`、`WIN-LOG-DISM`、`WIN-LOG-WU` | 单点可达 10 GB，零风险 |
| 2 | `WIN-CRASH-MEMORY`、`WIN-CRASH-MINIDUMP`、`WIN-CRASH-LIVE`、`WIN-CRASH-WER-MACHINE`、`WIN-CRASH-WER-USER` | 崩溃转储与错误报告 |
| 3 | `SYS-TEMP-USER`、`SYS-TEMP-MACHINE`、`SYS-TEMP-SVC`、`SYS-TEMP-SYSTEM` | 临时文件主体 |
| 4 | `WIN-UPD-DOWNLOAD`、`WIN-UPD-BT`、`WIN-UPD-WS` | 更新与升级残留 |
| 5 | `BR-CHROME-CACHE`、`BR-CHROME-CODE`、`BR-CHROME-GPU`、`BR-CHROME-CRX`、`BR-CHROME-MEDIA`、`BR-EDGE-*` | 浏览器缓存 |
| 6 | `DEV-VSC-CACHE`、`DEV-VSC-LOGS`、`DEV-VSC-CRASH`、`DEV-VSC-VSIX` | VS Code 缓存 |
| 7 | `APP-SLACK`、`APP-DISCORD`、`APP-TEAMS-CACHE` | Electron 应用缓存 |
| 8 | `WIN-CACHE-THUMB`、`WIN-CACHE-ICON`、`WIN-CACHE-INET`、`WIN-CACHE-VIRTUALSTORE` | 系统缓存 |
| 9 | `CLOUD-ONEDRIVE-LOG`、`SYS-TEMP-BOOST` | 云同步日志、Boost 共享内存 |
| 10 | `WIN-POL-RECYCLE` | 走 Shell API，不直接删文件 |

首批**不含**：T2 / D / X 全部；需停服务或多用户判定的项；`WIN-UPD-BT` 等升级暂存区（阈值取 30 天）。
