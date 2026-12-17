/**
 * 长任务外壳：进度、取消、收尾。
 *
 * 重点钉两件容易错的事：
 *  - 任务结束必须把进度条收掉（否则界面上永远挂着一条 100%）；
 *  - 取消只发一次（连点「取消」不该连发命令）。
 */
import { describe, expect, it, vi, beforeEach } from 'vitest'

const cancelJob = vi.fn(async (_id: string) => {})
let seq = 0

vi.mock('../src/api/jobs', () => ({
  cancelJob: (id: string) => cancelJob(id),
  newJobId: () => `job-test-${++seq}`,
  CANCELLED: '已取消',
  isCancelled: () => false
}))

const { runJob, cancelCurrentJob, jobPercent, jobState } = await import(
  '../src/composables/useJob'
)

beforeEach(() => {
  cancelJob.mockClear()
})

describe('jobPercent', () => {
  it('算不出总数时返回 null（界面显示不确定进度）', () => {
    expect(jobPercent({ id: 'a', kind: 'scan', done: 0, total: 0, text: '' })).toBeNull()
  })

  it('正常按比例算，并夹在 100 以内', () => {
    expect(jobPercent({ id: 'a', kind: 'backup', done: 5, total: 10, text: '' })).toBe(50)
    expect(jobPercent({ id: 'a', kind: 'backup', done: 20, total: 10, text: '' })).toBe(100)
  })

  it('没有任务时也是 null', () => {
    expect(jobPercent(null)).toBeNull()
  })
})

describe('runJob', () => {
  it('跑的时候有进度条，跑完收掉', async () => {
    let during: string | null = null
    const value = await runJob('scan', '扫描中…', async (id) => {
      during = jobState.job?.id ?? null
      return id
    })
    expect(value).toBe('job-test-1')
    expect(during).toBe('job-test-1')
    expect(jobState.job).toBeNull()
  })

  it('失败也要收掉进度条（否则界面上永远挂着一条）', async () => {
    await expect(
      runJob('scan', '扫描中…', async () => {
        throw new Error('boom')
      })
    ).rejects.toThrow('boom')
    expect(jobState.job).toBeNull()
  })

  it('连点取消只发一次命令', async () => {
    await runJob('backup', '备份中…', async () => {
      await cancelCurrentJob()
      await cancelCurrentJob()
      expect(cancelJob).toHaveBeenCalledTimes(1)
    })
  })
})
