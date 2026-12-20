// 插件常用的交互动作：统一错误处理与 toast 反馈，避免各视图重复 try/catch 样板代码
import { api, errText } from "./api";
import { toast } from "./toast";

/** 复制文本到系统剪贴板并给出统一反馈；返回是否成功 */
export async function copyWithToast(text: string, successMessage = "已复制"): Promise<boolean> {
  try {
    await api.copyText(text);
    toast(successMessage, "success");
    return true;
  } catch (e) {
    toast(errText(e), "error");
    return false;
  }
}