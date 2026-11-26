/**
 * 条目右键菜单（`EntryMenu.vue`）。
 *
 * 守的是「结构」和「键盘」——这两样坏了不会报错：
 * 1. 分组收进子菜单，组再多顶层也只有 6–7 项（以前是全铺开，一屏放不下）；
 * 2. 「拖动条目可调整顺序」这种不可点的提示不占菜单位；
 * 3. 多选时删除文案写明条数；
 * 4. ↑↓ / → / Enter / Esc 真的能走完整条路径（菜单里标了快捷键，就得按得动）。
 *
 * 菜单 `teleport` 到 body，所以断言用 `document` 查，不用 `wrapper.find`。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { nextTick } from 'vue'
import { afterEach, describe, expect, it } from 'vitest'

import type { Entry } from '../src/api/pages'
import type { GroupTreeNode } from '../src/ui/groupTree'

const { default: EntryMenu } = await import('../src/components/pages/EntryMenu.vue')

let mounted: ReturnType<typeof mount> | null = null

afterEach(() => {
  mounted?.unmount()
  mounted = null
  document.body.innerHTML = ''
})

function entry(id: string, 标题 = '前围板'): Entry {
  return { id, 标题, 块: {}, 更新时间: '' }
}

function node(
  id: string,
  name: string,
  depth: number,
  children: GroupTreeNode<Entry>[] = []
): GroupTreeNode<Entry> {
  return { id, name, depth, entries: [], children, total: 0 }
}

const GROUPS = [
  node('g1', '第一批', 1, [node('g2', '支架', 2)]),
  node('g3', '第二批', 1),
  node('', '', 1)
]

async function mountMenu(patch: Record<string, unknown> = {}) {
  mounted = mount(EntryMenu as never, {
    attachTo: document.body,
    props: {
      menu: { entry: entry('e1'), x: 40, y: 40 },
      groups: GROUPS,
      currentGroup: 'g2',
      selectedCount: 0,
      ...patch
    } as never,
    global: { plugins: [ElementPlus] }
  })
  await nextTick()
  return mounted
}

function topItems(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>('.ctx > .item'))
}

function labels(): string[] {
  return topItems().map((item) => item.querySelector('.label')!.textContent!.trim())
}

function subItems(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>('.ctx.sub .item'))
}

async function click(element: Element | undefined) {
  element?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
  await nextTick()
  await nextTick()
}

async function press(key: string) {
  window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }))
  await nextTick()
  await nextTick()
}

describe('EntryMenu 结构', () => {
  it('顶层就 7 项，分组不铺在顶层', async () => {
    await mountMenu()
    expect(labels()).toEqual(['查看', '编辑', '复制', '归入分组', '导出这一条…', '历史记录…', '删除…'])
    expect(document.body.textContent).not.toContain('拖动条目可调整顺序')
    expect(document.body.textContent).not.toContain('归入「第一批」')
  })

  it('多选时头部写已选条数，删除文案跟着变', async () => {
    await mountMenu({ selectedCount: 3 })
    expect(document.querySelector('.ctx-head')!.textContent).toContain('已选 3 条')
    expect(document.body.textContent).toContain('删除所选的 3 条')
  })

  it('子菜单默认不展开；点「归入分组」才出来，当前组是禁用的', async () => {
    await mountMenu()
    expect(document.querySelector('.ctx.sub')).toBeNull()

    await click(topItems()[3])

    expect(document.querySelector('.ctx.sub')).not.toBeNull()
    const texts = subItems().map((item) => item.textContent!.trim())
    expect(texts).toContain('第一批')
    expect(texts).toContain('支架')
    expect(texts).toContain('新建组…')
    expect(texts).toContain('移出分组')
    const current = subItems().find((item) => item.textContent!.trim() === '支架')!
    expect(current.classList.contains('disabled')).toBe(true)
  })

  it('点子菜单里的组抛 group:<id>，不是组名', async () => {
    const wrapper = await mountMenu()
    await click(topItems()[3])
    const item = subItems().find((candidate) => candidate.textContent!.trim() === '第一批')
    await click(item)
    expect(wrapper.emitted('act')![0]).toEqual(['group:g1'])
    expect(wrapper.emitted('close')).toBeTruthy()
  })

  it('复制子菜单：复制标题 / JSON / 创建副本', async () => {
    const wrapper = await mountMenu()
    await click(topItems()[2])
    expect(subItems().map((item) => item.textContent!.trim())).toEqual([
      '复制标题',
      '复制为 JSON',
      '创建副本'
    ])
    await click(subItems()[0])
    expect(wrapper.emitted('act')![0]).toEqual(['copy-title'])
  })

  it('菜单没开时什么都不渲染', async () => {
    await mountMenu({ menu: null })
    expect(document.querySelector('.ctx')).toBeNull()
  })
})

describe('EntryMenu 键盘', () => {
  it('↓ 移动高亮，Enter 执行', async () => {
    const wrapper = await mountMenu()
    await press('ArrowDown')
    expect(topItems()[1].classList.contains('active')).toBe(true)
    await press('Enter')
    expect(wrapper.emitted('act')![0]).toEqual(['edit'])
  })

  it('→ 展开子菜单，← 收起', async () => {
    await mountMenu()
    await press('ArrowDown')
    await press('ArrowDown')
    await press('ArrowDown')
    expect(topItems()[3].classList.contains('active')).toBe(true)

    await press('ArrowRight')
    expect(document.querySelector('.ctx.sub')).not.toBeNull()

    await press('ArrowLeft')
    expect(document.querySelector('.ctx.sub')).toBeNull()
  })

  it('Esc 先收子菜单，再按一次才关整个菜单', async () => {
    const wrapper = await mountMenu()
    await press('ArrowDown')
    await press('ArrowDown')
    await press('ArrowDown')
    await press('ArrowRight')
    await press('Escape')
    expect(document.querySelector('.ctx.sub')).toBeNull()
    expect(wrapper.emitted('close')).toBeUndefined()

    await press('Escape')
    expect(wrapper.emitted('close')).toBeTruthy()
  })
})
