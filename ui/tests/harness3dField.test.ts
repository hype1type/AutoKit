import ElementPlus from 'element-plus'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'

const mocks = vi.hoisted(() => ({
  harness3dRead: vi.fn(),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

vi.mock('../src/api/harness3d', () => ({ harness3dRead: mocks.harness3dRead }))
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