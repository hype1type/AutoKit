/**
 * 并接点分区：一行一个压接点，进 / 出几根必须**从导线上数**，不能另存一个数。
 *
 * 数错的表现很隐蔽：图上标 `S1 1→3`、这一页写 `2 / 1`，两个人对着看会以为是两张图，
 * 其实是同一个点在两处各算了一遍。所以这里钉的正是「数出来对不对」。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { ConnectorRow, SpliceRow, WireRow } from '../src/api/harness'

const mocks = vi.hoisted(() => ({ confirmAction: vi.fn() }))

vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction
}))

const { default: SplicePanel } = await import('../src/components/harness/SplicePanel.vue')

function connector(id: string, code: string): ConnectorRow {
  return {
    id,
    code,
    name: '',
    deviceId: '',
    role: '',
    model: '',
    cavities: 2,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

/** 一根线：只写这一页要用的字段，其余给空（`WireRow` 有二十来栏）。 */
function wire(patch: Partial<WireRow>): WireRow {
  return { id: 'w-0001', no: 'W0001', fromConnector: '', fromPin: '', toConnector: '', toPin: '', ...patch } as WireRow
}

function mountPanel(patch: {
  splices?: SpliceRow[]
  wires?: WireRow[]
  dirty?: boolean
} = {}) {
  return mount(SplicePanel as never, {
    props: {
      splices: patch.splices ?? [],
      wires: patch.wires ?? [],
      connectors: [connector('c-0001', 'HX-0101.CN1')],
      dirty: patch.dirty ?? false,
      busy: false
    } as never,
    global: { plugins: [ElementPlus] }
  })
}

describe('SplicePanel', () => {
  beforeEach(() => {
    mocks.confirmAction.mockReset()
    mocks.confirmAction.mockResolvedValue(true)
  })

  it('进几根 / 出几根是从导线上数的', () => {
    const panel = mountPanel({
      splices: [{ id: 'n-0009', name: '466' }],
      wires: [
        wire({ id: 'w-1', no: 'W0001', fromConnector: 'c-0001', fromPin: '1', toNode: 'n-0009' }),
        wire({ id: 'w-2', no: 'W0002', fromConnector: 'c-0001', fromPin: '2', toNode: 'n-0009' }),
        wire({ id: 'w-3', no: 'W0003', fromNode: 'n-0009', toConnector: 'c-0001', toPin: '3' })
      ]
    })
    // 第一个 `.c-count` 是表头，数据行从第二个起
    const count = panel.findAll('.c-count')[1].text()
    expect(count).toContain('2')
    expect(count).toContain('1')
    // 三根线都列在「接在这里的线」里，进的在前面带 ↑
    const chips = panel.findAll('.chip').map((item) => item.text())
    expect(chips).toEqual(['↑W0001', '↑W0002', '↓W0003'])
  })

  it('一根线都没接的点会被点名（不是安静地留在表里）', () => {
    const panel = mountPanel({ splices: [{ id: 'n-0009', name: 'GND' }], wires: [] })
    expect(panel.text()).toContain('还没有线接到这里')
    expect(panel.text()).toContain('空置 1 个')
  })

  it('改名算改动，抛 dirty', async () => {
    const panel = mountPanel({ splices: [{ id: 'n-0009', name: '466' }] })
    const input = panel.find('.c-name input')
    await input.setValue('466A')
    expect(panel.emitted('dirty')).toBeTruthy()
  })

  it('点 ✕ 先确认，确认后抛的是这一行的下标（删的时候按原下标删）', async () => {
    const panel = mountPanel({
      splices: [
        { id: 'n-0009', name: '466' },
        { id: 'n-0010', name: 'GND' }
      ]
    })
    await panel.findAll('.close')[1].trigger('click')
    expect(mocks.confirmAction).toHaveBeenCalledTimes(1)
    expect(panel.emitted('remove')?.[0]).toEqual([1])
  })

  it('取消二次确认时不删并接点', async () => {
    mocks.confirmAction.mockResolvedValue(false)
    const panel = mountPanel({ splices: [{ id: 'n-0009', name: '466' }] })
    await panel.find('.close').trigger('click')
    expect(mocks.confirmAction).toHaveBeenCalledTimes(1)
    expect(panel.emitted('remove')).toBeUndefined()
  })

  it('没接到这个点上的导线，一根都不许出现在它下面', () => {
    // 用户报的正是这个：导线表里的线串到了并接点行里。
    const panel = mountPanel({
      splices: [{ id: 'n-0003', name: 'J1' }],
      wires: [
        wire({ id: 'w-1', no: 'W0001', fromConnector: 'c-0001', fromPin: '1', toNode: 'n-0003' }),
        // 两端都是接插件：跟 J1 没关系
        wire({ id: 'w-2', no: 'W0002', fromConnector: 'c-0001', fromPin: '2', toConnector: 'c-0001', toPin: '1' })
      ]
    })
    const chips = panel.findAll('.chip').map((item) => item.text())
    expect(chips).toEqual(['↑W0001'])
    expect(panel.text()).not.toContain('W0002')
  })

  it('并接点页不替导线页报账（导线的问题只留在导线页）', () => {
    // 一根端点失效的线（指着不存在的点）：并接点页不该拿这句话当自己的提醒
    const panel = mountPanel({
      splices: [{ id: 'n-0003', name: 'J1' }],
      wires: [wire({ id: 'w-1', no: 'W0001', fromConnector: 'c-0001', fromPin: '1', toNode: 'n-9999' })]
    })
    // 断言的是**导线页那种报错句式**不出现（「导线有 N 处问题 · W0001：… 不在已用孔上」）。
    // 页脚那句「删掉还接着线的点，那几根线会变成端点失效」是说明，不是报账。
    expect(panel.text()).not.toContain('不在已用孔上')
    expect(panel.text()).not.toContain('导线有')
  })

  it('没保存时顶部说「改动未保存」，保存按钮才亮', () => {
    const dirty = mountPanel({ splices: [{ id: 'n-0009', name: '466' }], dirty: true })
    expect(dirty.text()).toContain('改动未保存')
    // 按钮写的是「保存并接点」：这里只存并接点，不是存整张导线表
    const save = dirty.findAll('button').find((item) => item.text().includes('保存并接点'))
    expect(save?.attributes('disabled')).toBeUndefined()
  })

  it('并接点为空时给出现场的例子，而不是一张空表', () => {
    expect(mountPanel().text()).toContain('搭铁点')
  })

  it('页脚说的是「只存并接点」，不再让人以为要连导线一起存', () => {
    const text = mountPanel({ splices: [{ id: 'n-0009', name: '466' }] }).text()
    expect(text).toContain('只存并接点')
    expect(text).not.toContain('一起存')
  })
})