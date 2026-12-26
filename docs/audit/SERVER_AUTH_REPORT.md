# 服务端授权打通报告（Task 02）

- 日期：2026-12-26
- 基线：`mems-code/new-api` 分支 `gourdchat-desktop-auth` @ `651ef6170`（本地克隆 `/Users/lovsld/Documents/new-api`）
- 线上参考：`https://ai.gourd.me` 运行 `v1.0.0-rc.52-gourd.3`（= `gourd-brand` HEAD，完全包含 desktop-auth 分支）
- 本任务**未部署任何生产变更、未推送远程**；所有修改仅存在于本地分支工作区/提交。

---

## 1. 审计结论：授权协议已完整实现且质量良好

Task 01 已确认协议全链路（客户端 `auth/login.rs` ↔ 服务端 `controller/desktop_auth.go`）。本任务对协议每个安全要求逐条复核，**服务端生产代码无需修改**——实现满足全部强制项：

| 要求 | 结论 | 证据 |
|---|---|---|
| 短期授权请求 | ✓ 授权码 TTL 2 分钟 | `desktop_auth.go:33`（desktopAuthorizeTTL） |
| State 校验 | ✓ state 由客户端生成并自校验；服务端不透明传递，回调 URL 强制携带（网页 `buildDesktopCallbackUrl` 回填 state，`web/src/features/desktop-authorize/lib/request.ts:72-84`） | 客户端 `auth/login.rs:127-130` 严格相等 |
| PKCE verifier/challenge | ✓ 仅接受 S256；challenge 43 字符 base64url 白名单；兑换时 sha256(verifier) 与 challenge **常量时间比较** | `desktop_auth.go:46,94,170-175` |
| 授权码有效期 | ✓ `expires_at > now` 条件在消费 SQL 内 | `model/auth_flow.go:255-257` |
| 一次性使用 | ✓ token 只存 HMAC（uniqueIndex），事务内条件 UPDATE 抢占，RowsAffected≠1 即拒绝；**先消费后验证**——verifier/redirect 错误也烧码，防暴力枚举 | `auth_flow.go:47-59,246-288`；`desktop_auth.go:155-164` |
| 用户身份绑定 | ✓ payload 绑定签发时的 user_id/auth_version；兑换时以 payload auth_version 建会话；用户禁用/auth_version 提升 → 拒绝 | `desktop_auth.go:113-129,184`；`service/auth_session.go:63-73,260-264` |
| 客户端授权请求绑定 | ✓ redirect_uri 严格白名单 `http://127.0.0.1:1024-65535/callback`（拒 localhost/https/尾斜杠/query/`127.0.0.1@evil.com` 伪造），兑换时与 payload 全等比较 | `desktop_auth.go:44-48,70-79,172`；测试表 `desktop_auth_test.go:127-144` |
| 重放攻击防护 | ✓ 已消费/过期/无效三态区分，泛化错误消息防信息泄露 | `desktop_auth.go:139-141` |
| 并发兑换 | ✓ 条件 UPDATE CAS 保证唯一成功者（本轮新增专项测试证明，见 §4） | `auth_flow.go:250-276` |
| 浏览器会话限定 | ✓ 仅 dashboard 会话可签发授权码；PAT（`pat:` 前缀）与匿名均 401 | `desktop_auth.go:84-88` |
| 限流 | ✓ 两接口均 CriticalRateLimit + DisableCache；token 兑换另有匿名请求体大小限制 | `router/api-router.go:88,100` |
| 数据库事务 | ✓ 消费在事务内；会话创建失败回滚已建会话（RevokeUserSession reason=token_issue_failed） | `auth_flow.go:251-283`；`desktop_auth.go:193-198` |

### 会话生命周期（复用 new-api 既有基础设施）

- 登录会话 TTL 30 天（`service/auth_token.go:22`）；活跃会话上限 50、24h 签发上限 100（`common/constants.go:46-48`），超限有明确错误映射（`controller/auth_session.go:164-177` writeAuthSessionError → 泛化 code，内部错误记服务端日志）。
- 刷新轮换：`sid.secret` 格式，只存 HMAC；轮换 CAS + **30 秒重放宽限窗口**（`RefreshReplayWindow`，`auth_token.go:23`）；宽限期内并发刷新幂等成功（`auth_session.go:268-275`）；**宽限期外重放旧 refresh token → deny fence + 吊销整个会话族**（reason=refresh_reuse，`model/user_session.go:534-561`）。客户端 401/409 → 清钥匙串回登录页（`auth/session.rs:55-60`），语义匹配。
- 用户禁用/改密（auth_version 提升）→ 刷新与兑换均即时失效（`auth_session.go:260-264`；本轮新增 banned-user 测试证明兑换路径）。
- 设备管理：桌面会话以 `login_method=desktop`、UA `GourdChat Desktop (<设备名>); <客户端UA>` 落库（`desktop_auth.go:177-183`）；既有 `GET /api/user/sessions`（列表含 IP/UA/最后活跃/过期时间）、`DELETE /api/user/sessions/:sid`（撤销单设备不误伤其他）、`POST /api/user/sessions/revoke-others` 直接可用（`router/api-router.go:98-100` 同组；`service/auth_session.go:313-323`）。撤销后客户端刷新得 401/409 → 退出（E2E 已验证：`auth/e2e_tests.rs:177-188`）。

## 2. 设备 Token（sk-）与普通 API Key 的关系（任务要求"确认并判断"）

**结论：设备 sk- 令牌不是独立生命周期，就是 new-api 普通 API Key。** 桌面客户端用兑换到的访问令牌走普通 `/api/token/` 接口创建/复用名为 `GourdChat-<8位hex>` 的令牌（客户端 `relay/token.rs:76-106`）。逐项确认：

| 确认项 | 结论 | 证据 |
|---|---|---|
| 用户分组继承 | ✓ 客户端默认建 group="" 的令牌（`relay/token.rs:14-17,52-62`，编译期 GOURDCHAT_TOKEN_GROUP 可固定分组）；空分组令牌**每次请求动态使用用户当前分组**，用户分组变化立即生效 | `middleware/auth.go:633-650`（tokenGroup=="" → usingGroup=userCache.Group） |
| 额度归属 | ✓ 令牌 unlimited_quota=true → 计用户额度，无独立额度池 | 客户端 `relay/token.rs:57`；new-api 既有语义 |
| 用户权限变化生效 | ✓ 用户缓存每请求读取；分组/禁用变化即时反映 | `middleware/auth.go:608-631` |
| 用户被禁用后设备 Token 失效 | ✓ 中转鉴权 403（banned）；只读路径同样拦截 | `middleware/auth.go:521-525,625-629` |
| 单设备撤销不误伤其他设备 | ✓ 会话撤销按 sid；令牌删除按 token id，二者独立 | `model/user_session.go:566+`；`/api/token/` 既有接口 |
| 普通 Token 接口不泄露敏感凭据 | ✓ `/api/token/{id}/key` 返回完整 key 但仅限该用户自己的会话/访问令牌调用（既有 dashboard 鉴权）； PAT 路由清单有专门防漂移测试 | `router/access_token_scope_test.go`；`middleware/access_token_routes.go` |
| **缺口（S1，决策项）** | ✗ 会话与 sk- 令牌**无绑定字段**：撤销桌面登录会话不会失效设备 sk- 令牌；sk- 令牌只能经网页令牌管理/用户接口删除。设备"撤销"语义目前只覆盖登录会话层 | 代码中无 session↔token 关联；见 §6 建议 |

## 3. 数据库兼容

- **桌面授权未新增表/迁移/列**：复用 `auth_flows`（`model/auth_flow.go:47-59`：token_hash char(64) uniqueIndex、purpose+expires_at 复合索引、consumed_at 索引）与 `user_sessions`（上游既有，含三数据库迁移测试 `model/user_session_migration_test.go`）。新增的只是 purpose 枚举字符串值 `desktop_authorize`（`auth_flow.go:34`），无方言差异。
- 并发兑换的原子性依赖条件 UPDATE + 唯一索引，三数据库语义一致；`ConsumeAuthFlowWithAction` 显式处理了 SQLite 延迟事务无法升级的问题（先写后读，`auth_flow.go:250-260` 注释）。
- **三数据库实测**（本轮完成，见 §4）：SQLite ✓、PostgreSQL 17 ✓、MySQL 8.0 ✓——7 个测试函数全矩阵通过。符合仓库 AGENTS.md"必须真实三数据库验证"的要求；版本与命令已记录。桌面授权未新增 schema，未额外跑上游全量迁移套件（其由 new-api CI 维护，本分支未改迁移）。

## 4. 测试结果（全部真实执行，2026-12-26）

环境：go1.27.5 darwin/arm64（Homebrew）；PostgreSQL 17（Docker `postgres:17-trixie`，容器 `gourd-na-pg`，127.0.0.1:55432）；MySQL 8.0（Docker，容器见命令）。

### 本轮新增/修改的测试（`controller/desktop_auth_test.go`，唯一改动文件）

1. `TestDesktopTokenConcurrentExchangeOnlyOneSucceeds`：同一授权码 4 个 goroutine 同时兑换（start barrier 同时释放），断言**恰好 1 个成功**，失败时输出每个参与者的 message_key。
2. `TestDesktopTokenRejectsBannedUser`：签发授权码后禁用用户，兑换必须失败且泛化错误（覆盖"用户被禁用后设备 Token 是否失效"的会话层）。
3. fixture 修复：`setupDesktopAuthTest` AutoMigrate 补 `model.AuditLog`（消除登录审计写 "no such table: audit_logs" 噪音）；SQLite 分支补 `SetMaxOpenConns(1)`——`:memory:` 下每个池连接是独立空库，多连接会让并发兑换中获胜者的后续查询落到空库（首轮实测 4 全败即此因，修复后通过）。

### 执行记录

| 命令 | 结果 |
|---|---|
| `go test ./controller/ -run Desktop -count=1`（仅 SQLite） | 7 个测试函数全 PASS；mysql/postgres 子测试按设计 SKIP（未设 DSN） |
| `TEST_POSTGRES_DSN=postgres://postgres:na_test@127.0.0.1:55432/newapi_test?sslmode=disable go test ./controller/ -run Desktop -count=1 -v` | **SQLite + PostgreSQL 17 全部 PASS**（含并发兑换、banned-user、烧码、过期、auth_version、PAT/匿名拒绝、redirect 规则表）；mysql SKIP |
| `go test ./service/ -run 'Session\|Refresh\|Login' -count=1` | ok（5.98s）——刷新轮换/重放吊销/会话上限等基础设施测试通过 |
| `go test ./model/ -run 'AuthFlow\|UserSession\|Refresh' -count=1` | ok——auth_flow 与 user_session 模型测试通过 |
| `gofmt -l controller/desktop_auth_test.go` | 无输出（格式合规） |
| `go vet ./controller/` | 无告警 |
| 网页授权页单测：`cd web && bun install && bun run test src/features/desktop-authorize`（vitest 5.0.4，bun 1.3.x） | **2 个测试文件、20 个测试全部通过**（confirm.test.tsx + request.test.ts，1.58s） |
| MySQL 8.0 + PostgreSQL 17 完整矩阵：`TEST_MYSQL_DSN="root:na_test@tcp(127.0.0.1:33306)/mysql" TEST_POSTGRES_DSN="postgres://postgres:na_test@127.0.0.1:55432/newapi_test?sslmode=disable" go test ./controller/ -run Desktop -count=1 -v` | **7 个测试函数 × sqlite/mysql/postgres 全部 PASS**（5.91s）。MySQL 8.0 容器 `mysql:8.0`（127.0.0.1:33306），PostgreSQL 17 容器 `postgres:17-trixie`（127.0.0.1:55432），均 loopback、测试自建隔离库（`newapi_audit_<ns>`）后自动清理 |

复现命令：

```bash
# PostgreSQL
docker run --rm -d --name gourd-na-pg -e POSTGRES_PASSWORD=na_test -e POSTGRES_DB=newapi_test -p 55432:5432 postgres:17-trixie
TEST_POSTGRES_DSN="postgres://postgres:na_test@127.0.0.1:55432/newapi_test?sslmode=disable" \
  go test ./controller/ -run Desktop -count=1 -v

# MySQL（helper 要求 tcp + loopback DSN，见 controller/access_token_audit_test.go:831+）
docker run --rm -d --name gourd-na-mysql -e MYSQL_ROOT_PASSWORD=na_test -p 33306:3306 mysql:8.0
TEST_MYSQL_DSN="root:na_test@tcp(127.0.0.1:33306)/mysql" \
  go test ./controller/ -run Desktop -count=1 -v
```

## 5. 客户端↔服务端协议一致性

本轮未发现任何协议不匹配（基线报告 §7 的对账表维持有效）：字段名、响应 envelope（success/message/message_key/data）、Set-Cookie `new_api_refresh`、X-Auth-Session 头、Origin 守卫、401/409/403 语义均两侧一致。客户端对 404 的"服务器不支持"降级（`auth/login.rs:179-185`）在线上不会触发（接口已部署，基线报告 §4 实测）。

## 6. 遗留决策项与建议（未实现，需用户拍板）

1. **sk- 令牌级联撤销（S1）**：现状=会话撤销不失效设备 sk-；完整方案需要在 `user_sessions` 或 `tokens` 加绑定字段并在会话撤销钩子里删令牌，改动面大且影响网页端语义。**最小闭环**（已列入 Task 03）：客户端登出时同步删除本地 sk-（钥匙串），设备管理 UI 用 `/api/user/sessions` 展示 desktop 会话并支持撤销；文档化"sk- 令牌生命周期=普通 API Key"。
2. **设备名独立字段**：设备名目前埋在会话 UserAgent 里；客户端设备页可解析 UA 前缀（`GourdChat Desktop (`…）展示，无需改服务端。若要做正式设备管理 API 再议。
3. **分支合并策略**：`gourdchat-desktop-auth` 落后 `gourd-brand` 7 个提交（纯品牌+CI）、落后 `main` 41 个提交。线上=gourd-brand。建议 Task 02 的测试改动最终合入 gourd-brand 线；合并动作等用户授权。
4. **生产部署**：本报告全部结论止于本地代码与测试；**未部署、不会擅自部署**。上线 desktop-auth 后续改动需用户执行。

## 7. 规范遵循记录（new-api AGENTS.md）

- OWASP：桌面授权为 OAuth 2.0 授权码 + PKCE（S256）变体，对照 RFC 9700（OAuth 2.0 Security BCP）§2.1（授权码重放/注入防护：一次性码、先消费后验证、PKCE、redirect 白名单）与 OWASP Session Management Cheat Sheet（轮换、重放吊销、并发宽限）复核，现有实现满足；本轮以并发/banned-user 回归测试补强验证。ASVS 相关：V2（存储密码/凭据——token 仅存 HMAC）、V3.3（会话管理）、V7（客户端无关）。
- 测试规范：扩展既有 `desktop_auth_test.go`（未新建测试文件），testify require/assert，确定性表驱动，fixture 显式初始化。
- 数据库规范：未改 schema；三数据库实测已执行并记录版本/命令/结果（§3、§4）。
- 未在 new-api 仓库 `docs/` 新增文件（AGENTS.md 禁止）；本报告置于客户端仓库 `docs/audit/`。

## 8. Task 02 完成标准对照

| 标准 | 状态 |
|---|---|
| 授权协议完整 | **已实现、已验证**（代码复核 + 7 测试函数 × SQLite/PG 实测） |
| 设备 Token 生命周期明确 | **已确认并文档化**（=普通 API Key + 独立桌面会话；级联撤销为决策项 §6.1） |
| 刷新和撤销有效 | **已验证**（service/model 基础设施测试通过；客户端 401/409 语义匹配；撤销→退出有 E2E 覆盖） |
| 用户隔离正确 | **已验证**（会话按 user_id；auth_flow 按 user 绑定；本地 DB 按账号隔离——基线报告） |
| 额度及分组继承正确 | **已验证**（§2 表，动态跟随用户分组） |
| SQLite 测试通过 | **通过** |
| MySQL/PG 真实测试 | **通过**（MySQL 8.0 + PostgreSQL 17 容器实测，全矩阵 PASS，§4） |
| API 与客户端协议一致 | **一致**（§5） |