# Space Sweeper · 应用内更新

> 目标：已安装的副本能从 GitHub Releases 自动发现、下载并安装新版本，且不引入额外的服务器、token 或后台常驻进程。
> 本文只讲更新链路本身；构建、签名与发版操作见 [release.md](release.md)。

## 1. 结论性选择

| 决策 | 选择 | 原因 |
|---|---|---|
| 更新机制 | `tauri-plugin-updater`（官方） | 校验、下载、安装、重启都由插件完成，不自研 |
| 清单托管 | GitHub Release 资产 `latest.json` | 静态文件，CDN 缓存，无需运维 |
| 清单地址 | `https://github.com/SiriLee/space-sweeper/releases/latest/download/latest.json` | 匿名可读，随发版自动更新 |
| **不用 GitHub API** | `api.github.com` 完全不参与更新 | 见 §2 |
| 签名 | minisign（Tauri 内置，不可关闭） | 防篡改；私钥不出本机与 CI Secrets |
| 安装形态 | 仅 NSIS 安装版参与更新 | 便携 exe 无法自更新，已从 Release 资产移除 |
| 检查时机 | 每次启动一次，静默；另可手动检查 | 与"不常驻、不后台定时"的产品约束一致 |
| 安装时机 | 用户显式确认 | 安装会关掉应用，不能静默发生 |
| 未注册副本 | 不提供更新入口 | 安装器会把更新装到默认目录，产生第二份安装 |

## 2. 为什么不用 GitHub API

`GET /repos/{owner}/{repo}/releases/latest` 看起来更"聪明"，但它把更新链路绑在一堆外部约束上：

| 问题 | API | Release 资产 `latest.json` |
|---|---|---|
| 匿名额度 | 未认证 60 次/小时/IP，公司或校园共享出口很容易打满 | 无额度概念 |
| 私库 | 需要 token；把 PAT 打进桌面端等于公开泄露 | 仓库公开即可；本项目已 public |
| 响应体 | 全量 release 对象（数十 KB），需要客户端再解析 | 一份几十行的固定 schema |
| 缓存 | 动态、按请求计费 | CDN 边缘缓存，`latest` 别名指向最新正式版 |
| 兼容性 | 任何字段变更都可能影响解析 | 插件按 schema 校验，失败即"无更新" |

插件本身就按"清单"工作：静态 JSON 与动态服务端返回的是同一份结构。用 Release 资产意味着**不需要自己写版本比较、下载、重试、签名校验中的任何一步**。

代价是：必须发**正式 release**（`prerelease: false`），因为 `releases/latest` 不指向 prerelease。这条约束写在 release workflow 的注释里。

安装器只会按两个输入决定装到哪里：命令行 `/D`（更新时从不传）和注册表锚点 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Space Sweeper\InstallLocation`；锚点缺失时回退默认 `%LOCALAPPDATA%\Space Sweeper`。因此应用启动时会把 `current_exe` 的目录与该锚点比对，结果写入 `AppContext.installed`；不一致（便携或手工移动的副本）时**隐藏更新入口**，避免在默认目录又装一份。

## 3. 清单格式

`tauri-action` 在 `includeUpdaterJson: true` 时生成并上传：

```json
{
  "version": "0.3.0",
  "notes": "fix: WIN-UPD-DOWNLOAD 在 22H2 上误判路径",
  "pub_date": "2026-12-04T12:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "<.sig 文件内容>",
      "url": "https://github.com/SiriLee/space-sweeper/releases/download/v0.3.0/Space.Sweeper_0.3.0_x64-setup.exe"
    }
  }
}
```

- `version` 必须大于当前版本；插件默认拒绝降级。回滚需要用户手动安装旧包。
- `signature` 是 `.sig` 的**内容**，不是路径。
- 清单里所有平台条目都会先被完整校验，任何一条残缺都会导致整份清单失败——因此不要手工编辑它。
- NSIS 构建会同时列出 `windows-x86_64` 与 `windows-x86_64-nsis`（两者签名与 URL 相同）；插件按 bundle 类型取用后者。发版 workflow 会遍历校验每个条目。

## 4. 签名与密钥

- 公钥编译进 `src-tauri/tauri.conf.json` 的 `plugins.updater.pubkey`，运行时用它验证清单和安装包。
- 私钥只存在于本机 `~/.tauri/space-sweeper/` 与 GitHub Actions Secrets（`TAURI_SIGNING_PRIVATE_KEY` / `_PASSWORD`）。
- **签名不可关闭**：没有合法签名的包不会被安装。
- **换密钥的代价**：已安装的客户端只认编译进去的旧公钥，换钥后它们无法自动升级到新钥签名的包，必须手动安装一次。因此这份密钥应按"长期资产"管理：密码管理器 + 离线备份，不要随手重新生成。
- 这与 Authenticode 是两件事：minisign 只证明"这个更新包由密钥持有者签发"，不改善 SmartScreen 的"未知发布者"提示。

## 5. Windows 上的安装时序

1. 插件拉取清单，比较版本，返回 `Update` 句柄。
2. 用户确认后下载安装包到临时目录；期间通过事件回报字节进度。
3. 下载完成后**先验证签名**，再解包。
4. `ShellExecuteW` 启动 NSIS 安装器，参数包含 `/P`（passive 进度条）、`/UPDATE`、以及重启所需的原始启动参数。
5. **应用进程立即退出**（`std::process::exit(0)`）；所以 JS 侧 `downloadAndInstall()` 的 Promise 不会 resolve，UI 在收到 `Finished` 后即进入"正在安装"终态。
6. 安装完成后 NSIS 用原始参数重新拉起应用；设置与历史不受影响（`/UPDATE` 模式下不删快捷方式、不重置注册表）。

这意味着：**不要在 `downloadAndInstall` 之后写"安装完成"逻辑**，也不要试图自己 `relaunch()`。

## 6. 失败模式

| 现象 | 原因 | 用户看到 | 处理 |
|---|---|---|---|
| 检查静默失败 | 离线、代理、GitHub 不可达、20s 超时 | 无（启动检查） | 设置页可手动重试 |
| 检查报错 | 手动点击时网络失败 | "无法检查更新" | 重试按钮 |
| 清单 404 | 还没发过正式 release | 视为检查失败 | 发首个正式版后消失 |
| 清单校验失败 | 手工改过 latest.json / 上传不完整 | 检查失败 | 重新发版，CI 已加校验步骤 |
| 签名不匹配 | 私钥与公钥不配套、包被替换 | 安装前中止 | 重新构建，核对 Secrets |
| 降级被拒 | 清单版本 ≤ 当前版本 | "已是最新" | 回滚走手动安装 |
| 安装中崩溃 | 磁盘空间、杀软拦截 | 应用退出但版本未变 | 重新打开应用再次更新 |
| 便携 exe | 没有安装器 | 不提供更新入口 | 已从 Release 移除便携版 |

国内网络访问 `github.com` 的 Release 资产可能很慢。插件支持配置多个 endpoint，但**只会在非 2xx 时尝试下一个**，连接超时不会自动切换；因此不要指望用"镜像 endpoint"兜底超时场景，后续若需要国内镜像，应把镜像放在 endpoints 的第一位并保证其可用性。

## 7. 隐私

- 更新检查只发一个 `GET`，不携带设备标识、规则使用情况或扫描结果。
- 请求头仅含插件默认的 `User-Agent`（插件名/版本）；GitHub 侧能看到出口 IP，与浏览网页无异。
- 应用其余功能完全离线；没有遥测。

## 8. 渠道与后续

- 当前只有 `latest` 单渠道。
- 若将来需要内测渠道：复制一份 `latest.json` 为 `latest-beta.json`（CI 额外上传），再用 `UpdaterBuilder::endpoints` 在运行时按设置切换；静态清单方式下不建议用同一份 `latest` 混发。
- 差分更新（delta）Tauri 不提供，安装包体积即更新体积。
- 正式发布前建议补 Authenticode 签名，减少 SmartScreen 干扰；它与更新签名互不替代。
