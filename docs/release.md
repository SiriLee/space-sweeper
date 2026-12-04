# Space Sweeper · CI/CD、发版与自动更新

> 目标：每次改动有质量门禁；每个 tag 产出可安装的 Windows 包，并让已安装的副本能自行更新。
> 仓库为 **public**（更新链路的前提）。安装包**未签名**，仅用于早期分发。

## 1. 工作流总览

| 工作流 | 触发 | 内容 |
|---|---|---|
| [CI](../.github/workflows/ci.yml) | push `main` / PR | 前端 typecheck/test/build/i18n/version（含 updater 配置校验）；Rust fmt/clippy/test；Windows `cargo check` |
| [Release](../.github/workflows/release.yml) | `v*` tag / 手动 | Windows runner 构建 NSIS 安装程序 + 更新包，签名后发布**正式 release**，上传 `latest.json` 与 SHA256 |

Release 产物：

```
Space.Sweeper_<version>_x64-setup.exe    # NSIS，current-user，无需管理员安装
Space.Sweeper_<version>_x64-setup.exe.sig # 更新签名（base64 编码的 minisign 签名）
latest.json                               # 更新清单，应用从这里读取
checksums.txt                             # 安装包 SHA256
```

便携 exe 不再发布到 Release（无法自更新，且会被误当成安装版）。CI 的 `space-sweeper-<version>-windows` artifact 仍保留一份，仅用于调试。

更新链路的设计、失败模式与密钥策略见 [update.md](update.md)。

## 2. 版本策略

Semver，三处版本必须一致：

- `package.json` → `version`
- `src-tauri/tauri.conf.json` → `version`
- 根 `Cargo.toml` → `[workspace.package].version`

```bash
npm run check:version          # 三处一致 + updater 配置完整（pubkey / https endpoint / createUpdaterArtifacts）
npm run check:version v0.3.0   # 且与待发版 tag 一致
```

`release.yml` 在构建前会用 tag 调用该脚本，不一致直接失败。

> **升级链的起点**：v0.2.0 及更早的构建没有 updater，不能自动升级。用户需要手动安装第一个带 updater 的版本（建议 v0.3.0），之后才会收到自动更新。

## 3. 发版流程

### 3.1 tag 触发（推荐）

```bash
# 1. 三处改版本号
npm run check:version
# 2. 验证 + 提交
npm ci
npm run check:i18n && npm run test && npm run build
git add -A
git commit -m "chore(release): v0.3.0"
git push origin main

# 3. 打 tag 并推送（触发 Release）
git tag -a v0.3.0 -m "Space Sweeper v0.3.0"
git push origin v0.3.0
```

### 3.2 手动触发（不新增 tag 时）

GitHub → Actions → **Release** → Run workflow → 输入 `v0.3.0`。
工作流会以当前默认分支 HEAD 创建/更新该 tag 与 release。

### 3.3 为什么必须是正式 release

更新清单地址是 `releases/latest/download/latest.json`，而 `latest` 只指向**非 prerelease** 的最新发布。把 `prerelease` 改回 `true` 会让自动更新直接 404。若将来需要内测渠道，见 [update.md §8](update.md)。

## 4. 发布后检查

1. 打开 `https://github.com/SiriLee/space-sweeper/releases`，确认最新 release 内含：安装包、`*-setup.exe.sig`、`latest.json`、`checksums.txt`。
2. 匿名拉取清单（不登录、不带 token）：

```bash
curl -sSL https://github.com/SiriLee/space-sweeper/releases/latest/download/latest.json
```

应看到 `platforms.windows-x86_64` 的 `signature` 与 `url`。workflow 已自动校验：清单存在、签名非空、`url` 指向的资产真实存在。

3. 核对安装包 SHA256：

```powershell
Get-FileHash .\Space.Sweeper_0.3.0_x64-setup.exe -Algorithm SHA256
```

4. 在测试机安装上一版，启动后确认设置页出现"有可用版本"，完成一次更新往返（见 §7）。

## 5. 更新签名密钥

| 项目 | 位置 |
|---|---|
| 公钥（编译进应用） | `src-tauri/tauri.conf.json` → `plugins.updater.pubkey` |
| 私钥 | 本机 `~/.tauri/space-sweeper/space-sweeper.key`（0600） |
| 私钥密码 | 本机 `~/.tauri/space-sweeper/space-sweeper.key.password`（0600） |
| CI | Secrets `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` |

- 生成：`npx tauri signer generate -w ~/.tauri/space-sweeper/space-sweeper.key -p '<password>'`，然后把公钥粘进配置。
- **必做备份**：私钥与密码放进密码管理器，并留一份离线副本。丢失后无法再给已安装用户发更新，只能让所有人手动装一次新钥签名的包。
- **不要重新生成**：换钥 = 全量用户手动升级一次。密钥泄露时才是必须换。
- 私钥永不进仓库；`.gitignore` 与本机路径已隔离。

## 6. 安装程序行为

- **NSIS current-user**：默认安装到 `%LOCALAPPDATA%\Space Sweeper` 附近，安装不要求管理员权限；清理系统项仍由应用内"以管理员身份重启"显式提权。
- **WebView2**：依赖 Windows 10/11 自带或已安装的 Runtime；安装包不内置 runtime。
- **未签名**：SmartScreen 可能提示"未知发布者"；早期测试者需选择"仍要运行"。更新包的 minisign 签名只保证完整性与来源，不改变 SmartScreen 判断。
- **自动更新**：安装版启动时静默检查一次清单，设置页可手动检查；用户确认后才下载安装。安装时应用自动退出，完成后由 NSIS 重新拉起，设置和历史保留。
- **便携版**：不再分发；无安装器即无法自更新。

### 6.1 手动删过安装目录后，重装提示“无法卸载”

现象：重装时出现“已安装”页，选“安装前卸载”后弹“无法卸载！”。

- 原因：是否“已安装”只看注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Space Sweeper`。卸载选项会执行该项 `UninstallString` 指向的 `<旧目录>\uninstall.exe`；目录被手工删除后执行失败，安装器回退到选择页。
- 处理：选“请勿卸载”继续覆盖安装即可（目录重建、注册表重写，`%APPDATA%` 设置保留）。
- **只有当旧安装确实不存在**（目录里没有 `uninstall.exe`）时，才可删键后全新安装：

  ```powershell
  reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Space Sweeper" /f
  ```

  这个键同时是自更新的**安装位置锚点**：删掉一个仍然有效的安装，后续更新会落到默认 `%LOCALAPPDATA%\Space Sweeper`，旧目录里的副本从此不再更新；从旧副本启动时也不再显示更新入口（`AppContext.installed=false`）。

- 自动更新本身不受影响：更新以 `/UPDATE` 参数运行，会直接跳过卸载步骤。
- 页面上的“版本为 旧的”是 Tauri 中文语言串把 `older` / `unknown` 类别词代入，不代表版本号丢失。

## 7. 内测验收清单

- [ ] 在非生产 Windows 10/11 虚拟机上安装成功，开始菜单出现 Space Sweeper。
- [ ] 首次启动显示"标准权限"，扫描 74 条规则并在数秒内完成。
- [ ] 结果页类别、子类、规则详情可展开；中英文、深浅色切换正常。
- [ ] 关闭 Chrome/VS Code/OneDrive 后重新扫描，相关规则从"运行中"变为可选。
- [ ] 只对合成测试目录或可还原机器执行清理；确认结果页显示实际释放量与跳过原因。
- [ ] 回收站规则仅清理 30 天前项目；不出现孤立 `$R` 或误删。
- [ ] 卸载程序可移除应用；设置/日志目录可手动清理。
- [ ] **更新**：安装 vN，发布 vN+1 后启动，10 秒内出现更新提示；点击安装 → 应用退出 → 自动重开且版本为 vN+1。
- [ ] **更新失败可恢复**：断网启动不出现错误弹窗；设置页显示"无法检查更新"并可重试。
- [ ] **清理中禁止更新**：扫描/清理进行时，更新按钮不可用并提示完成后再安装。
- [ ] 收集 `%LOCALAPPDATA%\SpaceSweeper\logs` 与问题现象反馈。

> **警告**：T1 清理为永久删除，不提供撤销。内测不要在生产机或不可还原的数据上执行大规模清理。

## 8. 正式发布前

1. Authenticode 代码签名证书（EV/OV），在 Release workflow 中用 `signtool` 对 exe 与安装包签名。
2. 签名通过后再创建正式 release（本仓库当前已是正式 release，只是未做 Authenticode）。
3. 可选：提交 winget manifest，让 `winget upgrade` 也能更新。
4. 视需要增加 beta 渠道（独立清单文件 + 运行时切换 endpoint）。

## 9. 本地复现发版构建

原生 Windows：

```powershell
npm ci
npm run check:version
# 本机签名（值来自 ~/.tauri/space-sweeper/）
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content ~/.tauri/space-sweeper/space-sweeper.key -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Get-Content ~/.tauri/space-sweeper/space-sweeper.key.password -Raw
npm run tauri build -- --bundles nsis
# 产物：src-tauri\target\release\bundle\nsis\*-setup.exe 与 *.sig
```

WSL 只跑前端与 Rust 单测；安装包以 GitHub Actions 的 Windows runner 为准。
