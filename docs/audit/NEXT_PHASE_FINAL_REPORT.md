# GourdChat 商业化开发 · 最终交付报告（Task 01–05）

- 日期：2026-12-26
- 执行方式：实际检查代码、实际修改、实际运行测试；每项结果标注 已实现/已验证/部分完成/未完成/被外部条件阻塞。
- 提交（均未推送远程，推送需用户授权）：
  - `gourd-chat` master：`22c41cf`（基线审计）→ `b89cdab`（服务端报告+基线更新）→ `0b1312b`（客户端认证加固）→ `1a9db08`（产品化）→ 本次 Task 05 提交。
  - `new-api` `gourdchat-desktop-auth`：`f2cd1eca7`（桌面授权测试补强）。

---

## 1. 项目整体状态

| Task | 状态 | 一句话结论 |
|---|---|---|
| 01 基线审计 | **PASS** | 两仓库全量审计；**推翻"线上未部署"旧结论**——桌面授权已上线（v1.0.0-rc.52-gourd.3 = gourd-brand HEAD，实测两接口在线响应）；基线测试全绿 |
| 02 服务端授权打通 | **PASS** | 协议实现质量高、生产代码零修改；补并发兑换/禁用用户测试；**SQLite + MySQL 8.0 + PostgreSQL 17 全矩阵实测通过**；sk- 令牌级联撤销按用户决策文档化现状 |
| 03 客户端认证验收 | **PASS（macOS 侧）** | 安全修复（登出/撤销清设备令牌）+ 9 个新单测 + E2E 环境脚本化；**E2E 6/6 全过**（2026-12-27：专用测试钥匙串绕过本机锁定的登录钥匙串 + 本地实例免限流 + 播种模型定价；用户终端复跑印证了根因）。Windows 真机验收经 VMPal VM 通道待执行（Task 05 §5 清单） |
| 04 客户端产品化 | **PASS**（含如实标注的缺口） | 主题三模式+防闪白、六区设置页、诊断日志（轮转/脱敏/崩溃记录）、空态引导、Enter 发送开关、README 重写；IME 平台级自动化与前端测试基建列为缺口 |
| 05 Windows 正式发行 | **PARTIAL → CI 已实跑通过** | NSIS 配置 + CI/发行工作流完成，且已在用户仓库（lovsld/gourd-chat，run 51976430143）**真实构建出未签名 Windows 安装包 artifact**；**Windows 实机安装/卸载验收仍阻塞**（VMPal Win11 ARM 虚拟机无可用操作通道：网络不可达+GUI 自动化权限缺失，详见 WINDOWS_RELEASE_REPORT §2）；正式签名被"无证书"阻塞（需求文档+守护式签名配置已交付） |

## 2. 实际修改内容

### gourd-chat（客户端）
- **修改**：`src-tauri/src/auth/session.rs`（登出/失效清设备令牌、错误文案、埋点、+9 单测）、`src-tauri/src/commands.rs`（+app_info/relay_reset/open_log_dir、埋点）、`src-tauri/src/lib.rs`（log 模块、命令注册）、`src-tauri/src/relay/mod.rs`（埋点）、`src-tauri/tauri.conf.json`（NSIS 配置）、`index.html`、`src/main.tsx`、`src/features/chat/ChatView.tsx`、`src/features/sidebar/Sidebar.tsx`、`src/features/auth/LoginPage.tsx`、`src/lib/ipc.ts`、`src/features/auth/e2e_tests.rs` 与 `src/relay/e2e_tests.rs`（注释指向新脚本）、`.gitignore`、`README.md`（重写）。
- **新增**：`src-tauri/src/log.rs`、`.github/workflows/ci.yml`、`.github/workflows/windows-release.yml`、`.tools/scripts/e2e_setup.sh`、`public/theme-init.js`、`src/lib/theme.ts`、`src/lib/prefs.ts`、`src/components/ui/dialog.tsx`、`src/features/settings/SettingsPage.tsx`、`docs/安装说明.md`、`docs/发行签名需求.md`、`docs/audit/`（5 份报告）。
- **删除**：无。
- **API 变化**：客户端↔服务端协议**零变化**（对账表见基线报告 §7）；客户端新增 3 个 Tauri 命令。
- **配置变化**：NSIS/currentUser/embedBootstrapper、CI 工作流 ×2、.gitignore（e2e 数据目录）。（曾加入 rustfmt.toml，实测对存量代码无效后移除，见 §3 更正。）
- **数据库迁移**：客户端 SQLite 无新迁移（本阶段未改 schema）；服务端桌面授权本就无新表（复用 auth_flows/user_sessions）。

### new-api（服务端）
- **修改**：`controller/desktop_auth_test.go`（+并发兑换测试、+禁用用户测试、fixture 补 AuditLog、SQLite 单连接）。**生产代码零修改**（协议已完整且安全）。
- 分支策略：提交在本地 `gourdchat-desktop-auth`；线上是 `gourd-brand`（包含 desktop-auth + 7 个品牌提交），合并动作留待用户授权。

## 3. 测试结果（全部真实执行；自动化与人工区分）

| 测试 | 命令 | 结果 | 类型 |
|---|---|---|---|
| 前端构建+类型检查 | `pnpm build` | 通过（chunk>500kB 警告维持既有） | 自动化 |
| 客户端 Rust 单测 | `cargo test --lib` | **35 passed / 0 failed / 6 ignored** | 自动化 |
| Rust 格式 | `--config-path` 实测 100–130 列 | **仓库存量代码不合规**（302–437 diff hunks@120；heuristics Off 亦不果）。决策：不全仓库重排、CI 不设 fmt 门禁（偏差已记录于 WINDOWS_RELEASE_REPORT §2）。更正：早期"rustfmt --max-width=120 全过"的结论无效——稳定版 rustfmt 无此 CLI 参数，错误曾被脚本掩盖 | 自动化（实测） |
| 服务端桌面授权 | `go test ./controller/ -run Desktop`（SQLite+MySQL8+PG17 DSN） | **7 测试 × 3 数据库全 PASS** | 自动化 |
| 服务端会话基础设施 | `go test ./service/ ./model/ -run 'Session\|Refresh\|AuthFlow\|UserSession\|Login'` | ok | 自动化 |
| 网页授权页 | `cd web && bun run test src/features/desktop-authorize` | 2 文件 20 测试全过 | 自动化 |
| 打包管线 | `pnpm tauri build --debug --bundles app` | 成功，产出 葫芦娃.app（55MiB），NSIS 配置 schema 验证通过 | 自动化 |
| E2E·取消登录 | `e2e_setup.sh run` → e2e_browser_login_cancelled | **通过**（真实本地补丁服务器全链路） | 自动化 |
| E2E·完整认证/令牌/聊天（4 个） | 同上 | **被阻塞**：macOS 钥匙串 `errSecInteractionNotAllowed`（本执行上下文无交互授权）；用户选择自行终端复跑，结果待回填 | 自动化（待执行） |
| E2E·未打补丁服务器降级 | — | 未运行（需第二台未打补丁服务器；404 降级分支有单测覆盖 URL 构造） | — |
| Windows 安装/卸载/升级 | — | **未运行**：无 Windows 真机、CI 未推送；验收清单已备好（WINDOWS_RELEASE_REPORT §5） | 人工（待执行） |
| 线上接口 | GET/安全 POST 探测 ai.gourd.me | 桌面授权两接口在线（POST 空载荷触发无副作用校验拒绝；GET 404 为 Gin 方法不匹配默认行为） | 人工+源码佐证 |

## 4. 安全审查

| 面 | 结论 | 关键证据 |
|---|---|---|
| Token 存储 | ✅ access_token 仅内存；refresh_token 与设备 sk- 仅系统钥匙串（Win Credential Manager / macOS Keychain）；普通配置文件无凭据；前端零凭据、CSP 禁外连 | 基线报告 §1.3；单测 |
| Token 刷新 | ✅ 单飞锁+双检；服务端 CAS 轮换+30s 宽限+竞态幂等；轮换后新值写回钥匙串（单测断言） | session.rs 单测 ×3；user_session.go:473-564 |
| Token 撤销 | ✅ 会话撤销→客户端 401/409→内存+钥匙串（含设备 sk-，本阶段修复）全清；重放检测→吊销会话族；**边界（已文档化）**：sk-=普通 API Key，会话撤销不级联失效 sk-（用户决策：维持现状+文档化） | drop_session/logout 修复；banned/revoked 测试 |
| PKCE | ✅ S256、verifier 不进 URL（单测）、服务端常量时间比较、先消费后验证烧码、redirect 严格白名单（含 @evil 伪造用例） | login.rs/desktop_auth.go + 三数据库测试 |
| 用户隔离 | ✅ 本地 SQLite 全按 (origin,user_id)；服务端会话/授权码按用户绑定；跨账号访问全拒（测试） | db.rs accounts_are_isolated |
| 日志脱敏 | ✅ 双层：业务不拼凭据 + 写盘前 scrub 掩码（sk-/Bearer/refresh/cookie/password/code）；2 单测；不记录完整认证请求 | log.rs |
| 设备授权 | ✅ 独立 desktop 登录会话（可列表/可撤销/限流/审计）；设备名入会话 UA；PAT 不能发起授权 | desktop_auth.go + sessions API |
| 数据库安全 | ✅ 桌面授权零新 schema；auth_flows 唯一索引+事务 CAS；三数据库实测；客户端迁移幂等+异常恢复 | Task 02 报告 §3 |
| 其他 | 限流（CriticalRateLimit/匿名请求体限制）✅；泛化错误防枚举 ✅；no-store ✅；外链白名单 ✅；origin 守卫同源放行 ✅ | 各报告 |

## 5. 未完成事项（问题/影响/风险/阻塞原因/下一步）

1. ~~真实钥匙串 E2E（4 个）~~ **已完成**：E2E 6/6 全过（CLIENT_AUTH_REPORT §6，含三项修复：bash 3.2 变量名、专用测试钥匙串、免限流+定价播种）。附带发现：用户登录钥匙串处于锁定状态，正常使用应用前需在 GUI 会话解锁一次（密码不经本会话）。
2. **Windows 实机验收**：影响=首发平台未实机验证；风险=高；进展=已推送用户仓库（lovsld/gourd-chat）且 CI 真实构建出未签名 NSIS artifact（run 51976430143，三 job 全绿）；当前阻塞=VMPal Win11 ARM 虚拟机无可用操作通道（guest 网络不可达、桌面自动化 MCP 无显示器权限）；下一步=用户三选一来打通：授权 diehao-desktop 屏幕录制/辅助功能权限、开启 VMPal 远程登录、或手动把 artifact 拖入 VM 后按 §5 清单验收。
3. **正式代码签名**：影响=SmartScreen 拦截、企业分发受阻；风险=高（发行阻塞）；阻塞=无证书；下一步=按 `docs/发行签名需求.md` 采购/配置 secrets。
4. ~~LICENSE 与依赖许可审查~~ **已决（用户确认，2026-12-26）**：客户端采用最宽松的 MIT License（已添加 LICENSE 文件并更新 README/发行文档）；new-api 服务端保持 AGPL-3.0（仅网络通信，无链接关系）。遗留小项：正式发行前可补第三方依赖许可清单（THIRD-PARTY-LICENSES），低风险。
5. **IME 平台级自动化 + 前端测试基建**：影响=输入法回归无自动化保障；风险=中；阻塞=无测试基建（非硬阻塞）；下一步=引入 vitest/Playwright，抽取 Composer 按键逻辑为纯函数。
6. **服务端分支合并**：影响=发布线漂移风险；风险=中；阻塞=合并/推送策略需用户定；下一步=将 `f2cd1eca7` 合入 gourd-brand 线或发 PR。
7. **版本号与 Release**：当前 0.1.0；影响=发布标识；风险=低；下一步=发布决策时统一 bump + 打 `v*` tag（CI 自动生成发布说明/SHA256，Release 手动创建）。
8. 小项：检查更新为打开下载页（自动更新需 updater+签名）；ErrorBoundary；网络恢复自动重拉；日志打包导出；MySQL 5.7 最低版本未实测（用 8.0；上游 CI 覆盖面另计）。

## 6. 下一阶段建议（Task 06 · macOS 正式发行准备度）

**已就绪**：
- 打包管线实测跑通（`tauri build --bundles app` 产出 葫芦娃.app；`targets:"all"` 在 mac 上即 app+dmg）。
- identifier `com.gourdchat.app` 全程稳定（钥匙串条目、数据目录、升级兼容不受影响）。
- Keychain 后端已接（apple-native-keyring-store）；E2E 脚本可复用。
- 设置/日志/主题等产品化基建 Windows/macOS 共享。

**缺口与工作项**：
1. Apple Developer ID 证书 + notarytool 凭据（类似 Windows 签名的外部阻塞；公证需要 App 专用密码或 API Key）。
2. Universal Binary：rustup 安装 `aarch64-apple-darwin` + `x86_64-apple-darwin` target，CI 双架构构建 + `--target universal-apple-darwin`（或 lipo 合并）；tauri.conf 可加 `macOS.minimumSystemVersion`。
3. `macos-release.yml` 工作流：DMG 产物 + 公证 + staple + SHA256/发布说明（可复制 windows-release 结构）。
4. Gatekeeper/ quarantine 放行说明补进 `docs/安装说明.md`。
5. 真机验收清单（Intel + Apple Silicon 各一台：安装、登录、Keychain、SSE、IME、升级、卸载）。
6. 建议顺序：先解决签名证书采购（与 Windows 证书同批谈判），再落 CI；预计纯工程 1–2 天，证书周期为关键路径。