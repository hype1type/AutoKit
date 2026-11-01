/**
 * invoke() 的唯一出口。
 *
 * 铁律（迁移文档 §1）：前端不复制业务逻辑 —— 解析、校验、计算、读写文件
 * 一律走 command 调 core。所以这里只做「转成 Promise」和「把错误变成人话」。
 */

import { invoke } from '@tauri-apps/api/core'

/** 调一个 Rust command。错误一律是后端给的字符串（`Result<T, String>`）。 */
export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return (await invoke(cmd, args)) as T
}

/** 把命令抛出的错误变成能直接显示在状态栏的一句话。 */
export function errorText(err: unknown): string {
  if (typeof err === 'string') return err
  if (err instanceof Error) return err.message
  if (err && typeof err === 'object' && 'message' in err) return String((err as { message: unknown }).message)
  return String(err)
}
