# 客户端产品化报告（Task 04）

- 日期：2026-12-26
- 基线：`gourd-chat` master @ `0b1312b` + 本任务修改（未推送）
- 品牌决策（用户已确认）：**维持现状**——显示名"葫芦娃"，包名/二进制名 gourd-chat；不改 f53ae1c 的决定，与线上服务端 system_name=葫芦娃 一致。

---

## 1. 品牌统一（任务 §1）

| 项 | 现状 | 本任务动作 |
|---|---|---|
| productName / 窗口标题 | `葫芦娃`（tauri.conf.json:3,17） | 不变（决策） |
| mainBinaryName / identifier | `gourd-chat` / `com.gourdchat.app` | **不变**（identifier 稳定，用户数据目录与钥匙串条目不受影响） |
| index.html title | `葫芦娃` | 不变 |
| 登录页名称 | 服务器 system_name，兜底"葫芦娃"（LoginPage.tsx:64） | 新增一行欢迎语"登录即可开始 AI 对话" |
| 应用图标 | 全套自制图标（提交 1338d30…b7d24f4） | 不变 |
| 安装包显示名称 | 未配置（bundle.targets="all" 无 NSIS 段） | Task 05 配置 |
| README | **Tauri 模板** → 已重写为产品说明（功能、构建、测试、架构、安全边界、许可现状） | ✅ 本任务 |

## 2. 首次启动体验（任务 §2）

- 首启流程（已有 + 本任务补强）：booting spinner → 登录页（logo、产品名、欢迎语、"在浏览器中登录"）→ 浏览器授权 → 成功后自动：准备设备令牌（relayPrepare）→ 同步模型（modelsList refresh）→ 拉余额（refreshUser/loadStatus）→ 进入聊天主界面（App.tsx Main）。**全程不要求填写 API 地址或 Key**；仅当构建未烧入 GOURDCHAT_SERVER 且本地无保存地址时才显示服务器表单（既有设计，正式发行构建会烧入官方地址，见 Task 05）。
- 新增空态引导 `EmptyHint`（ChatView.tsx）：区分"正在加载模型…"/模型加载失败（可重试；分组未开放时不给重试）/"账号下还没有可用的模型"（指引去网页端检查分组与渠道权限 + 刷新按钮）/就绪（"有什么可以帮你？"）。
- 余额不足：既有 ErrorBox → "去充值"按钮（MessageItem.tsx:43-48）；注册入口：登录页 register_enabled 时显示（既有）。

## 3. 设置页面（任务 §3）——新建

- 新文件：`src/components/ui/dialog.tsx`（极简模态：Esc/遮罩关闭，无第三方依赖）、`src/features/settings/SettingsPage.tsx`；入口：侧边栏账户区齿轮按钮。
- 六个分区（按任务清单）：
  - **账户**：登录状态、用户（显示名+ID）、余额（+刷新）、服务器地址、退出登录。
  - **设备**：设备名称（新命令 `app_info` 返回本机名）、本机令牌名与状态、**重置本机令牌**（新命令 `relay_reset`：清本地 sk- 副本并从服务端重新准备——M5 计划 2.3 项）。
  - **模型**：默认模型下拉（复用 models store 的 select/ids）+ 说明。
  - **外观**：跟随系统/浅色/深色（§4）。
  - **聊天**：Enter 发送开关（关闭后 Ctrl/Cmd+Enter 发送、Enter 换行——对中文输入法用户更稳；`src/lib/prefs.ts` 持久化，Composer 实时读取）。
  - **关于**：产品名、版本（`app_info`）、官网（open_web 站内根路径）、反馈（仓库 issues）、检查更新（仓库 releases 页；v1 不做自动更新，无 updater 基建，如实呈现为"打开下载页"）、日志目录（§6）。
- 不向普通用户暴露技术性配置：无 API Key/URL/渠道/分组编辑入口（服务器地址仅在未设置或连接失败时经登录页表单出现，维持既有决策 M5 2.3）。

## 4. 主题（任务 §4）——已实现

- `src/lib/theme.ts`：system/light/dark，localStorage 键 `gourdchat.theme`，`applyTheme` 切换 `<html>.dark` + colorScheme；`initTheme` 在 main.tsx 渲染前调用，并监听 `prefers-color-scheme` 变化（跟随系统模式实时响应）。
- **防闪白**：`public/theme-init.js` 由 index.html 同步加载（CSP 禁止内联脚本，故为独立文件；键名与 theme.ts 一致并有注释互相锁定）。
- 适配面：全部页面本就用 CSS 变量（index.css:22-49 双套 oklch 调色板）；新设置弹窗用 bg-card/border/text-muted-foreground 变量 ✓；输入框/按钮/侧边栏变量 ✓；**代码块**：Shiki worker 已加载 github-light/github-dark 双主题，`.dark .shiki` 切 `--shiki-dark`（index.css:72-75）✓。
- 持久化 ✓；跟随系统响应变化 ✓。

## 5. 中文输入法（任务 §5）

- **代码验证（已存在，本任务复核）**：组合输入三重防护 `composing ref || isComposing || keyCode===229`（ChatView.tsx:150-156、Sidebar 重命名:60）——组合期间回车只上屏不发送；Shift+Enter 换行；粘贴/长文本/多行无特殊路径。
- 本任务新增：Enter 发送可关闭（Ctrl/Cmd+Enter 模式），降低 IME 用户误发送风险；placeholder 随设置变化。
- **平台级 IME 自动化测试：未完成（如实标注）**。仓库无前端测试基建（无 vitest/Playwright），M5 计划的 Playwright CDP `imeSetComposition` 自动化需要浏览器 E2E 环境；本阶段以代码级验证 + Task 05 Windows CI/真机验收覆盖。逻辑单元化（可测的纯函数抽取）列为后续小任务。

## 6. 日志和诊断（任务 §6）——已实现

- 新模块 `src-tauri/src/log.rs`（无新依赖）：
  - **分级**：INFO/WARN/ERROR；**轮转**：单文件 5MB 上限，轮转保留 3 份（gourdchat.log.1…3）；启动时超限先轮转。
  - **崩溃信息**：panic 钩子记录位置、原因、backtrace 后交还默认钩子（release panic=abort 前落盘）。
  - **脱敏**：写盘前 `scrub` 兜底——`sk-`/`Bearer ` 保留末 4 位掩码，`new_api_refresh=`/`refresh_token`/`code_verifier`/`password`/`Cookie:`/`code=` 全掩码；2 个单元测试覆盖（含多字节字符、边界形态）。业务代码本身不拼接凭据（双层防护）。
  - **埋点**（只记分类与用户可见文案）：应用启动+版本；浏览器登录成功（user_id）/未成功（错误种类+消息）；登出；服务器地址变更；启动恢复三分支；刷新被拒（HTTP 码）/来源不受信；会话失效清凭据；聊天失败（ErrorKind+消息）；设备令牌被拒重建 ×2；用户重置令牌。**不记录完整认证请求**（无请求体/头部日志）。
  - 日志目录 = 系统 app_log_dir；`open_log_dir` 命令（opener open_path）+ 设置页"日志目录"按钮 = v1 的"用户主动导出诊断日志"（打开目录自行复制；打包导出列后续）。
- lib.rs setup 最先调用 `log::init`。

## 7. 稳定性（任务 §7）——既有实现复核 + 缺口

已验证（代码 + 既有测试）：SSE 空闲超时 180s/总时长 30min（chat.rs:17-19）、停止生成保留已收内容（chat.rs 测试）、错误分类九种（classify_table 测试）、令牌 401 自愈一次（relay/mod.rs）、模型/会话错误入库、异常退出后 streaming→stopped（db.rs 测试）、大量消息虚拟滚动（@tanstack/react-virtual，MessageList）、Markdown 不渲染原始 HTML（无 rehype-raw）、外链系统浏览器白名单（external_url 测试）、**代码块复制已存在**（Markdown.tsx CopyButton:22-48，含复制成功反馈）。
缺口（如实记录）：应用关闭时进行中聊天的收尾依赖既有取消路径；无全局 ErrorBoundary（React 渲染错误会白屏——低风险，列后续）；"网络恢复"后模型/余额不自动重拉（手动刷新/重进页面可用）。

## 8. 完成标准对照（任务 §8 用户旅程）

| 步骤 | 状态 |
|---|---|
| 1. 安装 | Task 05（NSIS/DMG 配置未做） |
| 2. 登录 | ✅（浏览器授权，E2E 取消链路已实测，完整链路待用户终端跑 e2e_setup.sh run） |
| 3. 选择模型 | ✅（顶栏选择器 + 设置页默认模型 + 空态引导） |
| 4. 聊天 | ✅（流式/停止/思考档位/代码块复制） |
| 5. 查看历史 | ✅（SQLite 会话管理） |
| 6. 修改主题 | ✅ 本任务（三模式 + 防闪白 + 跟随系统） |
| 7. 查看账户 | ✅ 本任务（设置页账户区 + 侧边栏余额） |
| 8. 导出诊断日志 | ✅ 本任务（打开日志目录；日志含轮转+脱敏+崩溃记录） |
| 9. 退出并重新登录 | ✅（登出清会话+设备令牌；设置页/侧边栏入口） |

## 9. 测试证据（真实执行）

| 命令 | 结果 |
|---|---|
| `pnpm build`（tsc + vite） | 通过（chunk>500kB 警告维持既有，见基线报告） |
| `cargo test --lib` | **35 passed / 0 failed / 6 ignored**（新增 log scrub ×2） |
| `cargo check --lib` | 无错误无警告 |

**更正（格式检查）**：本节初版曾声称"rustfmt --max-width=120 全部改动文件 0 diffs"——该验证无效：
稳定版 rustfmt **不支持 `--max-width` 命令行参数**（报 "Unrecognized option"，被脚本的 2>/dev/null 与 grep 掩盖）。
用唯一可靠方式（`--config-path` 配置文件）实测：仓库既有代码在 100/110/120/130 列下分别有 437/370/302/263 处
diff hunk，`use_small_heuristics="Off"` 亦无法归一（120 列仍 287 处）——**仓库从未按 rustfmt 归一化**。
决策：不做全仓库重排（任务原则"不因代码风格偏好而无意义重写"）；本任务新代码保持仓库既有手写风格；
CI 不设 cargo fmt 门禁（原因与后续选项见 WINDOWS_RELEASE_REPORT §2）。

## 10. 本任务文件清单

新增：`src/lib/theme.ts`、`src/lib/prefs.ts`、`src/components/ui/dialog.tsx`、`src/features/settings/SettingsPage.tsx`、`public/theme-init.js`、`src-tauri/src/log.rs`、`README.md`（重写）。
修改：`index.html`（防闪白脚本）、`src/main.tsx`（initTheme）、`src/App.tsx` 无改动、`src/features/chat/ChatView.tsx`（Enter 模式+空态引导）、`src/features/sidebar/Sidebar.tsx`（设置入口）、`src/features/auth/LoginPage.tsx`（欢迎语）、`src/lib/ipc.ts`（appInfo/relayReset/openLogDir）、`src-tauri/src/lib.rs`（log 模块+3 命令）、`src-tauri/src/commands.rs`（app_info/relay_reset/open_log_dir+埋点）、`src-tauri/src/auth/session.rs`（埋点）、`src-tauri/src/relay/mod.rs`（埋点）。

## 11. 遗留与后续

1. IME 平台级自动化（Playwright/CDP）与前端测试基建——建议随 Task 05 CI 建立。
2. "检查更新"为打开下载页；自动更新需 updater 插件 + 签名基建（与 Task 05 签名绑定）。
3. 日志"打包导出"（zip/另存对话框）为 v2 项；当前打开目录。
4. ErrorBoundary、网络恢复自动重拉——低风险后续项。
5. LICENSE 仍未定（S3，发行阻塞项，法务决策）。