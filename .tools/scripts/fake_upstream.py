#!/usr/bin/env python3
"""Windows 真机验收用的假 OpenAI 上游（SSE 流式）。

监听 0.0.0.0:3399；new-api 测试渠道的 base_url 指向 http://192.168.128.1:3399
（Mac 的 VMPal 网关地址），Windows 客户端经 portproxy/localhost 登录后发起聊天，
由本服务返回流式回答，验证端到端 SSE、停止生成、usage 补全与计费落账路径。
仅测试用：不校验 key、不含任何真实凭据。

用法：python3 fake_upstream.py [port]
"""

import json
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 3399


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):  # 安静模式
        pass

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        try:
            body = json.loads(self.rfile.read(length) or b"{}")
        except Exception:
            body = {}
        model = body.get("model", "gpt-e2e")
        messages = body.get("messages", [])
        users = [m.get("content", "") for m in messages if m.get("role") == "user"]
        last = users[-1] if users else ""
        round_no = len(users)

        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-cache")
        self.end_headers()

        def chunk(delta, finish=None):
            payload = {
                "id": "fake-e2e",
                "object": "chat.completion.chunk",
                "created": int(time.time()),
                "model": model,
                "choices": [{"index": 0, "delta": delta, "finish_reason": finish}],
            }
            self.wfile.write(f"data: {json.dumps(payload, ensure_ascii=False)}\n\n".encode())
            self.wfile.flush()

        if last == "慢":
            # 模拟慢流：每 200ms 一段，共 20 秒（测试停止生成）
            for i in range(100):
                chunk({"content": f"{i} "})
                time.sleep(0.2)
        else:
            chunk({"role": "assistant", "reasoning_content": "想一想"})
            answer = f"第 {round_no} 轮：{last}"
            half = len(answer) // 2
            chunk({"content": answer[:half]})
            chunk({"content": answer[half:]})
            # usage：new-api 会在流式响应中补全计费所需用量
            chunk({}, finish="stop")
            payload = {
                "id": "fake-e2e",
                "object": "chat.completion.chunk",
                "created": int(time.time()),
                "model": model,
                "choices": [],
                "usage": {"prompt_tokens": 10, "completion_tokens": 20, "total_tokens": 30},
            }
            self.wfile.write(f"data: {json.dumps(payload)}\n\n".encode())
            self.wfile.flush()
        self.wfile.write(b"data: [DONE]\n\n")
        self.wfile.flush()

    def do_GET(self):
        if self.path == "/v1/models":
            data = {"object": "list", "data": [{"id": "gpt-e2e", "object": "model"}, {"id": "claude-e2e", "object": "model"}]}
            body = json.dumps(data).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_response(404)
            self.end_headers()


if __name__ == "__main__":
    server = ThreadingHTTPServer(("0.0.0.0", PORT), Handler)
    print(f"fake upstream listening on 0.0.0.0:{PORT}")
    server.serve_forever()