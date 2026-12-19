/**
 * 左上角项目切换器：行结构稳定（改名 / 删除常驻）、选择、改名、删除的返回约定。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'

const mocks = vi.hoisted(() => ({
  confirmAction: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn()
}))

const store = vi.hoisted(() => ({
  projects: [] as Array<{
    id: string
    code: string
    name: string
    note: string
    created: string
    harnesses: number
    devices: number
  }>,
  projectId: 'p-1',
  project: undefined as unknown,
  projectProblems: [] as string[],
  pickProject: vi.fn(),
  createProject: vi.fn(),
  saveProject: vi.fn(),
  deleteProject: vi.fn()
}))

vi.mock('../src/stores/app', () => ({ useAppStore: () => store }))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))

import ProjectPicker from '../src/components/ProjectPicker.vue'

const rows = [
  { id: 'p-1', code: 'P01', name: '门线束', note: '', created: '', harnesses: 2, devices: 3 },
  { id: 'p-2', code: 'P02', name: '仪表线束', note: '备注', created: '', harnesses: 1, devices: 2 }
]

let wrapper: VueWrapper | null = null

function mountPicker() {
  wrapper = mount(ProjectPicker, {
    attachTo: document.body,
    global: { plugins: [ElementPlus] }
  })
  return wrapper
}

async function openPanel() {
  await wrapper!.find('#pp-button').trigger('click')
  await nextTick()
  return document.body.querySelector('.pp-panel') as HTMLElement
}

function rowEl(index: number) {
  return document.body.querySelectorAll('.pp-list li')[index] as HTMLElement
}

function buttonIn(el: HTMLElement, text: string) {
  return Array.from(el.querySelectorAll('button')).find((b) => b.textContent?.trim() === text)!
}

beforeEach(() => {
  vi.clearAllMocks()
  store.projects = rows.map((row) => ({ ...row }))
  store.projectId = 'p-1'
  store.project = store.projects[0]
  store.projectProblems = []
  mocks.confirmAction.mockResolvedValue(false)
  store.pickProject.mockResolvedValue(true)
  store.deleteProject.mockResolvedValue(true)
  store.saveProject.mockResolvedValue(undefined)
  store.createProject.mockResolvedValue(rows[1])
})

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
  document.body.innerHTML = ''
})

describe('ProjectPicker', () => {
  it('每行同时保留统计和改名 / 删除按钮，不靠悬停替换内容', async () => {
    mountPicker()
    await openPanel()
    const list = document.body.querySelectorAll('.pp-list li')
    expect(list).toHaveLength(2)
    expect(rowEl(0).querySelector('.meta')?.textContent).toContain('2 束 · 3 器件')
    expect(buttonIn(rowEl(0), '改名')).toBeTruthy()
    expect(buttonIn(rowEl(0), '删除')).toBeTruthy()
  })

  it('点行切换项目；离开守卫拒绝时面板保持打开', async () => {
    mountPicker()
    await openPanel()
    store.pickProject.mockResolvedValueOnce(false)
    rowEl(1).click()
    await flushPromises()
    expect(store.pickProject).toHaveBeenCalledWith('p-2')
    expect(document.body.querySelector('.pp-panel')).not.toBeNull()

    store.pickProject.mockResolvedValueOnce(true)
    rowEl(1).click()
    await flushPromises()
    expect(document.body.querySelector('.pp-panel')).toBeNull()
  })

  it('改名会去掉首尾空格并保留统计字段，保存后关闭面板', async () => {
    mountPicker()
    await openPanel()
    buttonIn(rowEl(0), '改名').click()
    await nextTick()
    const panel = document.body.querySelector('.pp-panel')!
    const inputs = panel.querySelectorAll('input')
    expect(inputs).toHaveLength(3)
    const vals = ['  P09  ', '  新名称  ', '  新备注  ']
    Array.from(inputs).forEach((el, index) => {
      ;(el as HTMLInputElement).value = vals[index]
      el.dispatchEvent(new Event('input', { bubbles: true }))
    })
    buttonIn(panel as HTMLElement, '保存').click()
    await flushPromises()
    expect(store.saveProject).toHaveBeenCalledWith({
      ...rows[0],
      code: 'P09',
      name: '新名称',
      note: '新备注'
    })
    expect(mocks.toastOk).toHaveBeenCalledWith('项目信息已保存')
    expect(document.body.querySelector('.pp-panel')).toBeNull()
  })

  it('删除被守卫拦下时不报成功、不关面板；真正删除后才提示', async () => {
    mountPicker()
    await openPanel()
    mocks.confirmAction.mockResolvedValueOnce(true)
    store.deleteProject.mockResolvedValueOnce(false)
    buttonIn(rowEl(0), '删除').click()
    await flushPromises()
    expect(store.deleteProject).toHaveBeenCalledWith('p-1')
    expect(mocks.toastOk).not.toHaveBeenCalled()
    expect(document.body.querySelector('.pp-panel')).not.toBeNull()

    mocks.confirmAction.mockResolvedValueOnce(true)
    store.deleteProject.mockResolvedValueOnce(true)
    buttonIn(rowEl(0), '删除').click()
    await flushPromises()
    expect(mocks.toastOk).toHaveBeenCalledWith('已删除 P01')
    expect(document.body.querySelector('.pp-panel')).toBeNull()
  })
})