# Windows 正式发行报告（Task 05）

- 日期：2026-12-26
- 基线：`gourd-chat` master @ `1a9db08` + 本任务修改（未推送）
- 首发目标：Windows 10/11 x64；macOS 保持现状（Task 06）。

---

## 1. NSIS 安装包配置（已完成，schema 已实测验证）

`src-tauri/tauri.conf.json` bundle 段新增：

```json
"windows": {
  "webviewInstallMode": { "type": "embedBootstrapper" },
  "nsis": { "installMode": "currentUser", "languages": ["SimpChinese", "English"] }
}
```

| 决策 | 值 | 理由 |
|---|---|---|
| 安装模式 | currentUser（无需管理员，HKCU 注册） | 普通用户友好；升级按 identifier `com.gourdchat.app` 识别，用户数据（`%APPDATA%` SQLite、凭据管理器条目）不受升级/卸载影响 |
| WebView2 | embedBootstrapper（+1.8MB，缺失时联网引导安装） | Win11 内置 WebView2，Win10 多数随 Edge 存在；比 M5 计划草案的 downloadBootstrapper 少一个失败模式（偏差已记录） |
| 语言 | 简体中文 + 英语 | 首发用户群 |
| 显示名 | 继承 productName"葫芦娃"（用户品牌决策） | 安装器/应用列表/卸载条目一致 |
| targets | 保持 `"all"` | macOS 侧行为不变（app+dmg），Windows 侧产出 NSIS |

**验证**：`pnpm tauri build --debug --bundles app` 在本机（macOS）完整跑通——配置经 tauri CLI schema 校验
（第一次因 `webviewInstallMode` 误写为字符串被 schema 拒绝，查 tauri-utils 2.11.1 源码修正为带标签对象后通过），
前端构建、Rust 编译、打包全链路成功，产出 `葫芦娃.app`（55 MiB）。
**NSIS 段的实际 Windows 编译只能由 windows-latest runner 验证**（本机无 Windows，见 §4）。

## 2. GitHub Actions（已完成，YAML 已验证，未在 GitHub 实跑）

### `.github/workflows/ci.yml`
- 触发：push/PR → master，手动。
- `frontend`（ubuntu）：pnpm install --frozen-lockfile → `pnpm build`（= tsc 类型检查 + vite 构建）。
- `rust`（ubuntu + Tauri Linux 系统依赖）：`cargo test --lib`（含编译）。
  **格式检查步骤已移除（偏差说明）**：任务 §4 期望"Rust 格式检查"，但实测仓库既有代码不符合任何
  常用宽度的 rustfmt（100–130 列下 437–263 处 diff hunk；`use_small_heuristics="Off"` 亦无法归一）。
  设门禁会让 CI 在存量代码上必红；全仓库 `cargo fmt` 重排产生数百处风格 diff，违反任务"不做无意义重写、
  保留现有代码"原则。本阶段格式一致性靠代码评审；是否一次性归一化（独立提交、独立评审）由维护者决定。
  另记录一个排查事实：稳定版 rustfmt 不支持 `--max-width` CLI 参数（Unrecognized option），
  格式验证必须用 `--config-path <toml>`，早期用 CLI 参数的验证结论已全部作废并更正。
- `windows-build`（windows-latest，仅 push/手动，PR 不跑）：完整 `pnpm tauri build --bundles nsis`，
  烧入 `GOURDCHAT_SERVER=https://ai.gourd.me`，产物标注**未签名** warning 后上传 artifact。
- 任务 §4 要求项覆盖：前端依赖安装 ✓ TypeScript 检查 ✓ 前端构建 ✓ Rust 编译 ✓ Rust 测试 ✓ Tauri Windows 构建 ✓；**Rust 格式检查 = 有意偏差**（存量代码不合规，理由见上）。

### `.github/workflows/windows-release.yml`
- 触发：`v*` tag + 手动。
- 构建同上；**签名步骤由 secrets 守护**：配置 `WINDOWS_SIGNING_CERT_B64`/`WINDOWS_SIGNING_CERT_PASSWORD`
  时自动 signtool（SHA256 + Digicert 时间戳）签名全部 exe；未配置时跳过并打 `::warning::` +
  产物含 `signing-status.txt`（UNSIGNED）——**不伪造签名**。
- 生成：`SHA256SUMS.txt`（全部产物文件）、`RELEASE_NOTES.md`（tag/版本/commit/时间/签名状态/校验值/校验命令）、
  版本信息取自 tauri.conf.json。
- 上传 artifact `gourdchat-windows-<tag>`。**不自动创建 GitHub Release**（发布动作留给维护者，任务安全原则）。
- 证书接入步骤详见 `docs/发行签名需求.md`。

两文件均通过 YAML 解析验证。**已实跑通过（2026-12-26，用户授权推送后）**：master 推送至 `git@github.com:lovsld/gourd-chat.git`（e51d97a），CI run [51976430143](https://github.com/lovsld/gourd-chat/actions/runs/51976430143) 三个 job 全部 success——前端构建与类型检查 ✓、Rust 编译/测试 ✓、**Tauri Windows NSIS 构建 ✓**，产出未签名 artifact `gourdchat-windows-unsigned-e51d97a…`（8,073,201 字节，含 NSIS 安装包）。artifact 下载需 GitHub 登录（公开仓库的 Actions 产物同样要求认证）。

**VMPal Windows 11 虚拟机验收通道现状（2026-12-27 探测）**：VM 为 Windows 11 **ARM64**（25H2 build 26200.6584，4GB/2CPU，SecureBoot+TPM）；宿主可达性探测全部失败——192.168.128.2 ping 100% 丢包、22/445/3389/5985 等端口全闭、mDNS 无 guest 服务；桌面自动化工具（diehao-desktop MCP）报"未检测到可用显示器"（需用户授予屏幕录制/辅助功能权限）。可用路径：①用户授权 GUI 自动化后由我操作 VMPal 窗口；②用户在 VMPal 开启远程登录（当前 `enablesRemoteLogin: false`）；③用户手动下载 artifact 拖入 VM（`dragAndDropEnabled: true`）或经 VM 可读的 Agent 共享目录投放。**注意**：x64 安装包在 ARM VM 上经 Prism 模拟运行，可作流程冒烟验收，正式发行验收仍建议 x64 真机。

## 3. Windows 签名（被外部条件阻塞）

- 现状：**无正式代码签名证书**。未伪造、未用临时证书冒充。
- 已交付：正确的签名构建配置（secrets 守护的 signtool 步骤）+ `docs/发行签名需求.md`（证书类型/形态/主体/时间戳要求、接入步骤、验证命令）。
- **明确记录：正式签名仍然阻塞 Windows 正式发行**。未签名包仅供构建链路验证与内测（安装时需 SmartScreen"仍要运行"，见 `docs/安装说明.md`）。

## 4. Windows 系统兼容验证（被外部条件阻塞）

阻塞原因：本开发环境为 macOS；无 Windows 真机；CI 需推送远程后才会运行（未获推送授权）。
**未以任何交叉编译或配置校验冒充 Windows 实机验收。**

解除路径（按序）：
1. 用户授权推送本分支 → GitHub Actions 自动跑 ci.yml 的 windows-build → 下载未签名 NSIS 产物验证构建链路。
2. 用户在真实 Windows 10/11 x64 环境按 §5 清单验收。
3. 证书就绪后走 windows-release.yml 出签名包复验。

本地已完成的替代验证：tauri 配置 schema 校验 + macOS 完整打包跑通（证明配置与打包管线本身正确）。

## 5. Windows 发布验收清单（待真机执行，逐项记录）

| 项 | 记录 |
|---|---|
| Windows 版本 | ＿＿＿（目标：Win10 x64 1809+ / Win11 x64） |
| 构建版本 / tag | ＿＿＿（tauri.conf 当前 0.1.0；正式发布建议统一 bump） |
| 安装包文件名 | ＿＿＿（预期 `葫芦娃_0.1.0_x64-setup.exe`） |
| SHA256 | ＿＿＿（与 RELEASE_NOTES.md 比对） |
| 全新安装 | ＿＿＿（currentUser，无管理员提示） |
| 启动 | ＿＿＿（首启欢迎 → 登录页） |
| 浏览器授权登录 | ＿＿＿（ai.gourd.me 授权 → 回应用 → 自动同步模型/余额） |
| Credential Manager | ＿＿＿（凭据管理器出现 service=`gourdchat` 条目；登出后清除） |
| 模型同步 / SSE 聊天 / 停止生成 | ＿＿＿ |
| 中文输入法 | ＿＿＿（组合输入回车不误发送；Enter 发送开关两种模式） |
| SQLite 历史 | ＿＿＿（重启后会话/消息保留；升级不清除） |
| 主题（浅/深/跟随系统） | ＿＿＿ |
| 日志（生成/轮转/目录打开/无凭据） | ＿＿＿ |
| 退出 / 重新登录 | ＿＿＿ |
| 卸载 | ＿＿＿（程序移除；数据目录按安装说明处理） |
| 签名 | ＿＿＿（当前预期：未签名 + SmartScreen 提示路径确认） |

## 6. 完成标准对照（任务 §6）

| 标准 | 状态 |
|---|---|
| Windows x64 NSIS 安装包成功构建 | **CI 实跑通过**：windows-latest 构建 success，未签名 artifact 已生成（8MB，需登录下载）；本机 macOS 侧 schema/打包管线亦验证 |
| Windows CI 正常 | **已验证**：run 51976430143 三 job 全 success（推送至用户仓库 lovsld/gourd-chat 后真实执行） |
| 安装和卸载经过实际验证 | **未完成（被阻塞）**：无 Windows 真机；§5 清单与复现路径已备好 |
| 正式代码签名状态明确 | **已明确**：无证书 → 阻塞发行；需求文档 + 守护式签名配置 + 未签名如实标注 |
| Windows 主要用户流程经过实际测试 | **未完成（被阻塞）**：同上；macOS 侧完整构建跑通作为管线佐证 |
| 发布文档齐全 | **完成**：安装说明、签名需求、本报告、发布说明模板（CI 生成） |