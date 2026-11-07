/**
 * 选型夹（目录页左栏上半截）的状态。
 *
 * 从 `CatalogView.vue` 拆出来的：它自己有一份列表、一份「编号 → 三段候选」的缓存，
 * 还要在增删之后报状态栏。留在视图里时，视图既管目录又管选型夹，改一边容易碰到另一边。
 *
 * 这里**只持状态和请求**，判定规则在 `ui/catalogPick.ts`（`modelOf` / `prunePicks` 等）。
 * `rows` 用 getter 传：搜索、刷新之后目录会整个换掉，选型夹要看到的是新的那份。
 */
import { computed, ref } from 'vue'

import { pickOptions, type CatalogRow, type PickOptions } from '../api/catalog'
import { copyText } from '../api/clipboard'
import { useAppStore } from '../stores/app'
import { toastError, toastOk } from '../ui/feedback'
import { pickListText, prunePicks, type PickItem } from '../ui/catalogPick'

const EMPTY: PickOptions = { sizes: [], materials: [], surfaces: [] }

export function useCatalogPick(options: { rows: () => readonly CatalogRow[] }) {
  const app = useAppStore()
  const picks = ref<PickItem[]>([])
  /** 编号 → 三段候选（规格表 + 材料/表面处理常量表），按需取一次。 */
  const cache = ref<Record<string, PickOptions>>({})

  const codes = computed(() => picks.value.map((item) => item.code))
  const set = computed(() => new Set(codes.value))

  function optionsOf(code: string): PickOptions {
    return cache.value[code] ?? EMPTY
  }

  /** 三段候选：规格来自规格表 key 列，材料 / 表面处理来自 core 的常量表。 */
  async function loadOptions(code: string) {
    if (cache.value[code]) return
    try {
      const loaded = await pickOptions(code)
      cache.value = { ...cache.value, [code]: loaded }
    } catch {
      // 取不到候选也还能手打（下拉是 allow-create），所以静默降级
      cache.value = { ...cache.value, [code]: EMPTY }
    }
  }

  /** 勾上 / 取消（列表的复选框和右键菜单都走这里）。 */
  async function toggle(code: string) {
    const index = picks.value.findIndex((item) => item.code === code)
    if (index >= 0) {
      picks.value.splice(index, 1)
    } else {
      const name = options.rows().find((row) => row.code === code)?.name ?? ''
      picks.value.push({ code, name, size: '', material: '', surface: '' })
      void loadOptions(code)
    }
    app.setStatus(`选型夹：${picks.value.length} 条`)
  }

  function clear() {
    picks.value = []
  }

  /** 丢掉指向已不存在编号的那些（换过数据目录）。 */
  function prune() {
    picks.value = prunePicks(picks.value, options.rows())
  }

  /** 复制清单：一行一个「完整型号<Tab>产品名称」，粘进 Excel 正好两列。 */
  async function copy() {
    if (picks.value.length === 0) return
    try {
      await copyText(pickListText(picks.value))
      toastOk(`已复制 ${picks.value.length} 条选型清单`)
    } catch (err) {
      toastError(err, '复制失败')
    }
  }

  return { picks, codes, set, optionsOf, loadOptions, toggle, clear, prune, copy }
}
