/**
 * 长任务的统一外壳：进度条 + 取消。
 *
 * 用法：
 * ```ts
 * const rows = await runJob('scan', '扫描未使用的图片…', (id) => scanOrphans(id))
 * ```
 * `run` 里把 `id` 传给后端命令；任务跑完（成功 / 失败 / 取消）这里自动收起进度条。
 *
 * 为什么用模块级状态而不是 pinia：进度每秒来几条，塞进 store 会触发整棵依赖树更新；
 * 而且它是「当前这一个任务」的临时态，没有跨页共享的必要。
 */
import { readonly, reactive } from 'vue'

import { cancelJob, newJobId, type JobProgress } from '../api/jobs'

interface JobState {
  job: JobProgress | null
  /** 已经点了取消，等后端在检查点退出。 */
  cancelling: boolean
}

const state = reactive<JobState>({ job: null, cancelling: false })

export const jobState = readonly(state)

let listening = false

async function ensureListener(): Promise<void> {
  if (listening) return
  listening = true
  try {
    const { listen } = await import('@tauri-apps/api/event')
    await listen<JobProgress>('job:progress', (event) => {
      // 只认当前任务的事件：上一条任务收尾时迟到的进度不该盖掉新的
      if (state.job && event.payload.id === state.job.id) {
        state.job = event.payload
      }
    })
  } catch {
    /* 纯前端 / 测试环境没有事件系统：任务照跑，只是没有进度条 */
  }
}

/**
 * 跑一个长任务。
 *
 * `title` 是还没收到第一条进度时显示的话，所以写「正在做什么」而不是「0%」。
 */
export async function runJob<T>(
  kind: string,
  title: string,
  run: (id: string) => Promise<T>
): Promise<T> {
  const id = newJobId()
  state.job = { id, kind, done: 0, total: 0, text: title }
  state.cancelling = false
  // 不 await：监听器是动态 import + IPC 注册，等它会把任务本身推迟几十毫秒，
  // 而且第一条进度晚到一点无所谓（界面上已经显示了标题）。
  void ensureListener()
  try {
    return await run(id)
  } finally {
    // 只收自己那一条：并发（理论上没有）时别把别人的进度条关掉
    if (state.job?.id === id) state.job = null
    state.cancelling = false
  }
}

/** 点「取消」：只置标志，不强杀 —— 后端在下一个检查点退出。 */
export async function cancelCurrentJob(): Promise<void> {
  const id = state.job?.id
  if (!id || state.cancelling) return
  state.cancelling = true
  try {
    await cancelJob(id)
  } catch {
    state.cancelling = false
  }
}

/** 进度百分比；`total = 0` 时返回 `null`（界面显示不确定进度）。 */
export function jobPercent(job: JobProgress | null): number | null {
  if (!job || job.total <= 0) return null
  return Math.min(100, Math.round((job.done / job.total) * 100))
}
