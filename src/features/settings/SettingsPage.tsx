import { useEffect, useState, type ReactNode } from "react";
import { Dialog } from "@/components/ui/dialog";
import { errorMessage, ipc, type AppInfo } from "@/lib/ipc";
import { formatQuota } from "@/lib/quota";
import { loadEnterToSend, saveEnterToSend } from "@/lib/prefs";
import { loadTheme, saveTheme, type Theme } from "@/lib/theme";
import { useAuth } from "@/stores/auth";
import { useModels } from "@/stores/models";
import { signOut } from "@/stores/session";

const THEME_LABELS: Record<Theme, string> = { system: "跟随系统", light: "浅色", dark: "深色" };
/** 反馈与更新入口指向客户端仓库；"检查更新" v1 打开下载页，不做自动更新 */
const FEEDBACK_URL = "https://github.com/mems-code/gourd-chat/issues";
const RELEASES_URL = "https://github.com/mems-code/gourd-chat/releases";

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-4 last:mb-0">
      <h3 className="mb-1.5 px-1 text-xs font-semibold text-muted-foreground">{title}</h3>
      <div className="divide-y divide-border rounded-lg border border-border">{children}</div>
    </section>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-3 px-3 py-2 text-sm">
      <span className="shrink-0 text-muted-foreground">{label}</span>
      <span className="min-w-0 truncate text-right">{children}</span>
    </div>
  );
}

function ActionButton({
  label,
  disabled,
  onClick,
  destructive,
}: {
  label: string;
  disabled?: boolean;
  onClick: () => void;
  destructive?: boolean;
}) {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onClick}
      className={
        destructive
          ? "rounded-md border border-destructive/40 px-2.5 py-1 text-sm text-destructive hover:bg-destructive/10 disabled:opacity-50"
          : "rounded-md border border-input px-2.5 py-1 text-sm hover:bg-muted disabled:opacity-50"
      }
    >
      {label}
    </button>
  );
}

/** 设置页（任务文档 Task 04 §3）：账户、设备、模型、外观、聊天、关于。只放普通用户用得到的选项。 */
export function SettingsPage({ open, onClose }: { open: boolean; onClose: () => void }) {
  const user = useAuth((s) => s.user);
  const status = useAuth((s) => s.status);
  const phase = useAuth((s) => s.phase);
  const refreshUser = useAuth((s) => s.refreshUser);
  const ids = useModels((s) => s.ids);
  const selected = useModels((s) => s.selected);
  const tokenName = useModels((s) => s.tokenName);
  const modelsError = useModels((s) => s.error);
  const modelsRefresh = useModels((s) => s.refresh);
  const [theme, setTheme] = useState<Theme>(loadTheme);
  const [enterToSend, setEnterToSend] = useState(loadEnterToSend);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [origin, setOrigin] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setNotice(null);
    void ipc.appInfo().then(setInfo).catch(() => setInfo(null));
    void ipc.serverGet().then(setOrigin).catch(() => setOrigin(null));
  }, [open]);

  async function act(fn: () => Promise<void>, okMessage: string) {
    setBusy(true);
    try {
      await fn();
      setNotice(okMessage);
    } catch (e) {
      setNotice(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog open={open} onClose={onClose} title="设置">
      <Section title="账户">
        <Row label="登录状态">{phase === "signed_in" ? "已登录" : "未登录"}</Row>
        <Row label="用户">{user ? `${user.display_name || user.username}（ID ${user.id}）` : "-"}</Row>
        <Row label="余额">{user ? formatQuota(user.quota, status) : "-"}</Row>
        <Row label="服务器">{origin ?? "未设置"}</Row>
        <div className="flex justify-end gap-2 px-3 py-2">
          <ActionButton label="刷新余额" disabled={busy || !user} onClick={() => void act(refreshUser, "余额已刷新")} />
          <ActionButton
            label="退出登录"
            destructive
            disabled={busy || phase !== "signed_in"}
            onClick={() =>
              void act(
                async () => {
                  await signOut();
                  onClose();
                },
                "已退出登录",
              )
            }
          />
        </div>
      </Section>

      <Section title="设备">
        <Row label="设备名称">{info?.device_name || "未知"}</Row>
        <Row label="本机令牌">{tokenName ?? (modelsError ? "准备失败" : "未准备")}</Row>
        <Row label="令牌状态">
          <span className={modelsError ? "text-destructive" : undefined}>{modelsError ?? "正常"}</span>
        </Row>
        <div className="flex justify-end px-3 py-2">
          <ActionButton
            label="重置本机令牌"
            disabled={busy || !user}
            onClick={() =>
              void act(
                async () => {
                  await ipc.relayReset();
                  await modelsRefresh();
                },
                "已重置，将从服务器重新获取",
              )
            }
          />
        </div>
      </Section>

      <Section title="模型">
        <div className="px-3 py-2 text-sm">
          <label className="mb-1 block text-muted-foreground" htmlFor="settings-default-model">
            默认模型
          </label>
          <select
            id="settings-default-model"
            className="h-8 w-full rounded-md border border-input bg-transparent px-2 text-sm"
            value={selected ?? ""}
            onChange={(e) => useModels.getState().select(e.target.value)}
            disabled={ids.length === 0}
          >
            {ids.length === 0 && <option value="">暂无可用模型</option>}
            {ids.map((id) => (
              <option key={id} value={id}>
                {id}
              </option>
            ))}
          </select>
          <p className="mt-1 text-xs text-muted-foreground">会话顶栏也可随时切换；新会话默认使用该模型</p>
        </div>
      </Section>

      <Section title="外观">
        <div className="flex gap-1.5 px-3 py-2">
          {(Object.keys(THEME_LABELS) as Theme[]).map((t) => (
            <button
              key={t}
              type="button"
              aria-pressed={theme === t}
              className={
                theme === t
                  ? "flex-1 rounded-md border border-primary bg-primary/10 px-2 py-1.5 text-sm text-primary"
                  : "flex-1 rounded-md border border-input px-2 py-1.5 text-sm hover:bg-muted"
              }
              onClick={() => {
                setTheme(t);
                saveTheme(t);
              }}
            >
              {THEME_LABELS[t]}
            </button>
          ))}
        </div>
      </Section>

      <Section title="聊天">
        <label className="flex cursor-pointer items-center gap-2 px-3 py-2 text-sm">
          <input
            type="checkbox"
            checked={enterToSend}
            onChange={(e) => {
              setEnterToSend(e.target.checked);
              saveEnterToSend(e.target.checked);
            }}
          />
          Enter 发送消息（关闭后用 Ctrl/Cmd+Enter 发送，Enter 换行，输入法组合更稳定）
        </label>
      </Section>

      <Section title="关于">
        <Row label="产品">葫芦娃</Row>
        <Row label="版本">{info?.version ?? "-"}</Row>
        <div className="flex flex-wrap justify-end gap-2 px-3 py-2">
          <ActionButton label="官网" onClick={() => void ipc.openWeb("/").catch(() => {})} />
          <ActionButton label="反馈" onClick={() => void ipc.openExternal(FEEDBACK_URL).catch(() => {})} />
          <ActionButton label="检查更新" onClick={() => void ipc.openExternal(RELEASES_URL).catch(() => {})} />
          <ActionButton label="日志目录" onClick={() => void ipc.openLogDir().catch(() => {})} />
        </div>
        <p className="px-3 pb-2 text-xs text-muted-foreground">
          诊断日志保存在本机日志目录（自动轮转、不含任何令牌或密码），反馈问题前可先查看。
        </p>
      </Section>

      {notice && <p className="mt-2 px-1 text-sm text-muted-foreground">{notice}</p>}
    </Dialog>
  );
}