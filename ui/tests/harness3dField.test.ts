import ElementPlus from 'element-plus'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'

const mocks = vi.hoisted(() => ({
  harness3dRead: vi.fn(),
  harness3dReadSelected: vi.fn(),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

vi.mock('../src/api/harness3d', () => ({
  harness3dRead: mocks.harness3dRead,
  harness3dReadSelected: mocks.harness3dReadSelected
}))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError, toastOk: mocks.toastOk }))

const { default: Harness3DField } = await import('../src/components/pages/Harness3DField.vue')

const node = (层级: string, 名称: string, 子项?: unknown[]) => ({
  层级,
  零件号: '',
  名称,
  标题: 名称,
  直径: '',
  创造模式: '',
  弯曲半径: '',
  长度: '100 mm',
  灵活度: '',
  子项
})

const value = {
  产品: 'Harness.CATProduct',
  已校对: true,
  结构: [
    node('几何线束', '几何束2', [
      node('多分支', '多分支2', [
        node('分支', '分支.1', [node('束段', '束段.1')])
      ])
    ])
  ]
}

let wrapper: ReturnType<typeof mount> | null = null

function mountIt(props: Record<string, unknown> = {}) {
  wrapper = mount(Harness3DField as never, {
    props: { modelValue: value, readonly: false, ...props } as never,
    global: { plugins: [ElementPlus] }
  })
  return wrapper
}

function lastValue(): Record<string, any> {
  const events = wrapper!.emitted('update:modelValue') as unknown[][]
  return events[events.length - 1][0] as Record<string, any>
}

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
})

describe('Harness3DField 展开级别', () => {
  it('默认展开到层级 3（分支），四个层级点都在', async () => {
    mountIt()
    await flushPromises()
    expect(wrapper!.findAll('.h3d-row')).toHaveLength(3)
    expect(wrapper!.find('.expand-level .step-caption').text()).toBe('层级 3 · 分支')
    expect(wrapper!.find('.expand-level .level-dots').findAll('button')).toHaveLength(4)
    expect(wrapper!.find('.h3d-tree').text()).not.toContain('束段.1')
  })

  it('点击层级点 / 步进按钮切换可见行，并回写展开级别（结构 / 已校对不动）', async () => {
    mountIt()
    await flushPromises()
    const dots = () => wrapper!.findAll('.expand-level .level-dots button')

    await dots()[0].trigger('click')
    expect(wrapper!.findAll('.h3d-row')).toHaveLength(1)
    expect(wrapper!.find('.expand-level .step-caption').text()).toBe('层级 1 · 几何线束')
    let written = lastValue()
    expect(written['展开级别']).toBe(1)
    expect(written['已校对']).toBe(true)
    expect(written['结构']).toHaveLength(1)

    await dots()[3].trigger('click')
    expect(wrapper!.findAll('.h3d-row')).toHaveLength(4)
    expect(wrapper!.find('.h3d-tree').text()).toContain('束段.1')
    expect(wrapper!.find('.expand-level .step-caption').text()).toBe('层级 4 · 束段')
    expect(lastValue()['展开级别']).toBe(4)

    const stepBtns = wrapper!.findAll('.expand-level .step-btn')
    expect(stepBtns[1].attributes('disabled')).toBeDefined()
    await stepBtns[0].trigger('click')
    expect(lastValue()['展开级别']).toBe(3)
    expect(wrapper!.findAll('.h3d-row')).toHaveLength(3)
  })

  it('带展开级别的值按保存层级展开；打印态不渲染步进控件', async () => {
    mountIt({ modelValue: { ...value, 展开级别: 4 } })
    await flushPromises()
    expect(wrapper!.findAll('.h3d-row')).toHaveLength(4)
    expect(wrapper!.find('.expand-level .step-caption').text()).toBe('层级 4 · 束段')
    wrapper!.unmount()

    mountIt({ print: true, readonly: true, modelValue: { ...value, 展开级别: 2 } })
    await flushPromises()
    expect(wrapper!.find('.expand-level').exists()).toBe(false)
    expect(wrapper!.findAll('.h3d-row')).toHaveLength(2)
  })
})

describe('Harness3DField 点选页', () => {
  it('切到点选页有提示，读取选中后保存独立点选结果并显示汇总长度', async () => {
    const branch = (名称: string, segmentName: string, lengthMm: number) => ({
      level: 'branch',
      partNumber: '',
      name: 名称,
      title: 名称,
      diameterMm: null,
      creationMode: null,
      bendRadiusMm: null,
      lengthMm,
      flexibility: null,
      children: [
        {
          level: 'segment',
          partNumber: '',
          name: segmentName,
          title: segmentName,
          diameterMm: 8,
          creationMode: 'Slack',
          bendRadiusMm: 24,
          lengthMm,
          flexibility: '3',
          children: []
        }
      ]
    })
    mocks.harness3dReadSelected.mockResolvedValue({
      product: 'Harness.CATProduct',
      warnings: [],
      totalLengthMm: 250,
      tree: [
        {
          level: 'geometricalBundle',
          partNumber: '几何束2',
          name: '几何束2',
          title: '几何束2',
          diameterMm: null,
          creationMode: null,
          bendRadiusMm: null,
          lengthMm: 250,
          flexibility: null,
          children: [
            {
              level: 'multiBranch',
              partNumber: '多分支2',
              name: '多分支2',
              title: '多分支2',
              diameterMm: null,
              creationMode: null,
              bendRadiusMm: null,
              lengthMm: 250,
              flexibility: null,
              children: [branch('分支.2', '束段.3', 250)]
            }
          ]
        }
      ]
    })

    mountIt()
    await flushPromises()
    expect(wrapper!.findAll('.mode-tab')).toHaveLength(2)
    await wrapper!.findAll('.mode-tab')[1].trigger('click')
    expect(wrapper!.find('.pick-empty').exists()).toBe(true)

    const readBtn = wrapper!.findAll('.head-right button').find((item) => item.text().includes('读取选中'))
    expect(readBtn).toBeTruthy()
    await readBtn!.trigger('click')
    await flushPromises()
    expect(mocks.harness3dReadSelected).toHaveBeenCalledTimes(1)

    const written = lastValue()
    expect(written['结构']).toHaveLength(1)
    expect(written['点选结果']['结构']).toHaveLength(1)
    expect(written['点选结果']['结构'][0]['名称']).toBe('几何束2')
    expect(written['点选结果']['分支']).toHaveLength(1)
    expect(written['点选结果']['总长度']).toBe('250 mm')

    await wrapper!.setProps({ modelValue: written })
    await flushPromises()
    expect(wrapper!.find('.head .count-text').text()).toContain('合计长度 250 mm')
    // 几何线束 → 多分支 → 分支 → 束段四行都保留，归属可见。
    expect(wrapper!.findAll('.h3d-row')).toHaveLength(4)
    expect(wrapper!.find('.h3d-tree').text()).toContain('几何束2')
    expect(wrapper!.find('.h3d-tree').text()).toContain('多分支2')
    expect(wrapper!.find('.h3d-tree').text()).toContain('束段.3')
  })

  it('点选页切回整树页不丢原结构；打印态不显示页签', async () => {
    const pickValue = {
      ...value,
      点选结果: {
        分支: [node('分支', '分支.2', [node('束段', '束段.3')])],
        总长度: '100 mm'
      }
    }
    mountIt({ modelValue: pickValue })
    await flushPromises()
    await wrapper!.findAll('.mode-tab')[1].trigger('click')
    expect(wrapper!.find('.h3d-tree').text()).toContain('分支.2')
    await wrapper!.findAll('.mode-tab')[0].trigger('click')
    expect(wrapper!.find('.h3d-tree').text()).toContain('几何束2')
    wrapper!.unmount()

    mountIt({ print: true, readonly: true, modelValue: pickValue })
    await flushPromises()
    expect(wrapper!.find('.mode-tabs').exists()).toBe(false)
  })

  it('点选两段束段时显示所属分支加这两段，汇总只加各自长度', async () => {
    const seg = (名称: string, 长度: string) => ({ ...node('束段', 名称), 长度 })
    const pickValue = {
      ...value,
      点选结果: {
        分支: [node('分支', '分支.1', [seg('束段.1', '100 mm'), seg('束段.2', '150 mm')])],
        总长度: '250 mm'
      }
    }
    mountIt({ modelValue: pickValue })
    await flushPromises()
    await wrapper!.findAll('.mode-tab')[1].trigger('click')
    await flushPromises()

    const rows = wrapper!.findAll('.h3d-row')
    expect(rows).toHaveLength(3)
    const treeText = wrapper!.find('.h3d-tree').text()
    expect(treeText).toContain('分支.1')
    expect(treeText).toContain('束段.1')
    expect(treeText).toContain('束段.2')
    expect(treeText).not.toContain('束段.3')
    expect(wrapper!.find('.head .count-text').text()).toContain('已选 1 个分支 · 2 个束段 · 合计长度 250 mm')
  })
})