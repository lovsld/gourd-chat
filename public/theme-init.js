// 防主题闪白：在主样式生效前应用深/浅模式。
// CSP 不允许内联脚本，所以放在独立文件里由 index.html 同步加载。
// 键名与取值必须与 src/lib/theme.ts 保持一致。
;(function () {
  try {
    var theme = localStorage.getItem("gourdchat.theme") || "system";
    var dark = theme === "dark" || (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
    document.documentElement.classList.toggle("dark", dark);
    document.documentElement.style.colorScheme = dark ? "dark" : "light";
  } catch (e) {
    /* 存储不可用时按浅色渲染 */
  }
})();