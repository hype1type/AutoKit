/**
 * 共用右键菜单 `ContextMenu` 的多级子菜单。
 *
 * 线束图「改上级」按节点类型打了两层子菜单，这里守住递归渲染与叶子点击：
 * 根项 → 类型分组 → 具体节点，点最里层只触发一次 `pick`。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { nextTick } from 'vue'
import { afterEach, describe, expect, it } from 'vitest'

import ContextMenu from '../src/components/common/ContextMenu.vue'
import type { ContextMenuRow } from '../src/ui/contextMenu'

let mounted: ReturnType<typeof mount> | null = null

afterEach(() => {
  mounted?.unmount()
  mounted = null
  document.body.innerHTML = ''
})

const ITEMS: ContextMenuRow[] = [
  { kind: 'fit', label: '适应窗口' },
  {
    kind: 'reparent-menu',
    label: '改上级…',
    children: [
      { kind: 'reparent::', label: '作为起点（无上级）' },
      {
        kind: 'reparent-kind::接插件',
        label: '接插件',
        children: [{ kind: 'reparent::n-1', label: '顶灯 1' }]
      },
      {
        kind: 'reparent-kind::分支点',
        label: '分支点',
        children: [{ kind: 'reparent::n-2', label: '分支点 A' }]
      }
    ]
  }
]

function itemByText(root: ParentNode, text: string): HTMLElement {
  const item = [...root.querySelectorAll<HTMLElement>('.ctx .item')].find(
    (el) => el.querySelector('.label')?.textContent?.trim() === text
  )
  if (!item) throw new Error(`找不到菜单项：${text}`)
  return item
}

describe('ContextMenu 多级子菜单', () => {
  it('根项 → 类型分组 → 节点，逐层点击后从最里层发出 pick', async () => {
    mounted = mount(ContextMenu, {
      props: { open: true, x: 20, y: 20, items: ITEMS },
      global: { plugins: [ElementPlus] },
      attachTo: document.body
    })
    await nextTick()
    itemByText(document, '改上级…').click()
    await nextTick()
    const groups = document.querySelectorAll('.ctx.sub')
    expect(groups).toHaveLength(1)
    expect(groups[0].textContent).toContain('作为起点（无上级）')
    // 还有下一级的子菜单不能被 overflow:auto 裁掉，否则弹第三级时会冒出滚动条并裁切
    expect(groups[0].classList.contains('nested')).toBe(true)

    itemByText(groups[0], '接插件').click()
    await nextTick()
    const submenus = document.querySelectorAll<HTMLElement>('.ctx.sub')
    expect(submenus).toHaveLength(2)
    // 最末级（叶子）列表才允许滚动，源分组那层不再带 nested 的裁切容器
    expect(submenus[0].classList.contains('nested')).toBe(true)
    expect(submenus[1].classList.contains('nested')).toBe(false)
    // 每层子菜单宽度一致（不然子菜单会按最长文案自己撑开）
    expect([...submenus].every((el) => el.style.width === '196px')).toBe(true)
    const leaf = itemByText(document, '顶灯 1')
    leaf.click()
    await nextTick()
    expect(mounted.emitted('pick')).toEqual([['reparent::n-1']])
    expect(mounted.emitted('close')).toBeTruthy()
  })

  it('靠下条目的子菜单向上展开，避免超出窗口底边', async () => {
    const ITEMS_LONG: ContextMenuRow[] = [
      { kind: 'a', label: '适应窗口' },
      { kind: 'b', label: '居中显示' },
      { kind: 'c', label: '恢复位置' },
      {
        kind: 'reparent-menu',
        label: '改上级…',
        children: [{ kind: 'reparent::n-1', label: '顶灯 1' }]
      }
    ]
    mounted = mount(ContextMenu, {
      props: { open: true, x: 20, y: 20, items: ITEMS_LONG },
      global: { plugins: [ElementPlus] },
      attachTo: document.body
    })
    await nextTick()
    itemByText(document, '改上级…').click()
    await nextTick()
    const sub = document.querySelector('.ctx.sub')
    expect(sub?.classList.contains('up')).toBe(true)
  })
})
