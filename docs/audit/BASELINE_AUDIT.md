# GourdChat 仓库基线审计报告（Task 01）

- 审计日期：2026-12-26（本地时间）
- 审计方式：实际读取两仓库源码、实际执行构建与测试、对线上接口做无副作用探测。所有结论附代码路径或测试/接口证据。
- 状态标记约定：每条结论标注 **已实现/已验证/部分完成/未完成/被外部条件阻塞**。

---

## 1. 两个仓库的真实版本状态

### 1.1 客户端 `mems-code/gourd-chat`（本地 `/Users/lovsld/Documents/gourd-chat`）

| 项 | 值 | 证据 |
|---|---|---|
| 当前分支 | `master`，与 `origin/master` 一致 | `git status`：working tree clean, up to date |
| HEAD | `e9452f1`（设计文档：更正 CLIProxyAPI 订阅账号渠道不支持 Chat Completions 的说法） | `git log` |
| 远程分支 | 仅 `master`（19 个分支的 ls-remote 输出属于 new-api；gourd-chat 远程只有 master） | `git ls-remote origin` |
| 远程 tag | **无任何 tag，无 GitHub Release** | `git ls-remote --tags origin` 输出为空 |
| 工作区 | 干净，无未提交修改、无未跟踪文件 | `git status --short` 为空 |
| 版本号 | `0.1.0`（package.json / tauri.conf.json / Cargo.toml 三处一致） | 各清单文件 |
| 最近 30 条提交 | M0 初始化 → 徽标/图标 → M1 认证 → M1b 浏览器授权(PKCE) → M2 设备令牌+模型 → M3 聊天核心 → M4 会话管理+SQLite → M5 计划 → Claude 思考档位 → 登录页品牌调整 → 设备令牌跟随用户分组 | `git log --oneline -30` |
| GitHub Actions | **不存在**（无 `.github/` 目录） | `ls .github/workflows` 失败 |
| LICENSE | **不存在** | 仓库根目录列表 |
| README | **仍是 Tauri 模板**（378 字节，"Tauri + React + Typescript"） | `README.md:1-7` |
| 前端依赖 | React 19.1、Tauri 2、zustand 5、tailwind 4、vite 8、TS 6.0、shiki 4、react-markdown 10；**无任何前端测试框架**（无 vitest/playwright） | `package.json` |
| Rust 依赖 | tauri 2、reqwest 0.13(rustls)、tokio 1.55、rusqlite 0.44(bundled)、keyring-core 1.1 + windows-native-keyring-store 1.1 + apple-native-keyring-store 1.0、eventsource-stream、sha2、uuid v7；release profile `panic="abort"` | `src-tauri/Cargo.toml` |
| Tauri 配置 | productName=`葫芦娃`、mainBinaryName=`gourd-chat`、identifier=`com.gourdchat.app`、CSP 已配置、bundle.targets=`"all"`、**无 NSIS/macOS 签名/安装器配置** | `src-tauri/tauri.conf.json:3-4,10,29-39` |

**品牌决策冲突（需用户确认）**：任务文档要求 Product Name 统一为 "GourdChat"，但仓库最近提交 `f53ae1c`（"显示名改回葫芦娃"）与 `2253625`（登录页葫芦藤背景，与 new-api gourd-brand 同套）表明显示名已有意定为"葫芦娃"，线上服务端 system_name 也是"葫芦娃"。本报告按现状（葫芦娃 = 显示名，gourd-chat/GourdChat = 包名与二进制名）记录，Task 04 执行前需要用户裁决。

### 1.2 服务端 `mems-code/new-api`（本地新克隆 `/Users/lovsld/Documents/new-api`）

| 项 | 值 | 证据 |
|---|---|---|
| 默认分支 | **`main`**（任务文档写的 master 不存在于该仓库） | `git ls-remote` HEAD → refs/heads/main |
| 桌面授权开发分支 | `gourdchat-desktop-auth` @ `651ef6170`，存在且已克隆 | `git ls-remote`、本地 checkout |
| 分支拓扑 | `gourdchat-desktop-auth` 领先 `origin/main` 4 个提交（即全部桌面授权工作），落后 41 个提交；**`gourd-brand` 完全包含 desktop-auth 且领先其 7 个提交**（品牌化：葫芦藤登录页背景、Gourd 绿主题、logo、GHCR 镜像工作流、release-tag 工作流） | `git rev-list --count` 双向 |
| 线上部署版本 | `v1.0.0-rc.52-gourd.3` = tag 指向 `5e43294c2` = **gourd-brand 的 HEAD** | `/api/status` 返回 version 字段；`git log -1 v1.0.0-rc.52-gourd.3` |
| 桌面授权相关提交 | `ed666cf3b` feat(auth) 后端两接口；`2ccb6ce25` feat(web) /desktop/authorize 页面；`ea2e4f609` fix(web) done=1 保留；`651ef6170` test(auth) 三数据库测试 | `git show --stat` |
| 工作区 | 干净（新克隆） | `git status --short` 为空 |
| 仓库规范 | 存在 `AGENTS.md`/`CLAUDE.md`：认证改动强制 OWASP ASVS、三数据库（SQLite/MySQL≥5.7.8/PG≥9.6）真实验证实测、JSON 必须走 `common.*` 包装、测试用 testify、前端 bun+i18n 七语言、new-api/QuantumNous 品牌信息受保护不得移除 | `AGENTS.md` 全文已读 |

**结论**：任务文档"开发分支存在≠线上已部署"的担忧已被实测推翻——**线上 ai.gourd.me 部署的就是包含桌面授权的 gourd-brand 构建**（见第 5 节）。desktop-auth 分支本身落后 gourd-brand 7 个品牌提交，Task 02 开发基于 desktop-auth 时需要决定合并策略（见第 11 节）。

---

## 1.3 客户端认证代码审计（Rust 层，全部实读）

架构：浏览器 PKCE 授权 → 一次性授权码 → 换取**独立桌面登录会话**（access_token 内存 + refresh_token 钥匙串）→ 用会话访问令牌通过普通 `/api/token/` 接口创建/复用**设备 sk- 令牌**（钥匙串）→ sk- 令牌直连 `/v1/*` 中转。**注意：`/api/user/desktop/token` 是会话兑换接口，不是设备 sk- 令牌接口；设备 sk- 令牌就是 new-api 普通 API Key（命名 `GourdChat-<8位hex>`，默认跟随用户分组，`src-tauri/src/relay/token.rs:14-17,26-30`）。**

### 已实现且验证正确的安全点

| 项 | 结论 | 证据 |
|---|---|---|
| PKCE | verifier 32 随机字节→43 字符 base64url，challenge=S256，verifier 只留进程内、从不进 URL | `auth/login.rs:57-70`；测试 `login.rs:248-266` |
| state | 16 随机字节，回调严格相等校验，不符→400 且不结束等待 | `login.rs:67,127-130`；测试 `login.rs:270-293`（伪造 state 被拒） |
| 回调监听 | 仅绑定 `127.0.0.1:0` 临时端口，只处理 `GET /callback`，其余 404；读头超时 10s、上限 8KB；登录结束 drop(listener) | `login.rs:207-228,99-145` |
| 取消/超时 | 5 分钟超时、oneshot 取消、网页取消（error=access_denied）→ 302 到授权页 done=cancelled | `login.rs:21,131-134,218-222`；测试 `login.rs:295-307` |
| Token 存储 | access_token 仅内存（`auth/mod.rs:43-52`）；refresh_token+sid+user_id 与设备 sk- 存系统钥匙串（Windows=Credential Manager，macOS=Keychain，经 keyring-core 平台 store），按 origin+user_id 分条目 | `secrets.rs:8-51,53-87`；`lib.rs:15-17` |
| Token 不进配置文件 | tauri-plugin-store 的 settings.json 只存 server_origin 和 device_id，无凭据 | `config.rs:7-9,48-59` |
| 前端零凭据 | IPC 返回类型无 token 字段；前端无 console.*、无 cookie/sessionStorage；localStorage 仅 lastModel/efforts 两个非敏感键 | `commands.rs:1` 注释、`src/lib/ipc.ts:33-41,104-147`、前端审计（27 个源文件全读） |
| 刷新并发 | 客户端 refresh_lock 单飞 + 双重检查；服务端 CAS 轮换 + 宽限窗口 + 竞态幂等（见 2.2） | `auth/session.rs:87-114`；`model/user_session.go:473-564` |
| 刷新失效处理 | 401/409 → 清钥匙串+回登录页；网络错误**不清**登录态；403 AUTH_ORIGIN_FORBIDDEN 给管理提示 | `auth/session.rs:55-67,74-84` |
| 启动恢复 | auth_restore → 静默刷新；无会话返回 None | `auth/session.rs:74-84`；`commands.rs:120-126` |
| 401 自愈 | api_request 401 → 强制刷新重试一次；中转 401 → 丢本地 sk- 重新 prepare（一次） | `auth/session.rs:124-147`；`relay/mod.rs:20-38,53-72` |
| 日志泄露 | Rust 侧唯一 stderr 输出为"保存回答失败"（不含凭据）；无日志系统（缺口见第 7 节） | `relay/mod.rs:146` |
| 本地数据隔离 | SQLite 全部按 (server_origin, user_id) 过滤；跨账号读写全部拒绝 | `db.rs:90-121,237-245`；测试 `db.rs:547-563` |
| 外链安全 | open_external 只收 http(s)、拒 userinfo；open_web 只收站内路径 | `commands.rs:159-167,281-297`；测试 `commands.rs:299-311` |
| 服务器地址规范 | 仅 https（http 限 localhost）；拒 URL 内嵌凭据 | `config.rs:16-31`；测试 `config.rs:71-85` |

### 发现的问题（客户端侧）

- **C1（中）登出不清理设备 sk- 令牌**：`session::logout` 只删 refresh 会话条目，钥匙串中的 `gourdchat/<origin>/sk/<user_id>` 保留（`auth/session.rs:150-164` 对照 `secrets.rs:82-87` 的 delete_relay_key 无调用方）。任务要求"用户退出时安全清理本地凭据"未完全满足。服务端 sk- 令牌 likewise 仍有效（见 S1）。
- **C2（低）错误信息内部细节外泄**：刷新 403 提示暴露服务端配置名 `SessionCookieTrustedURLs`（`auth/session.rs:61-65`）；"无法打开浏览器：{e}" 直接拼接底层错误（`commands.rs:75,117`）。对普通用户不友好。
- **C3（低）无日志/崩溃记录**：`panic="abort"`（Cargo.toml release profile）且无 tauri-plugin-log，崩溃无痕迹（M5 计划 2.8 自己也承认）。
- **C4（信息）E2E 全部 `#[ignore]`** 且依赖真实补丁服务器 + 测试账号（环境变量 GOURDCHAT_E2E_SERVER/USER/PASS）+ 真实钥匙串；其引用的 `.tools/scripts/e2e_m2_setup.sh`、`e2e_m3_setup.sh` **在仓库中不存在**，环境搭建不可复现。relay e2e 中硬编码默认 root 密码 `E2e-Root-2026!`（仅测试代码，`relay/e2e_tests.rs:90`）。
- **C5（信息）IME 处理已正确实现**：组合输入三重防护 `composing || isComposing || keyCode===229`（`src/features/chat/ChatView.tsx:148-156`、`src/features/sidebar/Sidebar.tsx:60-61`），但无自动化测试（仓库无前端测试基建）。

---

## 2. 服务端已实现功能（gourdchat-desktop-auth 分支，全部实读）

### 2.1 桌面授权协议（`controller/desktop_auth.go`，200 行）

- `POST /api/user/desktop/authorize`（`router/api-router.go:100`，selfRoute 认证组内 + CriticalRateLimit + DisableCache）：仅浏览器 dashboard 会话可调用，**PAT（pat: 前缀）会话被拒**（`desktop_auth.go:84-88`，测试 :249-253）。校验 redirect_uri（仅 `http://127.0.0.1:1024-65535/callback`，拒绝 localhost/https/尾斜杠/query/ userinfo 伪造——`desktop_auth.go:44-48,70-79`，测试表 :127-144）、code_challenge_method 必须 S256、challenge 43 字符 base64url。device_name 清洗控制字符、截 64 runes。生成 2 分钟 TTL 一次性授权码（`desktopAuthorizeTTL`，:33），payload 绑定 auth_version + challenge + redirect_uri + device_name（:63-68,113-129）。响应 no-store（:135）。
- `POST /api/user/desktop/token`（`router/api-router.go:88`，匿名组 + CriticalRateLimit + anonymousRequestBodyLimit）：格式校验后**先消费再验证**——错误的 verifier/redirect 也烧掉授权码，防暴力猜测（:155-164 注释与实现）；S256 常量时间比较（:170-175）；redirect_uri 与 payload 全等（:172）；以 payload 中的 auth_version 创建 `desktop` 登录会话（`service.CreateLoginSessionAtAuthVersion`，:184）；用户获取失败则回滚已建会话（:193-198）；**所有失败返回同一泛化消息**，不泄露拒绝原因（:139-141 注释）。会话 UA 记录 `GourdChat Desktop (<设备名>); <客户端UA>`（:177-183）。
- 授权码基础设施 `model/auth_flow.go`：32 随机字节 token，**只存 HMAC(token)**（token_hash uniqueIndex，:47-59,145-147）；`ConsumeAuthFlowWithAction` 事务内先条件 UPDATE 抢占（`consumed_at IS NULL AND expires_at > now`）再读取，RowsAffected 判定并发唯一成功者，注释明确为 SQLite 延迟事务升级问题设计（:246-288）；过期/已消费/无效三态区分；24h 清理保留（:307-311）。
- 路由豁免登记：desktop/token 加入 access-token 豁免清单（`router/access_token_scope_test.go`），desktop/authorize 登记为会话规则（`middleware/access_token_routes.go:65`）——**有专门测试防路由清单漂移**。

### 2.2 会话/刷新/撤销基础设施（new-api 既有，桌面授权复用）

- 刷新 `service.RefreshLoginSession`（`service/auth_session.go:234-294`）：token 格式 `sid.secret`；会话缓存+DB 双检；**用户被禁用或 auth_version 变化 → 立即吊销会话**（:260-264，reason=user_security_changed）；轮换带 `RefreshReplayWindow` 宽限；并发竞态（同 nextSecret）幂等返回成功（:268-275）；**宽限期外重放旧 refresh token → 判定令牌族被盗，deny fence + 吊销整个会话**（`model/user_session.go:534-561`，reason=refresh_reuse）。
- 会话管理 API 已存在：`GET /api/user/sessions`（设备列表，含 login_method/IP/UA/时间，`service/auth_session.go:313-323,423-434`）、`DELETE /api/user/sessions/:sid`（撤销单设备）、`POST /api/user/sessions/revoke-others`。客户端 E2E 已验证网页吊销 → 客户端收到 Unauthenticated 且钥匙串清空（`auth/e2e_tests.rs:177-188`）。
- `POST /api/user/auth/refresh`、`/api/user/auth/logout` 均挂 SessionCookieOriginGuard + CriticalRateLimit（`router/api-router.go:77-78`），与客户端调用方式（Cookie + X-Auth-Session + Origin 头）匹配（`auth/session.rs:47-52`）。

### 2.3 网页授权页（`web/src/features/desktop-authorize/`）

TanStack Router 路由 `/desktop/authorize`（`web/src/routes/desktop/authorize.tsx`）；前端先按与服务端相同规则校验参数再调接口（`lib/request.ts:36-70`）；确认后 POST authorize 接口拿 code，302 回 loopback（带 state）；取消→ error=access_denied；done=1/done=cancelled 结果屏（`index.tsx:91-104`）；i18n 七语言词条已加（`2ccb6ce25` stat）；页面有单测（`__tests__/confirm.test.tsx`、`request.test.ts`，共 225 行）。**web 测试未在本机运行**（需 bun，见第 6 节）。

### 2.4 服务端结论

任务文档设想的"独立设备授权生命周期"**部分成立**：桌面**登录会话**是独立的（login_method=desktop、可单独查看/撤销、auth_version 绑定、禁用即失效）；但**设备 sk- 令牌不是独立生命周期**——它是通过普通 `/api/token/` 创建的用户 API Key，与服务端会话无绑定字段：撤销桌面会话**不会**失效 sk- 令牌，sk- 令牌只能在网页令牌管理或用户自助接口中删除。这是当前架构的既定设计（客户端提交 98ae57b"设备令牌改为跟随用户分组"），Task 02 需要决策是否补绑定（见第 11 节）。

---

## 3. 数据库迁移情况

### 3.1 客户端（本地 SQLite）

- 迁移机制：`PRAGMA user_version` 版本号 + 顺序执行 `migrations/0001_models.sql`、`0002_conversations.sql`，每个迁移独立事务，版本跳过保证重复执行安全（`src-tauri/src/db.rs:14-17,41-50`）。WAL 模式、外键开启（:67-68）。启动时把上次异常退出遗留的 `streaming` 消息置为 `stopped`（:71）。
- 表结构：models（复合主键 server_origin+user_id+id）、conversations（软删除 deleted_at、属主索引 idx_conv_owner）、messages（软删除、conversation 外键、idx_msg_conv）。**所有表按 (server_origin, user_id) 隔离**，账号隔离有测试（`db.rs:547-563`）。
- 客户端只用 SQLite，MySQL/PG 不适用。迁移幂等/异常退出恢复有测试（`db.rs:604-620`）。**已验证**（待 cargo 环境恢复后复跑确认）。

### 3.2 服务端

- **桌面授权未新增任何表/迁移**：复用既有 `auth_flows`（token_hash char(64) uniqueIndex、purpose+expires_at 复合索引、consumed_at 索引，`model/auth_flow.go:47-59`）与 `user_sessions`。GORM AutoMigrate 负责三数据库建表（上游既有机制，仓库有 `model/token_migration_test.go`、`model/user_session_migration_test.go` 等迁移测试）。
- **MySQL/PostgreSQL 实测：被外部条件阻塞**——桌面授权测试通过 `TEST_MYSQL_DSN`/`TEST_POSTGRES_DSN` 支持三数据库（`controller/desktop_auth_test.go:44,48-50`），本轮 SQLite 全过、MySQL/PG SKIP（未设 DSN）；本机 Docker（OrbStack）守护进程套接字 EOF 不可用，且磁盘仅剩 ~2Gi 无法拉取 mysql 镜像。**未验证 ≠ 不兼容**：auth_flows/user_sessions 均为上游 main 已在三数据库运行的表结构，桌面授权只新增了 purpose 枚举值（字符串列，无方言差异）。可复现命令见第 11 节 Task 02。
- 客户端 SQLite 迁移测试数据库版本：rusqlite 0.44 bundled（SQLite ~3.5x）。

---

## 4. 线上接口检查结果（https://ai.gourd.me，2026-12-26 20:14–20:35 本地时间）

全部为无副作用探测：GET 直接请求；POST 仅发空 JSON `{}`——已先读源码确认 `DesktopToken` 对空 code 在**任何数据库写入之前**即返回错误（`controller/desktop_auth.go:144-153`），`DesktopAuthorize` 无会话时在中间件层 401（`router/api-router.go:100` selfRoute 认证组）。未使用真实账号、未创建任何 Token。

| 接口 | 方法 | 状态 | 响应 | 判读 |
|---|---|---|---|---|
| `/api/status` | GET | 200 | JSON，version=`v1.0.0-rc.52-gourd.3`，system_name=`葫芦娃` | 服务在线，gourd 品牌构建 |
| `/desktop/authorize` | GET | 200 | SPA shell HTML（title "New API"） | SPA 任意路径回退 index.html，**不能据此判断页面是否存在** |
| `/api/user/desktop/token` | GET | 404 | `{"error":{"message":"Invalid URL (GET /api/user/desktop/token)"}}` | Gin 对"路径存在但方法未注册"默认也回 404 NoRoute，**GET 404 不能证明接口未部署** |
| `/api/user/desktop/token` | POST `{}` | **200**（业务 success=false） | `{"message":"Authorization code is invalid or expired","message_key":...}` | **与源码 desktopInvalidCodeKey 完全一致 → 接口已部署且校验逻辑生效** |
| `/api/user/desktop/authorize` | POST `{}` | **401** | `{"code":"AUTH_UNAUTHORIZED","message":"Unauthorized, invalid access token"}` | **路由已部署**，无会话被拒（未注册路径会回 404 Invalid URL） |
| `/api/token/` | GET | 401 | JSON | 存在，需认证（符合预期） |
| `/v1/models` | GET | 401 | JSON | 存在，需认证（符合预期） |
| `/api/user/self` | GET | 401 | JSON | 存在，需认证（符合预期） |

**结论（推翻历史疑虑）**：M5 计划文档记载"2026-12-24 实测 desktop/token 404 未部署"（`docs/M5计划.md:19`）已过时——**今日实测桌面授权两个接口均已在线上部署**，线上版本即 gourd-brand HEAD（tag v1.0.0-rc.52-gourd.3，包含全部 4 个桌面授权提交）。历史 404 的根因就是用 GET 探测了 POST-only 路由。客户端对 404 的"服务器不支持桌面端登录"降级提示（`auth/login.rs:179-185,193-195`）在线上不会触发。

---

## 5. 自动化测试结果（全部真实执行）

| 测试 | 命令 | 结果 | 说明 |
|---|---|---|---|
| 前端依赖安装 | `pnpm install --frozen-lockfile` | **通过** | lockfile 一致 |
| 前端构建（含 tsc 类型检查） | `pnpm build`（= `tsc && vite build`） | **通过** | ✓ built in 521ms；警告：主 chunk >500kB（性能优化项，非阻塞） |
| 服务端桌面授权单测 | `go test ./controller/ -run Desktop -count=1 -v`（go1.27.5） | **SQLite 子测试全部通过**；MySQL/PG 子测试 SKIP（未设 DSN，按设计跳过）→ **Task 02 期间已补 MySQL 8.0 + PostgreSQL 17 容器全矩阵实测，7 测试函数 × 3 数据库全 PASS**（见 SERVER_AUTH_REPORT.md §4） | 审计时 5 个测试函数：redirect URI 规则表、一次性兑换+重放拒绝、PKCE/redirect 不匹配烧码、过期+auth_version 提升拒绝、非法请求+PAT/匿名拒绝。fixture 缺 audit_logs 表的噪音已在 Task 02 修复 |
| 客户端 Rust 单测 | `cargo test --lib`（cargo 1.100.1） | **通过：24 passed, 0 failed, 6 ignored** | 首次运行因磁盘 ENOSPC 编译失败（aws-lc-sys）；清理构建缓存并待磁盘空间恢复（~19Gi 可用）后复跑全量通过。6 个 ignored 为按设计 `#[ignore]` 的 E2E（需真实服务器凭据，未运行、不计为通过） |
| 客户端/服务端 E2E | `cargo test e2e -- --ignored` | **未运行** | 全部 `#[ignore]`；需要 GOURDCHAT_E2E_SERVER/USER/PASS 指向真实补丁服务器与测试账号（外部条件），且依赖的 `.tools/scripts/e2e_m*.sh` 搭建脚本缺失；同时被 cargo 磁盘问题阻塞 |
| 服务端 web 单测 | `cd web && bun install && bun run test src/features/desktop-authorize`（vitest 5.0.4） | **通过：2 文件 20 测试全过**（Task 02 期间补跑） | 覆盖授权确认流程与请求参数解析/回调 URL 构造 |

**未运行/被阻塞的测试一律不计为通过。**

---

## 6. 已知安全问题汇总

| # | 严重度 | 问题 | 证据 | 归属 |
|---|---|---|---|---|
| S1 | 中 | 设备 sk- 令牌与登录会话无绑定：撤销桌面会话/登出后 sk- 令牌在服务端仍有效，直到手动删除或过期。"撤销设备"语义只覆盖登录会话，不覆盖中转令牌 | `relay/token.rs:76-106`（走普通 /api/token/）；`service/auth_session.go` 无 token 关联字段 | 服务端设计+客户端 |
| S2 | 中 | 客户端登出不清理钥匙串中的 sk- 令牌（C1） | `auth/session.rs:150-164` | 客户端 |
| S3 | 中 | 客户端仓库无 LICENSE；new-api 为 AGPL-3.0（web 源码头），客户端依赖 MIT/Apache 混合。商业发行的许可合规未审查 | 仓库根无 LICENSE 文件；`web/src/features/desktop-authorize/lib/request.ts:1-17` AGPL 头 | 法务/发行阻塞项 |
| S4 | 低 | 无日志系统 + panic=abort：认证/网络错误与崩溃无痕迹，出问题无法诊断；同时意味着"日志泄露凭据"风险当前为零 | Cargo.toml release profile；无 tauri-plugin-log | 客户端 |
| S5 | 低 | 用户可见错误泄露内部细节（SessionCookieTrustedURLs、底层 opener 错误） | `auth/session.rs:61-65`；`commands.rs:75,117` | 客户端 |
| S6 | 低 | E2E 测试硬编码 root 密码默认值（仅测试代码、可环境变量覆盖）；e2e 搭建脚本缺失导致测试不可复现 | `relay/e2e_tests.rs:90`；`.tools/scripts/` 不存在 | 测试工程 |
| S7 | 低 | 桌面授权测试 fixture 缺 audit_logs 表（噪音级） | go test 输出 "no such table: audit_logs" | 服务端测试 |

**未发现问题的方面（已验证）**：PKCE/state/回调（1.3 表）；授权码一次性+先消费后验证+常量时间比较；刷新轮换+重放吊销+并发幂等；用户禁用/auth_version 提升即时失效会话；PAT 不能发起桌面授权；本地数据按账号隔离；前端零凭据暴露；CSP；外链白名单；限流（CriticalRateLimit）与匿名请求体限制；no-store 缓存头；泛化错误消息防枚举。

---

## 7. 客户端与服务端接口差异

逐一对账（客户端调用 ↔ 服务端路由）：

| 客户端调用 | 服务端路由 | 一致性 |
|---|---|---|
| GET `/api/status` | 既有 | ✓ |
| 浏览器打开 `/desktop/authorize?redirect_uri&state&code_challenge&device` | web 路由 + `lib/request.ts` 同规则校验 | ✓（device 参数服务端叫 device_name，经 payload 转换） |
| POST `/api/user/desktop/token` `{code, code_verifier, redirect_uri}` | `DesktopToken` 同字段 | ✓ 响应 AuthData{access_token, access_expires_at, session.sid, user} + Set-Cookie new_api_refresh，客户端 `extract_refresh` 对应（`auth/cookie.rs:3-17`） |
| POST `/api/user/auth/refresh`（Cookie+X-Auth-Session+Origin） | `RefreshAuth` + SessionCookieOriginGuard | ✓ |
| POST `/api/user/auth/logout` | `AuthLogout` | ✓ |
| GET `/api/user/self` | 既有 | ✓ |
| GET/POST/PUT `/api/token/`、GET `/api/token/search`、POST `/api/token/{id}/key` | 既有令牌管理 | ✓（sk- 令牌即普通令牌；`/key` 端点返回完整 key） |
| GET `/v1/models`、POST `/v1/chat/completions`（Bearer sk-） | 既有中转 | ✓ |

任务文档中列出的 `/api/user/desktop/authorize` 作为**客户端需调用的接口**不存在——该路径是网页授权页调用的服务端接口，客户端只打开页面 URL，不直接调用。无协议不匹配项。

---

## 8. 缺失功能（对照任务文档与 M5 计划）

客户端（证据来自前端全量审计）：
1. **主题**：深色调色板与 Shiki 双主题已备（`src/index.css:4,37-49,72-75`；`src/workers/shiki.worker.ts:22,35`），但无 theme.ts、无切换 UI、无持久化、无防闪白——未实现。
2. **设置页**：完全不存在（无 features/settings/，无 Dialog 组件）。账户区仅在侧边栏（`src/features/sidebar/Sidebar.tsx:162-202`：显示名/余额/充值/登出）。无设备信息、无关于页、无版本号显示、无检查更新、无反馈入口、无日志导出。
3. **欢迎/首次启动体验**：无欢迎页；booting 仅 spinner（`src/App.tsx:20-26`）；空态只有文案。
4. **日志与诊断**：无（S4）。
5. **Windows 发行**：无 NSIS 配置、无签名配置、无 CI/Release 工作流、无安装说明文档、无 LICENSE。
6. **README**：仍是模板。
7. **系统提示词**：DB 有 system_prompt 列与读取逻辑（`db.rs:237-245,417-420`），但无 UI 入口、chat_send 无参数——半成品。
8. **前端测试基建**：不存在（设计文档 M3/M4 验收声称的 Playwright 测试不在仓库）。
9. 文档过时：M5 进度表 2.1 标"未开始"实际已完成；"线上未部署"结论已被今日实测推翻。

服务端（对照 Task 02 要求清单）：
1. 并发兑换同一授权码的专项测试缺失（实现层面 CAS 已保证，见 2.1，但无测试证明）。
2. 设备管理 UI 语义：服务端会话列表接口已存在，但"设备名称"埋在 UserAgent 字符串里（`GourdChat Desktop (<名>); <UA>`），无独立字段——客户端设备页需解析或服务端加字段（决策项）。
3. sk- 令牌↔会话绑定/级联撤销：未实现（S1，决策项）。

---

## 9. 依赖外部条件的问题

| 条件 | 阻塞内容 | 现状 |
|---|---|---|
| **磁盘空间**（数据卷 228Gi 已用 198Gi） | cargo 全量构建/测试、bun 安装、Docker 拉镜像 | 审计期间曾 100% 满导致 cargo/go 构建失败；已清理本次构建缓存 ~2GB，会话中段起恢复至 ~19Gi 可用（非本会话操作释放，疑似 OrbStack 虚拟磁盘回收或用户清理）。**用户数据仍占 198Gi，建议自行清理以防复发**；本轮 cargo/bun/MySQL 均已在恢复后的空间内完成 |
| Docker（OrbStack 套接字 EOF） | MySQL/PG 真实数据库测试 | **已恢复**（OrbStack 重启过容器，守护进程恢复响应）；已用 postgres:17 + mysql:8.0 容器完成三数据库实测（SERVER_AUTH_REPORT §4）。测试容器用后即停 |
| 真实测试服务器账号（GOURDCHAT_E2E_*） | 客户端认证/中转 E2E | 需要用户提供测试环境账号；不得用生产账号 |
| e2e 搭建脚本 | E2E 可复现性 | `.tools/scripts/e2e_m2_setup.sh`、`e2e_m3_setup.sh` 缺失，需重写或补交 |
| Windows 真机/CI | Task 05 安装验收 | 当前开发机为 macOS；只能靠 GitHub Actions Windows runner + 用户自备真机验收 |
| 代码签名证书 | Task 05 Authenticode 签名 | 无证书；按任务要求不得伪造，产出需求说明 |
| 生产部署权限 | 服务端任何上线 | 本阶段全部工作止于本地分支，不部署 |

---

## 10. Task 02–05 实施计划

### Task 02 · 服务端授权打通（P0）
基于 `gourdchat-desktop-auth`（任务指定）。**合并策略决策**：线上是 gourd-brand（含 desktop-auth + 7 品牌提交），desktop-auth 落后 main 41 提交。建议：在 desktop-auth 上开发，完成后由用户决定 merge 到 gourd-brand 还是 rebase 到 main；不擅自推送。
1. 补并发兑换测试（同码双 goroutine 竞争，三数据库方言循环内）——验证 CAS 唯一成功。
2. fixture 补 `audit_logs` AutoMigrate，消除测试噪音（S7）。
3. DSN 就绪后跑 MySQL/PG 实测（Docker 恢复：`docker run -d --name na-test-mysql -e MYSQL_ROOT_PASSWORD=x -p 3306:3306 mysql:8.0` / postgres 镜像本地已有；`TEST_MYSQL_DSN=... TEST_POSTGRES_DSN=... go test ./controller/ -run Desktop`）。跑不通则如实标记阻塞并给出命令。
4. 决策项（需用户拍板或按最小侵入执行）：S1 sk- 绑定——最小方案是文档化现状 + 客户端登出清理（Task 03）；完整方案（会话撤销级联删设备令牌）改动面大，列为后续。
5. 审查 refresh 宽限期常量与 409 语义同客户端假设一致（已一致，复核即可）。
6. 产出 `docs/audit/SERVER_AUTH_REPORT.md`（放客户端仓库 docs/audit/，因 new-api 的 AGENTS.md 禁止在其 docs/ 新增文件）。

### Task 03 · 客户端认证验收（P0）
1. 修 S2：登出时删除钥匙串 sk- 条目（`auth/session.rs` logout 增加 delete_relay_key；需要 user_id——Session 里有）。补单测。
2. 磁盘恢复后跑 `cargo test --lib` 全量；对缺失场景补 Rust 单测（Keyring 写入失败路径、restore 网络错误保留登录态——部分已有，按 e2e 清单对账）。
3. 错误信息脱敏（S5：SessionCookieTrustedURLs 提示改为面向用户文案）。
4. E2E：重写缺失的 `.tools/scripts/e2e_m*_setup.sh`（本地起补丁版 new-api + SQLite + 测试账号），使 E2E 可在无生产账号时运行；有测试服务器凭据时再跑真实 E2E。
5. 产出 `docs/audit/CLIENT_AUTH_REPORT.md`。

### Task 04 · 客户端产品化（P1）
按缺口清单：theme.ts + 设置页（账户/设备/模型/外观/关于）+ relay_reset 与设备会话列表命令（对接 /api/user/sessions）+ tauri-plugin-log（分级/轮转/脱敏/导出）+ 欢迎流 + README + 品牌统一（**先要用户裁决葫芦娃 vs GourdChat**）+ IME 自动化（需先建前端测试基建，工作量单列）。产出 `docs/audit/PRODUCTIZATION_REPORT.md`。

### Task 05 · Windows 正式发行（P1）
NSIS 配置（currentUser、webviewInstallMode、安装/卸载行为）+ `ci.yml` + `windows-release.yml`（v* tag 触发、SHA256、产物上传）+ 签名配置占位与证书需求说明 + 安装说明文档。真实 Windows 验收：CI 构建产物 + 用户真机安装测试清单；无真机则明确标记未完成。产出 `docs/audit/WINDOWS_RELEASE_REPORT.md`。

### 最终报告
`docs/audit/NEXT_PHASE_FINAL_REPORT.md`：各 Task PASS/PARTIAL/BLOCKED/NOT STARTED、真实 diff 清单、真实测试命令与结果、安全审查、未完成事项、Task 06（macOS 发行）准备度。

---

## 11. 风险等级与优先级

| 风险 | 等级 | 说明 |
|---|---|---|
| 磁盘空间不足 | ~~高~~ → 低（已缓解） | 会话内曾致命（阻塞 cargo/go）；现恢复 ~19Gi。用户数据占用 198Gi 的根因未除，复发风险仍在，建议用户清理 |
| S3 LICENSE/AGPL 合规 | **高（发行阻塞）** | 商业发行前必须法务定论；Task 05 前解决 |
| S1 sk- 令牌生命周期 | 中 | 安全语义缺口，需产品决策（级联撤销 or 文档化） |
| 签名证书缺失 | 中 | Task 05 明确阻塞项，未签名包不得伪装正式发行 |
| E2E 不可复现（脚本缺失） | 中 | 认证回归无自动化保障 |
| ~~MySQL/PG 未实测~~ | ~~中~~ → 已解决 | Task 02 已用真实 MySQL 8.0 + PostgreSQL 17 容器完成全矩阵实测（全 PASS） |
| 服务端分支拓扑（desktop-auth vs gourd-brand vs main 三方分叉） | 中 | 合并策略需用户确认，避免发布线漂移 |
| 大 chunk（>500kB） | 低 | 性能优化项 |
| 文档过时（M5 进度/部署状态） | 低 | 随各 Task 报告更新 |

---

*审计执行：Claude（会话内实际运行全部命令）。本报告所有"通过"均有对应命令输出；所有"阻塞/未运行"均如实标注，未以任何模拟结果冒充真实验证。*