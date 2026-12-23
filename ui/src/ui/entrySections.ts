/**
 * 条目页「分节记录纸」的字段分节（纯函数）。
 *
 * 模板里没有配分组时，按块类型归到「基本信息 / 内容记录 / 现场附件 / 表格与清单」，
 * 让字段多的记录单有稳定的阅读顺序；模板里明确配了分组的，就按配置的分组走，
 * 不覆盖用户的意图。分类与顺序都在这里，`EntryForm` 只负责画。
 */
import type { BlockDef } from '../api/pages'

export interface EntrySection {
  key: string
  title: string
  hint: string
  blocks: BlockDef[]
}

type Bucket = 'basic' | 'body' | 'attach' | 'data'

const BUCKET_ORDER: Bucket[] = ['basic', 'body', 'attach', 'data']

function bucketOf(kind: string): Bucket | null {
  if (kind === '分隔线') return null
  if (kind === '图片' || kind === '附件') return 'attach'
  if (kind === '长文本' || kind === '小标题') return 'body'
  if (kind === '表格' || kind === 'BOM清单' || kind === '三维线束') return 'data'
  return 'basic'
}

function blockName(block: BlockDef): string {
  return block.显示名 || block.键
}

function hintOf(blocks: BlockDef[], fallback: string): string {
  const names = blocks.map(blockName).filter(Boolean)
  if (names.length === 0) return fallback
  return names.slice(0, 3).join('、') + (names.length > 3 ? ' 等' : '')
}

/**
 * 按模板块生成分节。
 *
 * 规则：
 * 1. 任何一个块写了 `分组` → 按分组名原序分节（空组归到「基本信息」）；
 * 2. 全部未分组 → 按类型分桶，桶之间顺序固定为 基本 / 内容 / 附件 / 数据；
 *    桶内保持模板原顺序，空桶不出现；
 * 3. 分隔线不进分节（与 `EntryForm` 原来的分组逻辑一致）。
 */
export function buildEntrySections(blocks: BlockDef[]): EntrySection[] {
  const visible = blocks.filter((block) => block.类型 !== '分隔线')
  if (visible.length === 0) return []

  const hasExplicitGroup = visible.some((block) => (block.分组 || '').trim() !== '')
  if (hasExplicitGroup) {
    const map = new Map<string, BlockDef[]>()
    for (const block of visible) {
      const name = (block.分组 || '').trim() || '基本信息'
      const list = map.get(name)
      if (list) list.push(block)
      else map.set(name, [block])
    }
    return [...map.entries()].map(([name, list]) => ({
      key: `group:${name}`,
      title: name,
      hint: hintOf(list, `${list.length} 个字段`),
      blocks: list
    }))
  }

  const checkLike = visible.some((block) => /检查|检验|巡检|测试/.test(blockName(block)))
  const titles: Record<Bucket, { title: string; fallback: string }> = {
    basic: { title: '基本信息', fallback: '基础字段与关键信息' },
    body: {
      title: checkLike ? '检查内容' : '内容记录',
      fallback: checkLike ? '检查记录与说明' : '文字记录与补充说明'
    },
    attach: { title: '现场附件', fallback: '图片与相关附件' },
    data: { title: '表格与清单', fallback: '表格与明细数据' }
  }

  const buckets = new Map<Bucket, BlockDef[]>()
  for (const block of visible) {
    const bucket = bucketOf(block.类型)
    if (!bucket) continue
    const list = buckets.get(bucket)
    if (list) list.push(block)
    else buckets.set(bucket, [block])
  }

  return BUCKET_ORDER.filter((bucket) => (buckets.get(bucket)?.length ?? 0) > 0).map((bucket) => {
    const list = buckets.get(bucket) as BlockDef[]
    return {
      key: bucket,
      title: titles[bucket].title,
      hint: hintOf(list, titles[bucket].fallback),
      blocks: list
    }
  })
}
