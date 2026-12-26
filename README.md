# 葫芦娃（GourdChat）桌面客户端

面向普通用户的官方 AI 桌面客户端。浏览器一键登录官方服务端（[ai.gourd.me](https://ai.gourd.me)，基于 new-api），自动同步模型与余额，直接开始 AI 对话——不需要手动填写 API Key、Base URL 或渠道分组。

- 技术栈：Tauri 2 + React 19 + TypeScript + Rust + SQLite
- 首发平台：Windows x64、macOS（Apple Silicon / Intel）
- 服务端仓库：[mems-code/new-api](https://github.com/mems-code/new-api)（分支 `gourdchat-desktop-auth`）

## 功能

- **浏览器授权登录**：PKCE（S256）+ 本机回调，设备专属登录会话；访问令牌只存内存，刷新令牌与设备令牌存系统钥匙串（Windows Credential Manager / macOS Keychain）
- **AI 对话**：SSE 流式输出、停止生成、Markdown 与代码高亮（Shiki 双主题）、思考过程折叠、Claude reasoning effort 档位
- **会话管理**：本地 SQLite 持久化、搜索、重命名、软删除、按账号隔离
- **模型管理**：自动同步、按厂商分组、默认模型记忆
- **账户**：余额显示、充值入口、退出登录
- **设置**：账户 / 设备 / 模型 / 外观（浅色、深色、跟随系统）/ 聊天（Enter 发送开关）/ 关于（版本、官网、反馈、检查更新、诊断日志）
- **诊断日志**：本机文件、5MB 轮转保留 3 份、写盘前脱敏（不含任何令牌或密码）、崩溃记录
- **输入法友好**：中文组合输入期间回车不上屏误发送；可选 Ctrl/Cmd+Enter 发送模式

## 安装

> 正式发行包将在 GitHub Releases 提供（Windows NSIS 安装包 / macOS DMG）。
> 当前阶段尚无正式代码签名：Windows SmartScreen 与 macOS Gatekeeper 会提示，
> 需要按发行说明放行。未签名安装包不会伪装为正式签名版。

## 从源码构建

前置：Rust（stable）、Node 20+、pnpm；macOS 另需 Xcode Command Line Tools。

```bash
pnpm install
# 开发模式（需要本地 new-api 或指向官方服务端）
GOURDCHAT_SERVER=https://ai.gourd.me pnpm tauri dev
# 生产构建
GOURDCHAT_SERVER=https://ai.gourd.me pnpm tauri build
```

编译期环境变量：

| 变量 | 作用 |
|---|---|
| `GOURDCHAT_SERVER` | 默认服务器地址（烧进构建；用户仍可在未设置时通过登录页表单修改） |
| `GOURDCHAT_TOKEN_GROUP` | 设备令牌固定分组（默认空 = 跟随用户分组） |

## 测试

```bash
# Rust 单元测试（含会话生命周期、PKCE、SSE 解析、本地数据库）
cd src-tauri && cargo test --lib

# 前端类型检查与构建
pnpm build

# 端到端测试：一键起本地 new-api（桌面授权分支）+ 播种账号和渠道，然后运行全部 E2E
# 注意：E2E 会读写本机真实钥匙串（service=gourdchat），请在自己的终端会话运行
.tools/scripts/e2e_setup.sh run
```

E2E 需要能构建 [new-api 桌面授权分支](https://github.com/mems-code/new-api/tree/gourdchat-desktop-auth)；
`NEWAPI_DIR` 环境变量可指定其位置（默认取本仓库同级的 `../new-api`）。

## 架构

```
src-tauri/src/
  auth/      浏览器授权登录（PKCE、本机回调）、会话刷新/恢复/登出
  relay/     设备令牌准备、模型列表、SSE 聊天中转
  secrets.rs 系统钥匙串读写（keyring-core 平台后端）
  db.rs      本地 SQLite（迁移、会话与消息、按账号隔离）
  log.rs     诊断日志（轮转、脱敏、崩溃记录）
  commands.rs Tauri 命令面（返回值不含任何凭据）
src/
  features/  登录页、聊天、侧边栏、设置页
  stores/    zustand 状态（auth/chat/conversations/models/session）
  lib/       IPC 封装、主题、偏好、额度格式化
```

安全边界：前端不接触任何令牌；访问令牌只在 Rust 内存；刷新令牌与设备 sk- 令牌只进系统钥匙串；
所有网络请求经 Rust 层；诊断日志写盘前脱敏。详见 `docs/audit/` 下的审计与验收报告。

## 许可

本项目采用 [MIT License](LICENSE)（最宽松的开源协议，用户决策）。服务端 new-api 为 AGPL-3.0，
与本客户端仅通过网络 API 通信、无代码链接关系；第三方 Rust/JS 依赖均为 MIT/Apache-2.0/BSD 类许可。