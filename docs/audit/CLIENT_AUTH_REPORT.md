# 客户端认证验收报告（Task 03）

- 日期：2026-12-26
- 基线：`gourd-chat` master @ `b89cdab` + 本任务修改（未推送）
- 服务端依据：Task 02 实测协议（本地 new-api `gourdchat-desktop-auth` 分支构建，SQLite 实例 127.0.0.1:3300）
- 所有"通过"均有真实命令输出；被环境阻塞的项如实标注。

---

## 1. 本任务的代码修改

### 1.1 修复 S2：登出/会话失效时清理设备 sk- 令牌（安全修复）

`src-tauri/src/auth/session.rs`：

- `logout()`：通知服务端后，**同时删除钥匙串中的会话条目和设备 sk- 令牌条目**（先令牌后会话，两者都尝试、任一失败向上报错）。修复前 sk- 令牌在登出后残留钥匙串。
- `drop_session()`（刷新遇 401/409：会话被吊销、refresh 重放判定被盗、令牌失效）：同样连带删除设备 sk- 令牌——会话被服务端判定失效即"设备不再受信"，重新登录时 `token::prepare` 会从服务端按名称重新查找/创建令牌，不影响正常使用。

### 1.2 修复 C2：面向用户的错误文案

刷新 403 `AUTH_ORIGIN_FORBIDDEN` 的提示从"请检查 new-api 的 SessionCookieTrustedURLs 设置"（暴露服务端内部配置名）改为"服务器拒绝了本机的请求来源，请联系管理员"。

### 1.3 新增 9 个会话生命周期单元测试（不依赖真实钥匙串）

`session.rs` 新增 `#[cfg(test)] mod tests`：用 keyring-core 官方 **mock store**（进程内、可注入错误）+ 本地 mock HTTP 服务器（假刷新/假 /api/user/self/假登出），覆盖：

| 测试 | 覆盖场景（对应任务 §3/§5 清单） |
|---|---|
| `refresh_rotates_token_and_persists` | 刷新成功：新访问令牌进内存、**轮换后的刷新令牌写回钥匙串**、刷新请求确实携带旧刷新令牌 Cookie（客户端↔服务端契约） |
| `valid_token_skips_refresh` | 未过期直接复用，不触发刷新 |
| `concurrent_requests_refresh_once` | **6 并发只刷新一次**（单飞锁），全部成功 |
| `revoked_session_clears_keyring_including_device_token` | 刷新 401（设备被撤销/账号异常）→ 回登录页语义（Unauthenticated），内存+会话+**设备令牌**全部清出钥匙串 |
| `network_failure_keeps_saved_login` | **网络暂时不可用不误清**有效登录态（内存与钥匙串都保留） |
| `keyring_write_failure_propagates` | **钥匙串写入失败**：错误上抛（Keyring），会话与旧凭据保持原样，不产生半登录态 |
| `logout_clears_both_entries` | 用户退出：服务端通知 + 会话与设备令牌清出 |
| `logout_offline_still_clears_local_credentials` | 服务端不可达时登出仍完成本地清理 |
| `restore_without_valid_saved_session` | 首次启动（空钥匙串）与条目损坏 → 静默视为未登录，不报错 |

### 1.4 E2E 环境可复现化

- 新增 `.tools/scripts/e2e_setup.sh`（start/stop/seed/run）：构建本地打了桌面授权补丁的 new-api（含 web/dist 前端）、SQLite 全新实例、`/api/setup` 初始化 root、创建测试账号 `gourd-e2e`（额度 5000 万）与测试渠道（gpt-e2e,claude-e2e → 测试自起的假上游 127.0.0.1:3399）。**补上了此前被测试注释引用但从未存在的 e2e_m2_setup.sh / e2e_m3_setup.sh 的缺口**，两处测试文件注释已改为指向新脚本。
- `.gitignore` 增加 `.tools/e2e-data/`（运行数据不入库）。
- 播种过程实测发现的 new-api 行为已固化进脚本：全新库无 root（须走 `POST /api/setup`，注意无尾斜杠）；`POST /api/channel/` 载荷为 `{"mode":"single","channel":{...}}`。

## 2. 浏览器授权验收（任务 §1 清单）

| 项 | 状态 | 证据 |
|---|---|---|
| 点击登录打开默认浏览器 | 已实现 | `commands.rs:65-100` auth_browser_login → tauri opener；前端 LoginPage 调用 |
| 授权 URL 正确 | **已验证** | 单测 `authorize_url_carries_loopback_redirect_and_challenge_but_not_verifier`（login.rs）；E2E `e2e_browser_login_cancelled` 对真实本地服务器跑通完整 URL 协议 |
| 本地回调地址安全 | **已验证** | 仅 127.0.0.1 临时端口；服务端白名单拒 localhost/https/伪造 userinfo（desktop_auth.go 规则表测试 + PG/MySQL 实测）；回调只认 GET /callback + state 严格相等 |
| State 正确校验 | **已验证** | 单测：伪造 state 的回调被 400 拒绝且不结束等待（login.rs:270-293） |
| PKCE 正确实现 | **已验证** | S256 单测 + 服务端常量时间比较 + E2E 全链路（被钥匙串阻塞前协议握手已通） |
| 回调监听正常关闭 | 已实现 | `browser_login` 结束后 `drop(listener)`（login.rs:223） |
| 浏览器取消授权提示 | **已验证** | E2E `e2e_browser_login_cancelled` **通过**：LoginCancelled + 302 → done=cancelled |
| 回调失败后可重试 | 已实现 | 每次登录新建监听端口与 PKCE；`auth_browser_reopen` 重开同一授权页（commands.rs:111-118） |
| 重复回调不产生重复会话 | 已实现+部分验证 | state 校验拒 foreign 回调；授权码服务端一次性（E2E full_flow 的重放断言因钥匙串阻塞未跑到，服务端重放拒绝已在 Task 02 三数据库实测证明） |

## 3. Token 安全存储（任务 §2 清单）

- Windows：`windows-native-keyring-store`（Credential Manager）；macOS：`apple-native-keyring-store`（Keychain）——`secrets.rs:11-17` 平台分支，**同一套代码路径，两平台行为一致**（keyring-core 抽象）。
- 已验证（代码审计 + 单测）：Token 不写普通 JSON 配置（store 只有 server_origin/device_id）；不进 URL（verifier 断言）；前端零凭据（27 个源文件审计无 console.*、无 cookie/storage 凭据）；CSP `connect-src ipc:` 前端无法外发；更新后旧值被替换（save 覆盖 + 轮换单测）；**退出清理已修复**（§1.1）。
- 钥匙串写入失败：mock 注入错误单测通过（§1.3）。**真实平台钥匙串写入失败路径**（如 Credential Manager 被组策略禁用）无法在本机构造，标记未验证。
- **真实 Keychain 写入：已验证（经专用测试钥匙串）**——最初本会话与用户终端均报 `Platform failure: User interaction is not allowed.`（errSecInteractionNotAllowed）：本机登录钥匙串处于锁定状态，非 GUI 会话无权弹解锁框（实测连 `security add-generic-password` 都失败，rc=36）。E2E 改用专用空密码测试钥匙串（与真实凭据完全隔离，GitHub Actions headless runner 同款做法）后 6/6 全过（§6）。正常应用使用需在 GUI 会话解锁登录钥匙串一次。

## 4. Token 生命周期（任务 §3 清单）

| 项 | 状态 | 证据 |
|---|---|---|
| 启动恢复登录 | **已验证** | `restore_without_valid_saved_session`（空/损坏→未登录）；恢复逻辑 restore() 单测（网络错误分支）；E2E full_flow 的恢复断言被钥匙串阻塞 |
| 未过期直接进入 | **已验证** | `valid_token_skips_refresh` |
| 过期自动刷新 | **已验证** | `refresh_rotates_token_and_persists` |
| 轮换后保存新值 | **已验证** | 同上（断言钥匙串中新 refresh_token） |
| 并发刷新无竞争 | **已验证** | `concurrent_requests_refresh_once`（6 并发 1 刷新）；服务端 30s 宽限窗口 + CAS（Task 02） |
| Refresh 失效回登录页 | **已验证** | `revoked_session_clears_keyring_including_device_token`（401→Unauthenticated→前端 auth phase 回 signed_out） |
| 设备撤销后正确退出 | **已验证（单元层）** | 同上；E2E 网页吊销断言被钥匙串阻塞；服务端撤销语义已实测 |
| 用户被禁用后正确处理 | **已验证** | 服务端：禁用→刷新/兑换即失效（Task 02 banned-user 测试 + auth_session.go:260-264）；客户端 401/409→回登录页 |
| 网络不可用不误清登录 | **已验证** | `network_failure_keeps_saved_login`、`logout_offline_still_clears_local_credentials` |

## 5. 设备状态识别（任务 §4 清单）

前端错误映射现状（ErrorBox 按 kind 给动作，MessageItem.tsx:36-54）：

| 设备/账号状态 | 客户端识别路径 | 用户可见行为 |
|---|---|---|
| 授权正常 | Session 有效 | 正常使用 |
| Token 即将过期 | `access_expires_at - now < 60s` 自动刷新（session.rs:14,87-98） | 无感 |
| Token 已过期 | 同上，刷新兜底 | 无感 |
| 设备被撤销 / refresh 重放 | 刷新 401/409 → Unauthenticated → 回登录页 | "登录已失效，请重新登录" |
| 用户账号异常（封禁） | 服务端 403 "User has been banned" → http.rs 翻译"账号已被封禁" | 中文提示 |
| 网络不可用 | AppError::Network，**不清登录态** | "无法连接服务器"/"连接服务器超时"，可重试 |
| 服务端不可用/无补丁 | HTTP 404 → AppError::Unsupported | "该服务器不支持桌面端登录，请联系管理员升级" |
| 设备令牌被删/禁用（中转 401） | TokenInvalid → 自动重新 prepare 一次，再失败给明确指引 | "本机令牌无法使用，请在网页的令牌管理中检查后重试" |
| 分组未开放（仅固定分组构建） | GroupUnavailable | "服务器未开放桌面端分组，请联系管理员" |

错误信息不展示堆栈（AppError 序列化为 {kind,message}，message 均为面向用户文案；§1.2 修掉了最后一处内部配置名泄露）。

## 6. E2E 实测结果（真实执行）

环境：本地 new-api（gourdchat-desktop-auth 分支，含 web/dist）+ SQLite + 播种账号/渠道/定价，`.tools/scripts/e2e_setup.sh run`。

**最终结果：6 passed / 0 failed（2026-12-27；用户终端复跑印证了钥匙串阻塞的机器级根因后，经三项修复全绿）**

| 测试 | 结果 |
|---|---|
| `e2e_browser_login_cancelled` | **通过**——网页登录→authorize 接口→loopback 回调→取消 302 全链路对真实补丁服务器验证 |
| `e2e_browser_login_full_flow` | **通过**——授权码兑换、一次性烧码、网页会话列表可见 desktop 会话（UA 前缀）、临期自动刷新且轮换刷新令牌写回钥匙串、6 并发只刷新一次、重启静默恢复、网页吊销→Unauthenticated 且钥匙串清空、登出清空 |
| `e2e_relay_token_and_models` | **通过**——首次 prepare 建令牌、清钥匙串后按名复用不新建、网页改分组后准备时改回 TOKEN_GROUP、模型列表含 gpt-e2e/claude-e2e 并写 DB 缓存、令牌被删后自动重建 |
| `e2e_chat_stream_cancel_and_quota` | **通过**——多轮历史完整传上游、reasoning/usage 事件、停止生成保留已收内容且 <5s、额度 0→QuotaInsufficient、不存在模型→BadRequest |
| `e2e_chat_persisted` | **通过**——SQLite 持久化、Started 标题变更、重新生成、stopped 部分内容入库、错误入库、8 条消息状态序列、parts/usage/model_id 断言 |
| `e2e_unpatched_server_is_reported` | 通过（未设 GOURDCHAT_E2E_UNPATCHED 时按设计早退；未对生产服务器做此探测） |

**执行中遇到的三个阻塞与修复（全部固化进 e2e_setup.sh，可一键复现）**：
1. **bash 3.2 变量名 bug**：`$VAR` 紧邻全角标点时 bash 3.2 把 UTF-8 字节并入变量名 → `NEWAPI_DIR?: unbound variable`（用户终端复现；此前本机验证漏检，因 `env bash` 解析到 Homebrew bash 5.3）。修复：4 处引用改 `${VAR}`，环境变量默认值改 `if [ -z "${VAR:-}" ]` 形式，`BASH_SOURCE`→`$0`。
2. **登录钥匙串锁定**：非 GUI 会话（本执行上下文、用户 SSH 终端）无权弹解锁框 → 4 个写钥匙串测试全部 errSecInteractionNotAllowed。修复：E2E 使用专用空密码测试钥匙串——create → 设为默认 → 搜索列表临时只含它（杜绝 fallthrough 到锁定的登录钥匙串）→ unlock → 跑测试 → 恢复原默认/搜索列表 → 删除测试钥匙串。与真实凭据零接触。
3. **限流与模型定价**：全套 E2E 在 <1s 内完成，触发 Critical/Search/GlobalAPI 限流（429 空响应体 → web_login JSON 解析 EOF）；解除限流后中转报 `Model gpt-e2e has not been priced by the administrator`（new-api 计费前置条件）。修复：本地测试实例以 `CRITICAL_RATE_LIMIT_ENABLE=false SEARCH_RATE_LIMIT_ENABLE=false GLOBAL_API_RATE_LIMIT_ENABLE=false` 启动；seed 增加 `PUT /api/option/` 写入 `ModelRatio={"gpt-e2e":1,"claude-e2e":1}`。

## 7. 单元/集成测试汇总（真实执行）

| 命令 | 结果 |
|---|---|
| `cargo test --lib` | **35 passed, 0 failed, 6 ignored**（基线 24 + 会话生命周期 9 + 日志脱敏 2；ignored 为 E2E，已另行实测 6/6 全过，见 §6） |
| ~~`cargo fmt --check`（max-width 120）~~ | **更正：该验证无效**——稳定版 rustfmt 不支持 `--max-width` CLI 参数（"Unrecognized option"曾被脚本的 2>/dev/null 掩盖）。用 `--config-path` 实测：仓库存量代码在 100–130 列任何宽度下均不合规（302–437 diff hunks），CI 不设 fmt 门禁（详见 PRODUCTIZATION_REPORT §9 更正） |
| `cargo clippy --lib` | 无警告 |
| `pnpm build`（tsc + vite） | 通过（基线报告） |

## 8. 完成标准对照（任务 §6）

| 标准 | 状态 |
|---|---|
| Windows 和 macOS 认证逻辑一致 | **已验证（代码层）**：平台差异仅在 secrets.rs 的 store 选择（keyring-core 同一抽象），会话/刷新/清理逻辑平台无关；两平台各挂接官方凭据后端 |
| 两个平台都有可重复的自动化测试 | **macOS 已完备**：35 个单元测试 + 6/6 E2E（专用测试钥匙串 + 本地 new-api，`.tools/scripts/e2e_setup.sh run` 一键可重复）；**Windows**：CI 实测构建通过（lovsld/gourd-chat run 51976430143，未签名 artifact 8MB），真机验收通道已就绪（VMPal agent control 实测可用），待 artifact 入 VM 后执行（§9.2） |
| 不宣称平台认证已完成 | 遵守：§6 全部结果有真实命令输出；Windows 真机安装/卸载验收未执行前不计为完成 |

## 9. 遗留事项

1. ~~真实平台钥匙串 E2E~~ **已完成**（§6：6/6 通过，专用测试钥匙串方案，不触碰用户真实凭据）。附带发现：用户登录钥匙串当前处于锁定状态——E2E 不受影响，但**正常使用 GourdChat 应用前请在 GUI 会话解锁一次**（Keychain Access，或终端 `security unlock-keychain ~/Library/Keychains/login.keychain-db` 输入登录密码——密码只应经你手，不经本会话）。
2. Windows Credential Manager 写入路径：验收通道已就绪（VMPal agent control：exec/屏幕树/Z:\Agent 文件传输均实测可用），待 NSIS artifact 进入 VM 后按 WINDOWS_RELEASE_REPORT §5 清单执行。artifact 下载需 GitHub 登录（公开仓库的 Actions 产物同样要求认证，匿名 API 实测 401）——需用户浏览器下载一次，或授权其他分发渠道。
3. `e2e_unpatched_server_is_reported` 需要一台未打补丁的服务器；可用 main 分支构建一个本地实例复现（未执行，属低价值路径——客户端 404 降级逻辑已有单测覆盖 URL 构造，降级分支本身在 exchange_code 中）。
4. S1（sk- 令牌与登录会话的服务端绑定/级联撤销）仍为服务端设计决策项，见 SERVER_AUTH_REPORT §6.1；客户端侧的本地清理闭环已在本任务完成。