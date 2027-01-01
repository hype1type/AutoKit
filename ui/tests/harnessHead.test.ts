/**
 * 线束头 + 线束信息弹窗。
 *
 * 头部现在是**只读**的（编号、名称、图号都是文本），改走弹窗。这条分界是这次
 * 改动的全部意义：头部天天要读，不该让每个字段都长着输入框的边框。
 *
 * 弹窗改的是副本，「取消」不能把半截改动带回草稿；编号空的时候不让提交。
 */
import { afterEach, describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'

import HarnessHead from '../src/components/harness/HarnessHead.vue'
import type { HarnessDoc } from '../src/api/harness'

function doc(patch: Partial<HarnessDoc> = {}): HarnessDoc {
  return {
    id: 'h-0001',
    code: 'HX-0101',
    name: '前舱线束',
    remark: '',
    drawings: ['HX-0101-00/2'],
    connectors: [],
    pins: [],
    progress: { steps: [], percent: 0 },
    ...patch
  } as HarnessDoc
}

function mountHead(
  target = doc(),
  stats?: { connectors: number; pins: number; wires: number; length: string }
) {
  const wrapper = mount(HarnessHead, {
    props: { doc: target, dirty: false, ...(stats ? { stats } : {}) },
    attachTo: document.body,
    global: { plugins: [ElementPlus] }
  })
  return { wrapper, target }
}

/** 弹窗是 teleport 到 body 的，组件树里找不到。 */
function dialogBody(): HTMLElement | null {
  return document.body.querySelector('.el-dialog')
}

function typeInto(index: number, value: string): void {
  const input = document.body.querySelectorAll<HTMLInputElement>('.el-dialog input')[index]
  input.value = value
  input.dispatchEvent(new Event('input'))
}

async function clickFooter(label: string): Promise<void> {
  const buttons = Array.from(document.body.querySelectorAll<HTMLElement>('.el-dialog__footer button'))
  const target = buttons.find((item) => item.textContent?.trim() === label)
  target?.click()
  await flushPromises()
}

afterEach(() => {
  document.body.innerHTML = ''
})

describe('线束头', () => {
  it('只读：编号、名称、图号都是文字，没有输入框', () => {
    const { wrapper } = mountHead()

    expect(wrapper.find('.code').text()).toBe('HX-0101')
    expect(wrapper.find('.name').text()).toBe('前舱线束')
    expect(wrapper.find('.chip').text()).toBe('HX-0101-00/2')
    expect(wrapper.find('input').exists()).toBe(false)
  })

  it('指标里的长度按毫米显示，不换算成米', () => {
    const { wrapper } = mountHead(doc(), { connectors: 3, pins: 8, wires: 10, length: '12450' })

    expect(wrapper.find('.hb-stats').text()).toContain('12450 mm')
    expect(wrapper.find('.hb-stats').text()).not.toContain('12.45')
  })

  it('没名字时写「未命名线束」，不留空白', () => {
    const { wrapper } = mountHead(doc({ name: '' }))
    expect(wrapper.find('.name').text()).toBe('未命名线束')
    expect(wrapper.find('.name').classes()).toContain('blank')
  })

  it('点「编辑」开弹窗，字段里是当前值', async () => {
    const { wrapper } = mountHead()
    const edit = wrapper.findAll('button').find((item) => item.text().includes('编辑'))
    await edit!.trigger('click')
    await flushPromises()

    expect(dialogBody()).not.toBeNull()
    const inputs = document.body.querySelectorAll<HTMLInputElement>('.el-dialog input')
    expect(inputs[0].value).toBe('HX-0101')
    expect(inputs[1].value).toBe('前舱线束')
    expect(inputs[2].value).toBe('HX-0101-00/2')
  })

  it('改名称、图号后确定：写回草稿，图号按分隔符拆开', async () => {
    const { wrapper, target } = mountHead()
    const edit = wrapper.findAll('button').find((item) => item.text().includes('编辑'))
    await edit!.trigger('click')
    await flushPromises()

    typeInto(1, '仪表线束')
    typeInto(2, 'HX-0101-00/3、HX-0101-01/1')
    await clickFooter('确定')

    expect(target.name).toBe('仪表线束')
    expect(target.drawings).toEqual(['HX-0101-00/3', 'HX-0101-01/1'])
  })

  it('取消：草稿一个字都不动', async () => {
    const { wrapper, target } = mountHead()
    const edit = wrapper.findAll('button').find((item) => item.text().includes('编辑'))
    await edit!.trigger('click')
    await flushPromises()

    typeInto(1, '不该留下')
    await clickFooter('取消')

    expect(target.name).toBe('前舱线束')
  })

  it('编号清空：确定被禁用，草稿不动', async () => {
    const { wrapper, target } = mountHead()
    const edit = wrapper.findAll('button').find((item) => item.text().includes('编辑'))
    await edit!.trigger('click')
    await flushPromises()

    typeInto(0, '')
    await flushPromises()
    expect(dialogBody()?.textContent).toContain('线束号不能为空')

    const confirm = Array.from(
      document.body.querySelectorAll<HTMLButtonElement>('.el-dialog__footer button')
    ).find((item) => item.textContent?.trim() === '确定')
    expect(confirm?.disabled).toBe(true)
    expect(target.code).toBe('HX-0101')
  })
})
