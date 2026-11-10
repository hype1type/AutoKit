/**
 * 「附件」块（`AttachField.vue`）。
 *
 * 守四件事：
 * 1. 一行一个文件：类型徽章取后缀、名字取最后一段（`media/页/x.pdf` 也一样）；
 * 2. 文件不在就**标出来**（链接模式的常态），不能点了没反应；
 * 3. 添加走模板配的模式（链接 / 复制）并去重，回传的是合并后的整份列表；
 * 4. 只读时不给「添加 / 移除」，但**打开**照旧可用（看记录时最常用）。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  attachAdd: vi.fn(),
  attachOpen: vi.fn(async () => undefined),
  attachReveal: vi.fn(async () => undefined),
  attachCheck: vi.fn(async (paths: string[]) => paths.map(() => true)),
  openDialog: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/api/attach', () => ({
  attachAdd: mocks.attachAdd,
  attachOpen: mocks.attachOpen,
  attachReveal: mocks.attachReveal,
  attachCheck: mocks.attachCheck
}))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: mocks.openDialog }))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError }))

const { default: AttachField } = await import('../src/components/pages/AttachField.vue')

let wrapper: ReturnType<typeof mount> | null = null
/** 回传列表的那只 spy（每个用例重新建，断言时直接看它）。 */
let onChange: ReturnType<typeof vi.fn>

function mountIt(props: Record<string, unknown> = {}) {
  onChange = vi.fn()
  wrapper = mount(AttachField as never, {
    props: {
      paths: ['media/某页/Q320图纸.pdf', 'C:/图纸/螺母.STEP'],
      mode: '链接',
      pageName: '某页',
      readonly: false,
      onChange,
      ...props
    } as never,
    global: { plugins: [ElementPlus] }
  })
  return wrapper
}

function names() {
  return wrapper!.findAll('.name').map((node) => node.text())
}

beforeEach(() => {
  mocks.attachCheck.mockReset()
  mocks.attachCheck.mockImplementation(async (paths: string[]) => paths.map(() => true))
  mocks.attachAdd.mockReset()
  mocks.openDialog.mockReset()
  mocks.attachOpen.mockClear()
})

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
})

describe('AttachField', () => {
  it('一行一个文件，名字取最后一段、徽章取后缀', () => {
    mountIt()
    expect(names()).toEqual(['Q320图纸.pdf', '螺母.STEP'])
    const badges = wrapper!.findAll('.ext').map((node) => node.text())
    expect(badges).toEqual(['pdf', 'step'])
  })

  it('没有附件时写一句提示，不摆空行', () => {
    mountIt({ paths: [] })
    expect(wrapper!.text()).toContain('还没有附件')
    // 空列表不去问后端「在不在」，省一次 IPC
    expect(mocks.attachCheck).not.toHaveBeenCalled()
  })

  it('文件不在了就标出来（链接模式的常态）', async () => {
    mocks.attachCheck.mockResolvedValue([true, false])
    mountIt()
    await flushPromises()
    expect(wrapper!.findAll('.row')[1].classes()).toContain('dead')
    expect(wrapper!.text()).toContain('文件不在了')
    // 失效的那一行给的是「在文件夹找」，不是「打开」
    expect(wrapper!.text()).toContain('在文件夹找')
  })

  it('点文件名用系统程序打开', async () => {
    mountIt()
    await flushPromises()
    await wrapper!.findAll('.name')[0].trigger('click')
    await flushPromises()
    expect(mocks.attachOpen).toHaveBeenCalledWith('media/某页/Q320图纸.pdf')
  })

  it('添加：按模板的模式挂进去，与已有列表合并去重', async () => {
    mocks.openDialog.mockResolvedValue(['C:/新/垫圈.pdf', 'C:/新/旧.pdf'])
    mocks.attachAdd.mockResolvedValue(['C:/新/垫圈.pdf', 'media/某页/Q320图纸.pdf'])
    mountIt()

    const addButton = wrapper!.findAll('button').find((node) => node.text() === '添加文件')!
    await addButton.trigger('click')
    await flushPromises()

    expect(mocks.attachAdd).toHaveBeenCalledWith('某页', '链接', ['C:/新/垫圈.pdf', 'C:/新/旧.pdf'])
    expect(onChange.mock.calls[0][0]).toEqual([
      'media/某页/Q320图纸.pdf',
      'C:/图纸/螺母.STEP',
      'C:/新/垫圈.pdf'
    ])
  })

  it('复制模式只把模式名递下去（落盘在后端）', async () => {
    mocks.openDialog.mockResolvedValue('C:/新/图纸.pdf')
    mocks.attachAdd.mockResolvedValue(['media/某页/图纸.pdf'])
    mountIt({ mode: '复制', paths: [] })

    const addButton = wrapper!.findAll('button').find((node) => node.text() === '添加文件')!
    await addButton.trigger('click')
    await flushPromises()

    expect(mocks.attachAdd).toHaveBeenCalledWith('某页', '复制', ['C:/新/图纸.pdf'])
    expect(wrapper!.text()).toContain('文件已拷进数据目录')
  })

  it('只读：没有添加 / 移除，但还能打开', async () => {
    mountIt({ readonly: true })
    await flushPromises()
    const text = wrapper!.text()
    expect(text).not.toContain('添加文件')
    expect(text).not.toContain('移除')
    expect(wrapper!.findAll('.name')).toHaveLength(2)
  })

  it('移除只去掉这一条，其余顺序不变', async () => {
    mountIt()
    const removeButton = wrapper!.findAll('button').find((node) => node.text() === '移除')!
    await removeButton.trigger('click')
    expect(onChange.mock.calls[0][0]).toEqual(['C:/图纸/螺母.STEP'])
  })
})
