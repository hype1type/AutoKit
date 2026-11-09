/**
 * AI 识别弹窗的接线（`AiCheckDialog.vue`）。
 *
 * 这一层没有业务规则，但有三条线容易断：**默认选哪个槽位**、**配置没配好时按钮必须灰**、
 * **「要覆盖」时先问再带 overwrite 重发**。规则本身在 `checkAi.test.ts` 里钉着，
 * 这里只验证「弹窗真的照做了」。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  slotImages: vi.fn(),
  checkAiConfig: vi.fn(),
  checkAiRecognize: vi.fn(),
  checkAiSave: vi.fn(),
  checkAiTest: vi.fn(),
  checkAiImportText: vi.fn(),
  confirmAction: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/api/image', () => ({ slotImages: mocks.slotImages }))
vi.mock('../src/api/checksAi', () => ({
  checkAiConfig: mocks.checkAiConfig,
  checkAiRecognize: mocks.checkAiRecognize,
  checkAiSave: mocks.checkAiSave,
  checkAiTest: mocks.checkAiTest,
  checkAiImportText: mocks.checkAiImportText
}))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))

import AiCheckDialog from '../src/components/checks/AiCheckDialog.vue'

const slots = {
  code: 'Q32005',
  slots: [
    { slot: '标准件', path: null, owner: null, bytes: 0, rotation: 0, note: '', page: 0 },
    {
      slot: '技术条件',
      path: '/x/tech.png',
      owner: null,
      bytes: 1024,
      rotation: 0,
      note: '',
      page: 1
    },
    { slot: '规格', path: '/x/spec.png', owner: null, bytes: 2048, rotation: 0, note: '', page: 2 }
  ]
}

const draft = {
  meta: {
    standard: 'GB/T 5782',
    part_name: '六角头螺栓',
    table_title: '表 1',
    default_unit: 'mm',
    notes: ''
  },
  columns: [
    { key: 'd', label: '螺纹规格', kind: 'key', unit: '' },
    { key: 'dk', label: 'dk', kind: 'range', unit: 'mm' }
  ],
  rows: [{ d: '6', dk: { min: 9.64, max: 10 } }]
}

const recognized = {
  file: draft,
  warnings: ['第 2 行 dk 认不出来'],
  model: 'demo-vl',
  images: 1,
  width: 1200,
  height: 1300,
  elapsedMs: 3200
}

const saved = {
  file: 'Q320.json',
  variety: 'Q320',
  group: 'Q320',
  partName: '六角头螺栓',
  standard: 'GB/T 5782',
  columns: 2,
  rows: 1,
  ok: true,
  error: ''
}

function ready(overrides: Record<string, unknown> = {}) {
  return {
    active: 'p1',
    providers: [],
    max_tokens: 8000,
    timeout_sec: 120,
    max_px: 1600000,
    tile_overlap: 120,
    temperature: 0,
    system_as_user: false,
    use_max_completion_tokens: false,
    json_mode: true,
    ready: true,
    message: '',
    ...overrides
  }
}

async function open() {
  const wrapper = mount(AiCheckDialog, {
    props: { modelValue: false, code: 'Q32005', group: 'Q320', hasFile: true },
    global: { plugins: [ElementPlus], stubs: { teleport: true } }
  })
  await wrapper.setProps({ modelValue: true })
  await flushPromises()
  return wrapper
}

function button(wrapper: Awaited<ReturnType<typeof open>>, text: string) {
  const hit = wrapper.findAll('button').find((item) => item.text().includes(text))
  if (!hit) throw new Error(`找不到按钮：${text}`)
  return hit
}

beforeEach(() => {
  mocks.slotImages.mockResolvedValue(slots)
  mocks.checkAiConfig.mockResolvedValue(ready())
  mocks.checkAiRecognize.mockResolvedValue(recognized)
  mocks.checkAiSave.mockResolvedValue(saved)
  mocks.checkAiTest.mockResolvedValue('演示 · demo-vl 连接正常（模型回了：可用）')
  mocks.confirmAction.mockResolvedValue(true)
})

describe('AiCheckDialog', () => {
  it('打开时按编号读槽位，默认选「规格」', async () => {
    const wrapper = await open()
    expect(mocks.slotImages).toHaveBeenCalledWith('Q32005')
    // 三个槽位都画出来了，没挂图的那个是 disabled
    const radios = wrapper.findAll('.el-radio-button')
    expect(radios).toHaveLength(3)
    expect(radios[2].classes().join(' ')).toContain('is-active')
    expect(button(wrapper, '识别').attributes('disabled')).toBeUndefined()
  })

  it('配置没配好时识别按钮置灰，并说明原因', async () => {
    mocks.checkAiConfig.mockResolvedValue(
      ready({ ready: false, message: '还没配置 AI 识别，去 设置 → AI' })
    )
    const wrapper = await open()
    expect(button(wrapper, '识别').attributes('disabled')).toBeDefined()
    expect(wrapper.text()).toContain('还没配置 AI 识别')
  })

  it('识别后出预览，保存成功后发 saved 并关闭', async () => {
    const wrapper = await open()
    await button(wrapper, '识别').trigger('click')
    await flushPromises()

    // 第 4 个参数是任务 id（给进度条 / 取消用），前三个是识别请求本身
    expect(mocks.checkAiRecognize).toHaveBeenCalledWith(
      'Q32005',
      '规格',
      '',
      expect.stringMatching(/^job-/)
    )
    // warnings、预览表格与可改的 meta 都要出来
    expect(wrapper.text()).toContain('第 2 行 dk 认不出来')
    expect(wrapper.text()).toContain('9.64~10')
    const values = wrapper.findAll('input').map((item) => (item.element as HTMLInputElement).value)
    expect(values).toContain('六角头螺栓')

    await button(wrapper, '覆盖保存').trigger('click')
    await flushPromises()

    expect(mocks.checkAiSave).toHaveBeenCalledTimes(1)
    expect(mocks.checkAiSave.mock.calls[0][2]).toBe(false)
    const emitted = wrapper.emitted('saved') as unknown[][]
    expect(emitted[0][0]).toMatchObject({ group: 'Q320' })
    expect(wrapper.emitted('update:modelValue')?.at(-1)).toEqual([false])
  })

  it('已有文件：先问一句，确认后带 overwrite 重发', async () => {
    mocks.checkAiSave
      .mockRejectedValueOnce('NEED_OVERWRITE|Q320 已经有校核文件了')
      .mockResolvedValueOnce(saved)

    const wrapper = await open()
    await button(wrapper, '识别').trigger('click')
    await flushPromises()
    await button(wrapper, '覆盖保存').trigger('click')
    await flushPromises()

    expect(mocks.confirmAction).toHaveBeenCalledTimes(1)
    expect(String(mocks.confirmAction.mock.calls[0][0])).toContain('_history')
    expect(mocks.checkAiSave).toHaveBeenCalledTimes(2)
    expect(mocks.checkAiSave.mock.calls[1][2]).toBe(true)
  })

  it('粘贴 JSON：解析后直接进预览，不走网络', async () => {
    mocks.checkAiImportText.mockResolvedValue({ ...recognized, model: '粘贴的 JSON', images: 0 })
    const wrapper = await open()

    await button(wrapper, '粘贴 JSON').trigger('click')
    const textarea = wrapper.find('textarea')
    expect(textarea.exists()).toBe(true)
    await textarea.setValue('```json\n{"columns":[],"rows":[]}\n```')
    await button(wrapper, '解析这段 JSON').trigger('click')
    await flushPromises()

    expect(mocks.checkAiImportText).toHaveBeenCalledTimes(1)
    expect(String(mocks.checkAiImportText.mock.calls[0][1])).toContain('columns')
    expect(mocks.checkAiRecognize).not.toHaveBeenCalled()
    // 同一个预览：表格照样出来，能接着改、接着保存
    expect(wrapper.text()).toContain('9.64~10')
    expect(button(wrapper, '覆盖保存').attributes('disabled')).toBeUndefined()
  })

  it('「测试连接」真发一次请求，并把结果提示出来', async () => {
    const wrapper = await open()
    await button(wrapper, '测试连接').trigger('click')
    await flushPromises()

    expect(mocks.checkAiTest).toHaveBeenCalledTimes(1)
    expect(mocks.toastOk).toHaveBeenCalledWith(expect.stringContaining('连接正常'))
  })

  it('测试连接失败走错误提示，不是静默', async () => {
    mocks.checkAiTest.mockRejectedValueOnce('401 密钥不对（sk-…c）')
    const wrapper = await open()
    await button(wrapper, '测试连接').trigger('click')
    await flushPromises()

    expect(mocks.toastError).toHaveBeenCalledTimes(1)
  })

  it('用户不确认覆盖就不重发，也不报错', async () => {
    mocks.checkAiSave.mockRejectedValueOnce('NEED_OVERWRITE|Q320 已经有校核文件了')
    mocks.confirmAction.mockResolvedValue(false)

    const wrapper = await open()
    await button(wrapper, '识别').trigger('click')
    await flushPromises()
    await button(wrapper, '覆盖保存').trigger('click')
    await flushPromises()

    expect(mocks.checkAiSave).toHaveBeenCalledTimes(1)
    expect(mocks.toastError).not.toHaveBeenCalled()
  })
})
