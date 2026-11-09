/** 长任务的取消接口（进度走事件 `job:progress`）。 */

import { call } from './ipc'

export interface JobProgress {
  id: string
  /** `backup` / `restore` / `scan` / `ai` */
  kind: string
  done: number
  /** 0 = 算不出总数（不确定进度）。 */
  total: number
  text: string
}

/** 取消一个正在跑的任务：后端在下一个检查点退出，不会把文件写到一半。 */
export const cancelJob = (id: string) => call<void>('cancel_job', { id })

/**
 * 任务 id 由前端生成。
 *
 * 顺序必须是「先有 id、再发请求」：等后端返回 id 时任务已经在跑了，
 * 那几秒里用户点「取消」就落空了。
 */
export function newJobId(): string {
  return `job-${Date.now().toString(16)}-${Math.random().toString(16).slice(2, 8)}`
}

/** 后端取消时返回的那句话（`jobs::CANCELLED`）。 */
export const CANCELLED = '已取消'

/** 这个错误是「用户点了取消」，不是失败 —— 别弹红条、别写 error 日志。 */
export function isCancelled(err: unknown): boolean {
  return err === CANCELLED || (err instanceof Error && err.message === CANCELLED)
}
