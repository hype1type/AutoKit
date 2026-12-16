/**
 * 接插件弹窗的候选项与提示（纯函数）。
 *
 * 重点钉住那条会静默毁数据的规则：**当前值查不到时也要留在候选里**。
 * 这条错了不会报错，只会表现为「打开弹窗再保存，器件/配对件莫名其妙没了」。
 */
import { describe, expect, it } from 'vitest'

import type { DeviceRow, MateRow } from '../src/api/harness'
import { deviceLabel, deviceOptions, mateHint, mateOptions } from '../src/ui/harnessPick'

function device(id: string, tag: string, name = ''): DeviceRow {
  return {
    id,
    tag,
    name,
    category: '',
    systemTag: '',
    location: '',
    coord: '',
    remark: ''
  }
}

function mate(key: string, harnessCode: string, code: string, back = ''): MateRow {
  const [harnessId, id] = key.split('/')
  return {
    id,
    key,
    harnessId,
    harnessCode,
    code,
    name: '',
    role: '插座',
    model: '',
    cavities: 2,
    deviceId: '',
    mate: back,
    pinMap: '',
    state: '',
    mateCode: '',
    mateHarness: ''
  }
}

describe('器件候选', () => {
  it('按位号排，A2 在 A10 前面（字典序会排反）', () => {
    const list = deviceOptions([device('d-1', 'A10'), device('d-2', 'A2')], '')
    expect(list.map((item) => item.label)).toEqual(['A2', 'A10'])
  })

  it('位号空就退回名称，都空退回 id —— 不能出现一行空白选项', () => {
    expect(deviceLabel(device('d-1', '', '左前门开关'))).toBe('左前门开关')
    expect(deviceLabel(device('d-1', ''))).toBe('d-1')
    expect(deviceLabel(device('d-1', 'A1', 'ECU'))).toBe('A1 · ECU')
  })

  it('当前值在表里就不另加兜底项', () => {
    const list = deviceOptions([device('d-1', 'A1'), device('d-2', 'A2')], 'd-2')
    expect(list).toHaveLength(2)
    expect(list.some((item) => item.gone)).toBe(false)
  })

  it('当前值查不到时留着它，并排在最前面（原样保存不能把它抹掉）', () => {
    const list = deviceOptions([device('d-1', 'A1')], 'd-404')
    expect(list[0]).toEqual({ value: 'd-404', label: 'd-404（器件表里已没有）', gone: true })
    expect(list).toHaveLength(2)
  })

  it('空值不加兜底项：没挂器件是合法状态，不是「查不到的旧值」', () => {
    expect(deviceOptions([device('d-1', 'A1')], '')).toHaveLength(1)
  })
})

describe('配对候选', () => {
  const catalog = [
    mate('h-1/c-1', 'HX-0101', 'HX-0101.C01'),
    mate('h-1/c-2', 'HX-0101', 'HX-0101.C02'),
    mate('h-2/c-1', 'HX-0102', 'HX-0102.C01')
  ]

  it('平铺，label 带编号与线束号（搜线束号也能命中）', () => {
    const list = mateOptions(catalog, 'h-1/c-1', '')
    expect(list.map((item) => item.label)).toEqual([
      'HX-0101.C02 · 线束 HX-0101',
      'HX-0102.C01 · 线束 HX-0102'
    ])
    expect(list[1].value).toBe('h-2/c-1')
  })

  it('自己不在候选里：不能配自己', () => {
    const keys = mateOptions(catalog, 'h-1/c-1', '').map((item) => item.value)
    expect(keys).not.toContain('h-1/c-1')
  })

  it('当前值所在的线束被删了：留一条兜底项，并说清它不在线束里', () => {
    const list = mateOptions(catalog, 'h-1/c-1', 'h-9/c-7')
    expect(list[0]).toEqual({
      value: 'h-9/c-7',
      label: 'h-9/c-7（这一条已不存在）',
      gone: true
    })
  })

  it('当前值就是自己：照样兜底，但说的是「填的是自己」', () => {
    const list = mateOptions(catalog, 'h-1/c-1', 'h-1/c-1')
    expect(list[0].label).toBe('h-1/c-1（填的是自己）')
  })
})

describe('配对提示', () => {
  const catalog = [
    mate('h-1/c-1', 'HX-0101', 'HX-0101.C01'),
    mate('h-1/c-2', 'HX-0101', 'HX-0101.C02'),
    mate('h-2/c-1', 'HX-0102', 'HX-0102.C01', 'h-1/c-1'),
    mate('h-3/c-1', 'HX-0103', 'HX-0103.C01', 'h-9/c-9')
  ]

  it('没填就不说话', () => {
    expect(mateHint(catalog, 'h-1/c-1', '')).toBe('')
  })

  it('对方填回来了：不说话（真的配好了）', () => {
    expect(mateHint(catalog, 'h-1/c-1', 'h-2/c-1')).toBe('')
  })

  it('对方还空着：说清追溯会断，但这不是错', () => {
    expect(mateHint(catalog, 'h-1/c-1', 'h-1/c-2')).toContain('还没填配对件')
  })

  it('对方指的不是自己：报出它指到哪儿', () => {
    expect(mateHint(catalog, 'h-1/c-2', 'h-3/c-1')).toContain('h-9/c-9')
  })

  it('指着一条不存在的：说它不在任何线束里', () => {
    expect(mateHint(catalog, 'h-1/c-1', 'h-9/c-7')).toContain('不在任何线束里')
  })

  it('格式不对（旧数据里可能有）：说清该写成什么样', () => {
    expect(mateHint(catalog, 'h-1/c-1', 'c-1')).toContain('线束id/接插件id')
  })
})
