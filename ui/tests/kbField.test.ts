/**
 * 知识工程块（`KbField.vue`）—— 只测这一轮新加的四件事：
 * 标准件名称、读取时间、与「标准件」块对账、校核失败不再静默。
 *
 * 这个组件外面挂着不少子组件（匹配下拉 / 产品按钮 / 参数表），
 * 所以 api 层整个 mock 掉，只验证「块自己的判断」。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  checkVerify: vi.fn(),
  checkMatchParam: vi.fn(),
  checkSetMatchParam: vi.fn(),
  kbRead: vi.fn(),
  partInfos: vi.fn(),
  partImages: vi.fn(),
  imageBytes: vi.fn(),
  toastError: vi.fn(),
  toastOk: vi.fn()
}))

vi.mock('../src/api/checks', () => ({
  checkVerify: mocks.checkVerify,
  checkMatchParam: mocks.checkMatchParam,
  checkSetMatchParam: mocks.checkSetMatchParam
}))
vi.mock('../src/api/kb', () => ({ kbRead: mocks.kbRead }))
vi.mock('../src/api/parts', () => ({ partInfos: mocks.partInfos }))
vi.mock('../src/api/image', () => ({
  partImages: mocks.partImages,
  imageBytes: mocks.imageBytes
}))
vi.mock('../src/ui/feedback', () => ({
  toastError: mocks.toastError,
  toastOk: mocks.toastOk,
  toast: vi.fn()
}))

import KbField from '../src/components/pages/KbField.vue'

/** 目录信息：只填测试用得到的字段。 */
function info(code: string, name: string) {
  return { code, name, autoDiameter: null, standard: 'QC/T 864', page: 243 }
}

const value = {
  读取时间: '2026/11/8 12:30:00',
  零件: [
    {
      文件名: 'Q32005.CATPart',
      参数: { 零件编号: 'Q32005', D: '6', s: '10' }
    }
  ]
}

let wrapper: ReturnType<typeof mount> | null = null

function mountIt(props: Record<string, unknown> = {}) {
  wrapper = mount(KbField, {
    props: { modelValue: value, ...props },
    global: { plugins: [ElementPlus] }
  })
  return wrapper
}

function button(w: ReturnType<typeof mount>, text: string) {
  const hit = w.findAll('button').find((item) => item.text().includes(text))
  if (!hit) throw new Error(`找不到按钮：${text}`)
  return hit
}

beforeEach(() => {
  mocks.checkMatchParam.mockResolvedValue('')
  mocks.checkSetMatchParam.mockResolvedValue('')
  // 按入参给答案：`Q999xx` 落到另一个品种，其余都算 `Q320`
  mocks.partInfos.mockImplementation(async (models: string[]) =>
    models.map((model) => info(model.startsWith('Q999') ? 'Q999' : 'Q320', '六角头螺栓'))
  )
  mocks.checkVerify.mockResolvedValue({
    found: true,
    row: '6',
    standard: 'QC/T 864',
    partName: '六角头螺栓',
    verified: [],
    skipped: [],
    matchParam: 'D',
    matchNote: ''
  })
})

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
})

describe('KbField', () => {
  it('标准件名称在块头（表格上方）显示，不塞进表格里', async () => {
    const w = mountIt()
    await flushPromises()

    expect(mocks.partInfos).toHaveBeenCalledWith(['Q32005'])
    const name = w.find('.part-head .part-name')
    expect(name.text()).toBe('六角头螺栓')
    // 超长靠 CSS 省略，但要能悬停看全称
    expect(name.attributes('title')).toBe('六角头螺栓')

    // 名称不在参数表里，且整块排在表格前面
    expect(w.find('.rows .part-name').exists()).toBe(false)
    const blocks = w.findAll('.part-head, .rows')
    expect(blocks[0].classes()).toContain('part-head')
    expect(blocks[1].classes()).toContain('rows')
  })

  it('目录里没有这个编号时不留空行', async () => {
    mocks.partInfos.mockResolvedValue([{ code: '', name: '', autoDiameter: null, standard: '', page: 0 }])
    const w = mountIt()
    await flushPromises()
    expect(w.find('.part-name').exists()).toBe(false)
  })

  it('头部显示读取时间（快照多旧一目了然）', async () => {
    const w = mountIt()
    await flushPromises()
    expect(w.text()).toContain('读取于')
    expect(w.text()).toContain('11-08')
  })

  it('和「标准件」块对不上时给出提示（按品种比）', async () => {
    const w = mountIt({ standardParts: ['Q99910\t其它零件'] })
    await flushPromises()

    expect(w.find('.mismatch').text()).toContain('Q32005')
  })

  it('品种对得上就不提示', async () => {
    const w = mountIt({ standardParts: ['Q32010\t六角头螺栓'] })
    await flushPromises()
    expect(w.find('.mismatch').exists()).toBe(false)
  })

  it('校核失败时说出来（不是静默当成全部合格）', async () => {
    mocks.checkVerify.mockRejectedValue('校核文件不是合法 JSON')
    const w = mountIt()
    await flushPromises()

    await button(w, '校核').trigger('click')
    await flushPromises()

    expect(mocks.toastError).toHaveBeenCalled()
    expect(w.text()).toContain('校核未完成')
    expect(w.text()).toContain('校核文件不是合法 JSON')
  })
})
