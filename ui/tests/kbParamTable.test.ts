/**
 * 参数表（`KbParamTable.vue`）。
 *
 * 关注点只有三个：名称行**在零件编号上方**（用户明确要求的位置）、
 * 名称过长时有 title 能看全称、判定列的绿勾/红叉按结论画。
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
    props: { rows, check, columns: true, multi: false, name: '六角头螺栓', ...extra },
    global: { plugins: [ElementPlus] }
  })
}

describe('KbParamTable', () => {
  it('标准件名称在「零件编号」上方一行，且带全称 title', () => {
    const wrapper = mountIt()
    const lines = wrapper.findAll('.row').map((row) => row.text())

    // 第一行是表头，第二行是名称，第三行才是零件编号
    expect(lines[0]).toContain('参数')
    expect(lines[1]).toBe('六角头螺栓')
    expect(lines[2]).toContain('零件编号')

    const name = wrapper.find('.part-name')
    expect(name.attributes('title')).toBe('六角头螺栓')
  })

  it('没有目录名称时不画名称行（不占一行空白）', () => {
    const wrapper = mountIt({ name: '' })
    expect(wrapper.find('.part-name').exists()).toBe(false)
  })

  it('名称超长时靠 CSS 末尾省略（结构上还是完整文本 + title）', () => {
    const long = '六角法兰面承面带齿螺母（细牙）'.repeat(3)
    const wrapper = mountIt({ name: long })
    const name = wrapper.find('.part-name')
    expect(name.text()).toBe(long)
    expect(name.attributes('title')).toBe(long)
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
