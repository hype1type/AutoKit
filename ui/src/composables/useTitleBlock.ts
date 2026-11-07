/**
 * 「条目标题取自哪个块」——整页一个来源，存 `ui_extra.json` 的 `titleBlock:<页名>`。
 *
 * core 的 Template / UiState 都没有这个字段，塞进去会在下次保存时被丢掉，所以单独存。
 * 没配过就默认第一个「文字类」块，保证总有一个来源（标题是必填项）。
 *
 * 从 `PageView.vue` 提出来：它要读模板里的块清单，而块清单只能在 `payload` 到手之后
 * 才有 —— 这段的顺序敏感（先读盘、再挑来源、再拿它算标题），留在视图里容易被
 * 别处的 `await` 插进来。
 */
import { computed, ref } from 'vue'

import type { BlockDef, Entry } from '../api/pages'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { TITLE_EXCLUDED } from '../ui/blockKinds'
import { titleFromBlock } from '../ui/entryTitle'
import { useAppStore } from '../stores/app'
import { toastError } from '../ui/feedback'

export function useTitleBlock(pageName: () => string, blocks: () => BlockDef[]) {
  const app = useAppStore()

  const titleBlock = ref('')
  const titleKey = computed(() => `titleBlock:${pageName()}`)
  /** 能当标题来源的块（图片 / 复制 / 脚本 / CATIA宏这类不算）。 */
  const titleCandidates = computed(() =>
    blocks().filter((block) => !TITLE_EXCLUDED.includes(block.类型))
  )

  /**
   * 读回上次的选择；存的块已经不在模板里了就退回默认。
   *
   * 读盘失败也走默认 —— 少一个偏好，不该让整页读不出来。
   */
  async function loadTitleBlock() {
    const candidates = titleCandidates.value
    try {
      const saved = await uiExtraGet<string>(titleKey.value)
      if (saved && candidates.some((block) => block.键 === saved)) {
        titleBlock.value = saved
        return
      }
    } catch {
      /* 读不到就走默认 */
    }
    const fallback = candidates[0]?.键 ?? ''
    titleBlock.value = fallback
    if (fallback) void uiExtraSet(titleKey.value, fallback)
  }

  async function pickTitleBlock(key: string) {
    titleBlock.value = key
    try {
      await uiExtraSet(titleKey.value, key)
      app.setStatus(`条目标题改为取自「${key}」`, 'ok')
    } catch (err) {
      toastError(err, '保存标题来源失败')
    }
  }

  /** 按当前来源算这一条的标题；没配来源或块里没内容返回空串。 */
  function titleFrom(entry: Entry): string {
    return titleFromBlock(entry, titleBlock.value)
  }

  return { titleBlock, titleCandidates, loadTitleBlock, pickTitleBlock, titleFrom }
}
