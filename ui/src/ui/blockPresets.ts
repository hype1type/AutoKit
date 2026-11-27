/**
 * 组预设的取用（选型 / 原理图 / 线束）。
 *
 * **内容只有一个来源**：core 的 `GroupPreset::sub_blocks()`，经命令
 * `block_presets` 出来。这里只做「拉一次、进程内缓存」——模板编辑器里
 * 每次切类型都发一次 IPC 没必要，而且弹窗来回切类型时还会抖。
 *
 * 为什么不把预设写在前端：加一个字段要改两处的话，迟早只改一处
 * （`BLOCK_KINDS` 就是这么翻的车，见 `block.rs` 顶部注释）。
 */
import type { BlockDef } from '../api/pages'
import { blockPresets } from '../api/pages'

let pending: Promise<BlockDef[]> | null = null

/** 三套预设（失败就当没有：加块照常，只是子块要自己填）。 */
export function groupPresets(): Promise<BlockDef[]> {
  if (!pending) {
    pending = blockPresets().catch(() => {
      // 失败了下次还能重试，别把空结果缓存一辈子
      pending = null
      return []
    })
  }
  return pending
}

/** 某个组类型（"选型" / "原理图" / "线束"）的出厂子字段。 */
export async function subsOf(kind: string): Promise<BlockDef[]> {
  const presets = await groupPresets()
  return presets.find((block) => block.类型 === kind)?.子块 ?? []
}
