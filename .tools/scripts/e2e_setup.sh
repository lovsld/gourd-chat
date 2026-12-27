#!/usr/bin/env bash
# GourdChat 客户端 E2E 本地环境（补上历史上被测试注释引用、但从未提交进仓库的
# e2e_m2_setup.sh / e2e_m3_setup.sh 的作用）。
#
# 做什么：
#   1. 构建打了桌面端授权补丁的 new-api（web/dist 缺失时先构建前端）
#   2. 在 127.0.0.1:3300 用 SQLite 起一个全新实例（每次 start 都重建数据库）
#   3. 创建测试账号 gourd-e2e（额度 50,000,000，root 初始密码 123456）
#   4. 创建测试渠道：模型 gpt-e2e,claude-e2e，指向 127.0.0.1:3399
#      —— relay E2E 测试会在自己进程里起这个端口的假 OpenAI 上游
#
# 用法：
#   .tools/scripts/e2e_setup.sh start   # 构建 + 起服务 + 播种数据
#   .tools/scripts/e2e_setup.sh stop    # 停服务
#   .tools/scripts/e2e_setup.sh run     # start + 运行全部 E2E 测试
#   .tools/scripts/e2e_setup.sh seed    # 只对已运行的服务重新播种
#
# 环境变量覆盖：
#   NEWAPI_DIR   new-api 仓库路径（默认：本仓库同级的 ../new-api）
#   E2E_PORT     服务端口（默认 3300）
#   E2E_USER / E2E_PASS / E2E_ROOT_PASS  测试账号（默认 gourd-e2e / E2e-User-2026! / 123456）
#
# 注意：E2E 会读写本机真实钥匙串（service=gourdchat），测试自身负责清理。
set -euo pipefail

# 兼容性说明：环境变量默认值一律用 `if [ -z "${VAR:-}" ]` 形式，
# 不使用 ${VAR:-"嵌套引号"} 语法（macOS 自带 bash 3.2 与其他 shell 解析不一致，
# 曾在 set -u 下报 unbound variable）。脚本请用 bash 直接执行（shebang 已指定）。
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

if [ -z "${NEWAPI_DIR:-}" ]; then NEWAPI_DIR="$REPO_ROOT/../new-api"; fi
if [ -z "${E2E_PORT:-}" ]; then E2E_PORT=3300; fi
PORT="$E2E_PORT"
DATA_DIR="$SCRIPT_DIR/../e2e-data"
BIN="$DATA_DIR/new-api-server"
PID_FILE="$DATA_DIR/server.pid"
LOG="$DATA_DIR/server.log"
if [ -z "${E2E_USER:-}" ]; then E2E_USER=gourd-e2e; fi
if [ -z "${E2E_PASS:-}" ]; then E2E_PASS='E2e-User-2026!'; fi
if [ -z "${E2E_ROOT_PASS:-}" ]; then E2E_ROOT_PASS='E2e-Root-2026!'; fi
ORIGIN="http://127.0.0.1:$PORT"

# POST/GET 并断言 envelope success=true，输出 data 的 JSON
api() {
  local method="$1" path="$2" token="$3" body="${4:-}"
  local args=(-sf -X "$method" "$ORIGIN$path" -H 'Content-Type: application/json')
  [ -n "$token" ] && args+=(-H "Authorization: Bearer $token")
  [ -n "$body" ] && args+=(-d "$body")
  curl "${args[@]}" | python3 -c '
import json, sys
d = json.load(sys.stdin)
assert d.get("success"), d
print(json.dumps(d.get("data"), ensure_ascii=False))
'
}

build() {
  mkdir -p "$DATA_DIR"
  if [ ! -f "$NEWAPI_DIR/web/dist/index.html" ]; then
    echo "==> 构建 new-api 前端（web/dist 缺失）"
    (cd "$NEWAPI_DIR/web" && bun install && bun run build)
  fi
  echo "==> 构建 new-api（${NEWAPI_DIR}）"
  (cd "$NEWAPI_DIR" && go build -o "$BIN" .)
}

stop() {
  if [ -f "$PID_FILE" ]; then
    kill "$(cat "$PID_FILE")" 2>/dev/null || true
    rm -f "$PID_FILE"
  fi
  # 端口兜底：清掉上次异常残留的监听进程
  local pids
  pids="$(lsof -ti tcp:"$PORT" -sTCP:LISTEN 2>/dev/null || true)"
  [ -n "$pids" ] && kill $pids 2>/dev/null || true
}

start() {
  build
  stop
  rm -f "$DATA_DIR"/e2e.db*
  echo "==> 启动 new-api（SQLite，端口 ${PORT}）"
  # 本地测试实例关闭限流：E2E 全套在 1 秒内完成，会触发 Critical/Search/GlobalAPI
  # 限流（429 空响应体，web_login 的 JSON 解析直接 EOF）。仅影响本脚本启动的实例。
  PORT="$PORT" SQLITE_PATH="$DATA_DIR/e2e.db" SESSION_SECRET="gourd-e2e-local-session-secret" \
    CRITICAL_RATE_LIMIT_ENABLE=false SEARCH_RATE_LIMIT_ENABLE=false GLOBAL_API_RATE_LIMIT_ENABLE=false \
    nohup "$BIN" >"$LOG" 2>&1 &
  echo $! > "$PID_FILE"
  for i in $(seq 1 90); do
    curl -sf "$ORIGIN/api/status" >/dev/null 2>&1 && break
    sleep 1
    if [ "$i" = 90 ]; then echo "服务启动失败：$LOG"; exit 1; fi
  done
  seed
}

seed() {
  echo "==> 播种：首次初始化（全新数据库没有 root，走 /api/setup/ 向导）"
  local setup_status
  setup_status=$(curl -sf "$ORIGIN/api/setup" | python3 -c 'import json,sys; print(json.load(sys.stdin)["data"]["status"])')
  if [ "$setup_status" != "True" ]; then
    api POST /api/setup "" \
      "{\"username\":\"root\",\"password\":\"$E2E_ROOT_PASS\",\"confirmPassword\":\"$E2E_ROOT_PASS\",\"SelfUseModeEnabled\":false,\"DemoSiteEnabled\":false}" >/dev/null
  fi

  echo "==> 播种：root 登录"
  local root_token
  root_token=$(api POST /api/user/login "" "{\"username\":\"root\",\"password\":\"$E2E_ROOT_PASS\"}" \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["access_token"])')

  echo "==> 播种：测试账号 ${E2E_USER}（已存在则跳过创建）"
  api POST /api/user/ "$root_token" \
    "{\"username\":\"$E2E_USER\",\"password\":\"$E2E_PASS\",\"role\":1}" >/dev/null 2>&1 || true
  local user_id
  user_id=$(api GET "/api/user/search?keyword=$E2E_USER" "$root_token" | python3 -c '
import json, sys
data = json.load(sys.stdin)
items = data["items"] if isinstance(data, dict) else data
print(next(i["id"] for i in items if i["username"] == "'"$E2E_USER"'"))')
  api POST /api/user/manage "$root_token" \
    "{\"id\":$user_id,\"action\":\"add_quota\",\"mode\":\"override\",\"value\":50000000}" >/dev/null

  echo "==> 播种：测试渠道（gpt-e2e,claude-e2e -> 127.0.0.1:3399）"
  api POST /api/channel/ "$root_token" \
    '{"mode":"single","channel":{"name":"gourd-e2e","type":1,"key":"sk-e2e-fake","base_url":"http://127.0.0.1:3399","models":"gpt-e2e,claude-e2e","group":"default","status":1}}' >/dev/null

  echo "==> 播种：模型定价（ModelRatio 必须包含测试模型，否则中转报 400 has not been priced）"
  api PUT /api/option/ "$root_token" \
    '{"key":"ModelRatio","value":"{\"gpt-e2e\":1,\"claude-e2e\":1}"}' >/dev/null

  echo "E2E 环境就绪：${ORIGIN}，账号 $E2E_USER / ${E2E_PASS}"
}

# E2E 使用专用空密码测试钥匙串：登录钥匙串处于锁定状态时，非 GUI 会话（SSH、CI runner
# 等）无权弹出解锁框，任何钥匙串写入都会报 "User interaction is not allowed"（本机实测，
# 连 security add-generic-password 都失败）。测试钥匙串与真实凭据完全隔离（测试期间搜索
# 列表只含它，杜绝 fallthrough 到锁定的登录钥匙串），跑完恢复原默认钥匙串与搜索列表并
# 删除测试钥匙串。这是 GitHub Actions 在无头 macOS runner 上的同款做法。
E2E_KEYCHAIN="$HOME/Library/Keychains/gourdchat-e2e.keychain"

with_e2e_keychain() {
  local prev_default prev_list rc=0
  prev_default="$(security default-keychain -d user 2>/dev/null | tr -d '"' | xargs || true)"
  prev_list="$(security list-keychains -d user 2>/dev/null | tr -d '"' | xargs || true)"
  security create-keychain -p "" "$E2E_KEYCHAIN" >/dev/null 2>&1 || true
  security list-keychains -s "$E2E_KEYCHAIN" >/dev/null 2>&1 || rc=$?
  security default-keychain -s "$E2E_KEYCHAIN" >/dev/null 2>&1 || rc=$?
  security unlock-keychain -p "" "$E2E_KEYCHAIN" >/dev/null 2>&1 || rc=$?
  if [ "$rc" = 0 ]; then
    "$@" || rc=$?
  fi
  # 原列表为空格分隔路径（本机路径无空格，bash 3.2 下有意不加引号做分词）
  if [ -n "$prev_list" ]; then security list-keychains -s $prev_list >/dev/null 2>&1 || true; fi
  if [ -n "$prev_default" ]; then security default-keychain -s "$prev_default" >/dev/null 2>&1 || true; fi
  security delete-keychain "$E2E_KEYCHAIN" >/dev/null 2>&1 || true
  return $rc
}

run() {
  start
  cd "$REPO_ROOT/src-tauri"
  echo "==> 运行 E2E（专用测试钥匙串 + 本地 new-api）"
  with_e2e_keychain env \
    GOURDCHAT_E2E_SERVER="$ORIGIN" GOURDCHAT_E2E_USER="$E2E_USER" GOURDCHAT_E2E_PASS="${E2E_PASS}" \
    GOURDCHAT_E2E_ROOT_PASS="$E2E_ROOT_PASS" \
    cargo test e2e -- --ignored --test-threads=1
}

case "${1:-start}" in
  start) start ;;
  stop) stop ;;
  seed) seed ;;
  run) run ;;
  *) echo "用法: $0 start|stop|seed|run"; exit 1 ;;
esac