/** 外观主题：跟随系统 / 浅色 / 深色。非敏感偏好，放 localStorage（与 lastModel、efforts 一致）。
 * 防闪白：index.html 里有一段在样式生效前读取同一键名的小脚本，两处键名必须一致。 */
export type Theme = "system" | "light" | "dark";

const THEME_KEY = "gourdchat.theme";

export function loadTheme(): Theme {
  const v = localStorage.getItem(THEME_KEY);
  return v === "light" || v === "dark" ? v : "system";
}

function prefersDark(): boolean {
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

export function applyTheme(theme: Theme) {
  const dark = theme === "dark" || (theme === "system" && prefersDark());
  document.documentElement.classList.toggle("dark", dark);
  document.documentElement.style.colorScheme = dark ? "dark" : "light";
}

export function saveTheme(theme: Theme) {
  localStorage.setItem(THEME_KEY, theme);
  applyTheme(theme);
}

/** 应用启动时调用一次；跟随系统模式下响应系统主题变化 */
export function initTheme() {
  applyTheme(loadTheme());
  window
    .matchMedia("(prefers-color-scheme: dark)")
    .addEventListener("change", () => {
      if (loadTheme() === "system") applyTheme("system");
    });
}