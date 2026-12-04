# Space Sweeper · CI/CD 与内测发版

> 目标：每次改动有质量门禁；每个 tag 产出可安装的 Windows 内测包，并从 GitHub Releases 分发。
> 当前安装包**未签名**，仅用于内测，不作为正式发布。

## 1. 工作流总览

| 工作流 | 触发 | 内容 |
|---|---|---|
| [CI](../.github/workflows/ci.yml) | push `main` / PR | 前端 typecheck/test/build/i18n/version；Rust fmt/clippy/test；Windows `cargo check` + core/CLI 测试 |
| [Release](../.github/workflows/release.yml) | `v*` tag / 手动 | Windows runner 构建 NSIS 安装程序 + 便携 exe，自动创建 **prerelease**，上传 SHA256 校验和 |

Release 产物：

```
Space.Sweeper_<version>_x64-setup.exe   # NSIS，current-user，无需管理员安装
space-sweeper_windows_x64.exe           # 便携版（Tauri action 的 release 资产名）
checksums.txt                           # SHA256
```

## 2. 版本策略

Semver，三处版本必须一致：

- `package.json` → `version`
- `src-tauri/tauri.conf.json` → `version`
- 根 `Cargo.toml` → `[workspace.package].version`

检查：

```bash
npm run check:version          # 三处一致
npm run check:version v0.2.0   # 且与待发版 tag 一致
```

`release.yml` 在构建前会用 tag 调用该脚本，不一致直接失败。

## 3. 发版流程

### 3.1 推荐：tag 触发

```bash
# 1. 改版本号（三处）
npm run check:version
# 2. 验证 + 提交
npm ci
npm run check:i18n && npm run test && npm run build
git add -A
git commit -m "chore(release): v0.2.0"
git push origin main

# 3. 打 tag 并推送（会触发 Release）
git tag -a v0.2.0 -m "Space Sweeper v0.2.0"
git push origin v0.2.0
```

### 3.2 手动触发（不新增 tag 时）

GitHub → Actions → **Release** → Run workflow → 输入 `v0.1.0`。
工作流会以当前默认分支 HEAD 创建/更新该 tag 与 prerelease。

### 3.3 发布后检查

1. 打开 `https://github.com/SiriLee/space-sweeper/releases`。
2. 确认 prerelease 里三个资产：安装包、便携 exe、`checksums.txt`。
3. Actions run 里另有 `space-sweeper-<version>-windows` artifact（包含安装包与便携 exe），便于保留构建证据。
4. 下载安装包并核对 SHA256：

```powershell
Get-FileHash .\Space.Sweeper_0.1.0_x64-setup.exe -Algorithm SHA256
```

5. 将 release 链接发给内测者。工作流默认 `prerelease: true`，不会出现在 Latest 正式版；正式发布时手动取消 prerelease。

## 4. 安装程序行为

- **NSIS current-user**：默认安装到 `%LOCALAPPDATA%\Space Sweeper` 附近，安装过程不要求管理员权限；清理系统项仍由应用内的“以管理员身份重启”显式提权。
- **WebView2**：依赖 Windows 10/11 自带或已安装的 WebView2 Runtime；安装包不内置 runtime（可显著减小体积）。
- **未签名**：Windows SmartScreen 可能提示“未知发布者”；内测者需选择“仍要运行”。正式发布前应配置 Authenticode 证书。
- **不自动更新**：当前没有 updater 配置；发版不会覆盖已安装版本，需要重新下载安装包。

## 5. 内测验收清单

- [ ] 在非生产 Windows 10/11 虚拟机上安装成功，开始菜单出现 Space Sweeper。
- [ ] 首次启动显示“标准权限”，扫描 74 条规则并在数秒内完成。
- [ ] 结果页类别、子类、规则详情可展开；中英文、深浅色切换正常。
- [ ] 关闭 Chrome/VS Code/OneDrive 后重新扫描，相关规则从“运行中”变为可选。
- [ ] 只对合成测试目录或可还原机器执行清理；确认结果页显示实际释放量与跳过原因。
- [ ] 回收站规则仅清理 30 天前项目；不出现孤立 `$R` 或误删。
- [ ] 卸载程序可移除应用；设置/日志目录可手动清理。
- [ ] 收集 `%LOCALAPPDATA%\SpaceSweeper\logs` 与问题现象反馈。

> **警告**：T1 清理为永久删除，不提供撤销。内测不要在生产机或不可还原的数据上执行大规模清理。

## 6. 签名与正式发布（后续）

正式发布建议补：

1. Authenticode 代码签名证书（EV/OV），在 Release workflow 中用 `signtool` 对 exe 与安装包签名。
2. 校验签名后再创建正式 release，而不是 prerelease。
3. 若要自动更新，配置 Tauri updater 公钥与 `TAURI_SIGNING_PRIVATE_KEY` secrets；当前版本明确不做自动更新。
4. 为安装包增加版本化 changelog 与已知问题列表。

## 7. 本地复现发版构建

原生 Windows：

```powershell
npm ci
npm run check:version
npm run tauri build -- --bundles nsis
# 产物：src-tauri\target\release\bundle\nsis\*-setup.exe
```

WSL 只跑前端与 Rust 单测；安装包以 GitHub Actions 的 Windows runner 为准。
