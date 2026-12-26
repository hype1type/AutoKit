/**
 * 拆分出来的四个目录页组件的「接线」冒烟（§5.4：只验 props / 事件 / v-model）。
 *
 * 拆分的风险不在逻辑（`ui/catalogPick.ts` 和 `useCatalogPick` 的用例已经钉住），
 * 而在接线：props 名、事件名对不上，编译期查不出来，运行时才炸。所以这里挂真的
 * Element Plus，只点几下、看事件有没有正确冒出去。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'

import type { CatalogDetail, CatalogRow } from '../src/api/catalog'
import type { GroupContext } from '../src/api/catalogGroup'
import type { PickItem } from '../src/ui/catalogPick'

const { default: CatalogList } = await import('../src/components/catalog/CatalogList.vue')
const { default: CatalogDetailPane } = await import('../src/components/catalog/CatalogDetail.vue')
const { default: PickTray } = await import('../src/components/catalog/PickTray.vue')
const { default: RowMenu } = await import('../src/components/catalog/RowMenu.vue')

afterEach(() => {
  document.body.innerHTML = ''
})

function row(code: string, patch: Partial<CatalogRow> = {}): CatalogRow {
  return {
    code,
    name: `名称${code}`,
    standard: '',
    remark: '',
    page: 0,
    group: '',
    category: code.charAt(1),
    slots: [true, true, true],
    ...patch
  }
}

function mountIn(component: unknown, props: Record<string, unknown>) {
  return mount(component as never, {
    props: props as never,
    global: { plugins: [ElementPlus, createPinia()] }
  })
}

const NO_OPTIONS = { sizes: [], materials: [], surfaces: [] }

describe('CatalogList', () => {
  const rows = [row('Q1001'), row('Q1002', { slots: [true, false, false] })]

  function mountList(picked: string[] = []) {
    return mountIn(CatalogList, {
      rows,
      total: 2,
      missing: 1,
      pickedCount: picked.length,
      filter: 'all',
      slotNames: ['标准件', '技术条件', '规格'],
      active: 'Q1001',
      pickedCodes: new Set(picked)
    })
  }

  it('按传进来的行渲染，当前行有 active 标记', () => {
    const wrapper = mountList()
    const rendered = wrapper.findAll('.row')
    expect(rendered).toHaveLength(2)
    expect(wrapper.find('.row.active').text()).toContain('Q1001')
    expect(wrapper.find('.seg').text().replace(/\s+/g, '')).toContain('全部2')
  })

  it('点行 → select；点勾选泡 → toggle-pick（不连带选中）', async () => {
    const wrapper = mountList()
    await wrapper.findAll('.row')[1].trigger('click')
    expect(wrapper.emitted('select')?.[0]).toEqual(['Q1002'])
    await wrapper.findAll('.row')[0].find('.c-check').trigger('click')
    expect(wrapper.emitted('toggle-pick')?.[0]).toEqual(['Q1001'])
    // 勾选框上的 @click.stop 必须挡住行上的 click
    expect(wrapper.emitted('select')).toHaveLength(1)
  })

  it('右键 → menu，带着行和坐标', async () => {
    const wrapper = mountList()
    await wrapper.findAll('.row')[0].trigger('contextmenu')
    const [payload] = wrapper.emitted('menu')?.[0] ?? []
    expect((payload as CatalogRow).code).toBe('Q1001')
  })

  it('双击 → preview（看大图用的是父组件里当前选中的那一条）', async () => {
    const wrapper = mountList()
    await wrapper.findAll('.row')[0].trigger('dblclick')
    expect(wrapper.emitted('preview')).toHaveLength(1)
  })

  it('点空白处 → blank（父组件顺手关右键菜单）', async () => {
    const wrapper = mountList()
    await wrapper.find('.list').trigger('click')
    expect(wrapper.emitted('blank')).toHaveLength(1)
  })

  it('筛子改动从筛选胶囊落成 update:filter', async () => {
    const wrapper = mountList()
    const buttons = wrapper.findAll('.seg button')
    expect(buttons.map((item) => item.text().replace(/\s+/g, ''))).toEqual([
      '全部2',
      '缺图1',
      '选型0'
    ])
    await buttons[1].trigger('click')
    expect(wrapper.emitted('update:filter')?.[0]).toEqual(['missing'])
  })

  it('筛完没有行时给空状态，不是一片空白', () => {
    const wrapper = mountIn(CatalogList, {
      rows: [],
      total: 2,
      missing: 1,
      pickedCount: 0,
      filter: 'picked',
      slotNames: ['标准件', '技术条件', '规格'],
      active: '',
      pickedCodes: new Set()
    })
    expect(wrapper.text()).toContain('没有符合筛选的编号')
  })
})

describe('PickTray', () => {
  const picks: PickItem[] = [
    { code: 'Q1001', name: '六角螺栓', size: '1016', material: 'T13', surface: 'F61' },
    { code: 'Q1002', name: '垫圈', size: '', material: '', surface: '' }
  ]

  function mountTray() {
    return mountIn(PickTray, { picks, ratio: 0.4, optionsOf: () => NO_OPTIONS })
  }

  it('型号按三段代号拼出来，条数写在标题上', () => {
    const wrapper = mountTray()
    expect(wrapper.text()).toContain('选型夹 2 条')
    expect(wrapper.text()).toContain('Q10011016T13F61')
    // 没填代号的只剩编号
    expect(wrapper.findAll('.pick-line1 .model')[1].text()).toBe('Q1002')
  })

  it('点型号 → select；点 × → remove', async () => {
    const wrapper = mountTray()
    await wrapper.findAll('.pick-line1 .model')[0].trigger('click')
    expect(wrapper.emitted('select')?.[0]).toEqual(['Q1001'])
    await wrapper.findAll('.pick-line1 .el-button')[0].trigger('click')
    expect(wrapper.emitted('remove')?.[0]).toEqual(['Q1001'])
  })

  it('头部三个按钮分别是 复制清单 / 清空 / 收起', async () => {
    const wrapper = mountTray()
    const buttons = wrapper.findAll('.pick-head .el-button')
    expect(buttons.map((item) => item.text())).toEqual(['复制清单', '清空', '收起'])
    await buttons[0].trigger('click')
    await buttons[1].trigger('click')
    await buttons[2].trigger('click')
    expect(wrapper.emitted('copy')).toHaveLength(1)
    expect(wrapper.emitted('clear')).toHaveLength(1)
    expect(wrapper.emitted('close')).toHaveLength(1)
  })

  it('拖下边界时发 update:ratio，松手才发 commit', async () => {
    const wrapper = mountTray()
    await wrapper.find('.pick-drag').trigger('mousedown', { clientY: 100 })
    // jsdom 里容器高度量出来是 0，比例只能落到上限；这里只验「有没有发出去」
    window.dispatchEvent(new MouseEvent('mousemove', { clientY: 140 }))
    await nextTick()
    expect(wrapper.emitted('update:ratio')?.at(-1)).toEqual([0.75])
    expect(wrapper.emitted('commit')).toBeUndefined()
    window.dispatchEvent(new MouseEvent('mouseup'))
    await nextTick()
    expect(wrapper.emitted('commit')?.at(-1)).toEqual([0.4])
  })
})

describe('CatalogDetail', () => {
  const detail = {
    row: row('Q1001', { name: '六角螺栓', page: 12, standard: 'GB/T 5782', remark: '常用' }),
    spec: {
      partKey: 'Q1001',
      sizeCode: '1016',
      segments: {},
      summary: '',
      checkStatus: '符合',
      checkText: '三段代号都能在规格表里找到',
      found: true,
      empty: false
    },
    sources: {},
    hasFile: [true, false, false],
    borrowed: ['Q1002'],
    tableSource: 'Q1003'
  } as unknown as CatalogDetail

  const group: GroupContext = {
    code: 'Q1001',
    group: 'P12',
    members: ['Q1001', 'Q1002'],
    manual: false,
    shares: {}
  }

  function mountDetail(
    patch: {
      detail?: CatalogDetail | null
      group?: GroupContext | null
      picked?: boolean
      canCrop?: boolean
    } = {}
  ) {
    return mountIn(CatalogDetailPane, {
      detail: patch.detail === undefined ? detail : patch.detail,
      group: patch.group === undefined ? group : patch.group,
      active: 'Q1001',
      slotNames: ['标准件', '技术条件', '规格'],
      loading: false,
      picked: patch.picked ?? false,
      canCrop: patch.canCrop
    })
  }

  it('标题行带页次 / 分组 / 手动分组标记', () => {
    const wrapper = mountDetail()
    expect(wrapper.find('.code').text()).toBe('Q1001')
    expect(wrapper.text()).toContain('页次 12')
    expect(wrapper.text()).toContain('分组 P12')
    expect(wrapper.text()).not.toContain('手动分组')
  })

  it('挂图状态按 hasFile 标已挂 / 缺图', () => {
    const wrapper = mountDetail()
    const rows = wrapper.findAll('.st-row').map((item) => item.text().replace(/\s+/g, ''))
    expect(rows).toEqual(['标准件已挂', '技术条件缺图', '规格缺图'])
  })

  it('选型按钮跟着 picked 变，点了发 toggle-pick', async () => {
    const single = mountDetail()
    expect(single.find('.pick-toggle').text()).toContain('加入选型夹')
    await single.find('.pick-toggle').trigger('click')
    expect(single.emitted('toggle-pick')).toHaveLength(1)
    const picked = mountDetail({ picked: true })
    expect(picked.find('.pick-toggle').text()).toContain('已加入选型')
  })

  it('检查器里的操作按钮各自发对应事件', async () => {
    const wrapper = mountDetail()
    const byText = (label: string) =>
      wrapper.findAll('.el-button').find((item) => item.text() === label)
    for (const [label, event] of [
      ['框选裁剪', 'crop'],
      ['PDF 取图', 'pdf'],
      ['交换槽位', 'swap'],
      ['打开文件夹', 'folder'],
      ['刷新', 'refresh']
    ] as const) {
      await byText(label)?.trigger('click')
      expect(wrapper.emitted(event)).toHaveLength(1)
    }
  })

  it('canCrop=false 时隐藏「框选裁剪」，其它操作保留', () => {
    const wrapper = mountDetail({ canCrop: false })
    const labels = wrapper.findAll('.el-button').map((item) => item.text())
    expect(labels).not.toContain('框选裁剪')
    expect(labels).toContain('交换槽位')
    expect(labels).toContain('刷新')
  })

  it('借用来源和规格核对说明都显示出来', () => {
    const wrapper = mountDetail()
    expect(wrapper.text()).toContain('借用来源：表/图借自 Q1002')
    expect(wrapper.text()).toContain('规格核对说明：三段代号都能在规格表里找到')
  })

  it('同组编号点了 → jump；当前那条也能点（父组件自己会忽略）', async () => {
    const wrapper = mountDetail()
    const members = wrapper.findAll('.member-btn')
    expect(members.map((item) => item.text())).toEqual(['Q1001', 'Q1002'])
    expect(members[0].classes()).toContain('current')
    // 这一组的数据来自 Q1003（tableSource），它不在成员里，只影响标记
    await members[1].trigger('click')
    expect(wrapper.emitted('jump')?.[0]).toEqual(['Q1002'])
  })

  it('「整组用本编号」只在多成员时出现，点了发 share', async () => {
    const single = mountDetail({ group: { ...group, members: ['Q1001'] } })
    expect(single.text()).not.toContain('整组用本编号')
    const multi = mountDetail()
    const share = multi.findAll('.el-button').find((item) => item.text() === '整组用本编号')
    expect(share).toBeTruthy()
    await share?.trigger('click')
    expect(multi.emitted('share')).toHaveLength(1)
  })

  it('点「编辑条目」发的是行数据，不是整份详情', async () => {
    const wrapper = mountDetail()
    const edit = wrapper.findAll('.el-button').find((item) => item.text() === '编辑条目')
    await edit?.trigger('click')
    expect(wrapper.emitted('edit')?.[0]).toEqual([detail.row])
  })

  it('没选中 / 读取中各有自己的占位文案', () => {
    expect(mountDetail({ detail: null }).text()).toContain('从左边的目录里挑一个编号')
    const loading = mountIn(CatalogDetailPane, {
      detail: null,
      group: null,
      active: '',
      slotNames: ['标准件', '技术条件', '规格'],
      loading: true,
      picked: false
    })
    expect(loading.text()).toContain('读取中')
  })
})

describe('RowMenu', () => {
  function clickItem(index: number) {
    const items = document.body.querySelectorAll('.ctx li:not(.sep)')
    ;(items[index] as HTMLElement).click()
  }

  it('没开菜单时什么都不渲染', () => {
    mountIn(RowMenu, { menu: null, picked: false, pickedCount: 0 })
    expect(document.body.querySelector('.ctx')).toBeNull()
  })

  it('菜单文案跟着「在不在选型夹」变，点了发 act', async () => {
    const wrapper = mountIn(RowMenu, {
      menu: { row: row('Q1001'), x: 20, y: 30 },
      picked: false,
      pickedCount: 0
    })
    await nextTick()
    const items = Array.from(document.body.querySelectorAll('.ctx li:not(.sep)')).map((item) =>
      item.textContent?.trim()
    )
    expect(items[0]).toBe('加入选型夹')
    clickItem(0)
    await nextTick()
    expect(wrapper.emitted('act')?.[0]).toEqual(['pick'])
  })

  it('已在选型夹时显示「移出选型夹」，并组项带上条数', async () => {
    mountIn(RowMenu, {
      menu: { row: row('Q1001'), x: 0, y: 0 },
      picked: true,
      pickedCount: 3
    })
    await nextTick()
    const text = document.body.querySelector('.ctx')?.textContent ?? ''
    expect(text).toContain('移出选型夹')
    expect(text).toContain('含选型 3 条')
  })

  it('点遮罩关掉菜单', async () => {
    const wrapper = mountIn(RowMenu, {
      menu: { row: row('Q1001'), x: 0, y: 0 },
      picked: false,
      pickedCount: 0
    })
    await nextTick()
    ;(document.body.querySelector('.ctx-mask') as HTMLElement).click()
    await nextTick()
    expect(wrapper.emitted('close')).toHaveLength(1)
  })
})
