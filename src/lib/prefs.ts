/** 聊天偏好（设置页"聊天"一节）。非敏感，放 localStorage。 */

/** Enter 发送（默认开启，Shift+Enter 换行）。关闭后 Enter 换行、Ctrl/Cmd+Enter 发送，
 *  对中文输入法用户更友好。 */
const ENTER_TO_SEND_KEY = "gourdchat.enterToSend";

export function loadEnterToSend(): boolean {
  return localStorage.getItem(ENTER_TO_SEND_KEY) !== "0";
}

export function saveEnterToSend(enabled: boolean) {
  localStorage.setItem(ENTER_TO_SEND_KEY, enabled ? "1" : "0");
}