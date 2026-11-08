/**
 * 参数表（`KbParamTable.vue`）。
 *
 * 关注点只有两个：判定列的绿勾/红叉按结论画、表头只有「参数 / 数值 / 范围 / 判定」四格
 * （标准件名称**不该**混进表格里 —— 那行会把表头和参数行隔开，用户明确说过突兀，
 * 现在挂在块头，见 `kbField.test.ts`）。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import KbParamTable from '../src/components/pages/KbParamTable.vue'

const rows: [string, string][] = [
  ['零件编号', 'Q32005'],
  ['D', '6'],
  ['s', '10']
]

const check = {
  说明: '校核 QC/T 864 · 规格 6',
  参数: {
    D: { label: '螺纹规格', status: 'ok', expected: '6', actual: '6' },
    s: { label: 's', status: 'bad', expected: '10~10.5', actual: '10' }
  }
}

function mountIt(extra: Record<string, unknown> = {}) {
  return mount(KbParamTable, {
    props: { rows, check, columns: true, multi: false, ...extra },
    global: { plugins: [ElementPlus] }
  })
}

describe('KbParamTable', () => {
  it('表头四格之后紧接着就是参数行（中间不插别的行）', () => {
    const wrapper = mountIt()
    const lines = wrapper.findAll('.row').map((row) => row.text())

    expect(lines[0]).toContain('参数')
    expect(lines[1]).toContain('零件编号')
    expect(lines).toHaveLength(1 + rows.length)
  })

  it('表格里不画名称行（名称归块头，另传 name 也不认）', () => {
    const wrapper = mountIt({ name: '六角头螺栓' })
    expect(wrapper.find('.part-name').exists()).toBe(false)
    expect(wrapper.text()).not.toContain('六角头螺栓')
  })

  it('判定列按结论画：符合绿勾、不符合红叉、没结论留空', () => {
    const wrapper = mountIt()
    expect(wrapper.findAll('.mark.ok')).toHaveLength(1)
    expect(wrapper.findAll('.mark.bad')).toHaveLength(1)
    // 范围列写的是校核表里的值
    expect(wrapper.text()).toContain('10~10.5')
  })

  it('没校核过（columns=false）时不画范围 / 判定两列', () => {
    const wrapper = mountIt({ check: undefined, columns: false })
    expect(wrapper.findAll('.row .head-cell')).toHaveLength(2)
    expect(wrapper.findAll('.mark')).toHaveLength(0)
  })
})
