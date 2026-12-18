/**
 * 孔位表：信号名一填上，孔的状态就该自己变成「已用」。
 *
 * 为什么钉这条：导线端点只能从「已用」孔里选。以前要人「先选信号名、再回头把状态
 * 拨到已用」两步，漏第二步的孔在导线表里根本选不到（端点只认已用孔），报出来的却是
 * 「端点失效」—— 一个录入顺序问题被说成了数据坏掉。
 */
import { afterEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'

import PinTable from '../src/components/harness/PinTable.vue'
import { applyPinSignal } from '../src/ui/pinState'
import type { PinRow } from '../src/api/harness'

function pin(no: string, state: string): PinRow {
  return {
    no,
    state,
    signal: '',
    code: '',
    desc: '',
    descSrc: '',
    kind: '',
    dir: '',
    currentMa: null,
    wire: null,
    terminal: '',
    fuse: '',
    ground: '',
    remark: ''
  }
}

function mountIt(pins: PinRow[]) {
  return mount(PinTable, {
    props: { pins, cavities: pins.length },
    global: { plugins: [ElementPlus] },
    attachTo: document.body
  })
}

/** 信号名那一格是每行的第一个 `el-select-v2`（状态用的是普通 `el-select`）。 */
function signalSelects(wrapper: ReturnType<typeof mountIt>) {
  return wrapper.findAllComponents({ name: 'ElSelectV2' })
}

afterEach(() => {
  document.body.innerHTML = ''
})

describe('applyPinSignal（纯函数）', () => {
  it('填名字：状态变已用，代号按规则解析出来', () => {
    const row = pin('1', '空置')
    applyPinSignal(row, 'KL30')
    expect(row.signal).toBe('KL30')
    expect(row.state).toBe('已用')
    expect(row.code).toBe('30')
  })

  it('规则表里没有的名字：代号留空，状态照样已用', () => {
    const row = pin('2', '空置')
    applyPinSignal(row, '自定义信号')
    expect(row.code).toBe('')
    expect(row.state).toBe('已用')
  })

  it('已经是已用就不动状态；清空名字也不回退', () => {
    const row = { ...pin('3', '预留'), signal: 'KL30', code: '30' }
    applyPinSignal(row, '')
    expect(row.signal).toBe('')
    expect(row.state).toBe('预留')
  })
})

describe('孔位表 · 填信号名联动状态', () => {
  it('空置孔填了信号名，状态自动变「已用」并标脏', async () => {
    const pins = [pin('1', '空置'), pin('2', '空置')]
    const wrapper = mountIt(pins)

    await signalSelects(wrapper)[0].vm.$emit('update:modelValue', 'KL30')
    expect(pins[0].state).toBe('已用')
    expect(pins[0].signal).toBe('KL30')
    // 只动这一行，别的孔不受影响
    expect(pins[1].state).toBe('空置')
    expect(wrapper.emitted('dirty')).toBeTruthy()
  })

  it('预留孔填了信号名也会变「已用」：既然接了线，它就不是将来用的了', async () => {
    const pins = [pin('3', '预留')]
    const wrapper = mountIt(pins)

    await signalSelects(wrapper)[0].vm.$emit('update:modelValue', 'GND')
    expect(pins[0].state).toBe('已用')
  })

  it('清空信号名不把状态往回退：空置 / 预留是人的决定', async () => {
    const pins = [
      { ...pin('4', '预留'), signal: 'KL30', code: '30' },
      { ...pin('5', '空置'), signal: 'GND', code: '31' }
    ]
    const wrapper = mountIt(pins)

    const selects = signalSelects(wrapper)
    await selects[0].vm.$emit('update:modelValue', '')
    await selects[1].vm.$emit('update:modelValue', '')

    expect(pins[0].signal).toBe('')
    expect(pins[0].state).toBe('预留')
    expect(pins[1].state).toBe('空置')
  })
})