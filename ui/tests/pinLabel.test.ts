/**
 * 端子线旁边那行字。
 *
 * 四样东西挤在 84 长的端子线上：孔号、线径、颜色、信号名。这一组测试钉两件事：
 * 1. **口径统一**：信号名优先用 `signal`，没填才退到功能描述 —— 和功能视图、
 *    「只看这条回路」同一套，否则同一个孔在两种视图里叫两个名字；
 * 2. **放不下要截断**：线只有 84 长，叠起来的字比少几个字更糟（人会读成别的信号）。
 */
import { describe, expect, it } from 'vitest'

import type { BoardHouse, BoardPin } from '../src/ui/harnessBoard/boardModel'
import { fitText, pinLabel } from '../src/ui/harnessBoard/boardDraw'

function pin(patch: Partial<BoardPin> = {}): BoardPin {
  return { no: '1', state: '已用', wire: null, color: '', color2: '', signal: '', feature: '', ...patch }
}

/** 只填 `pinLabel` 会读到的那两个字段，其余给个空壳。 */
function house(pins: BoardPin[]): BoardHouse {
  return { pins } as unknown as BoardHouse
}

describe('端子线标签', () => {
  it('孔号-线径 颜色 信号名，四样都在', () => {
    const one = house([pin({ no: '4', wire: 75, color: '蓝', signal: 'CAN_H' })])
    expect(pinLabel(one, 0)).toBe('4-0.75 B CAN_H')
  })

  it('没填线径就不写破折号（不写 `4-`）', () => {
    const one = house([pin({ no: '4', color: '红' })])
    expect(pinLabel(one, 0)).toBe('4 R')
  })

  it('信号名没填时退到功能描述', () => {
    const one = house([pin({ no: '2', feature: '常电电源' })])
    expect(pinLabel(one, 0)).toBe('2 常电电源')
  })

  it('有信号名就用信号名，不被功能描述顶掉', () => {
    const one = house([pin({ no: '2', signal: 'SPD', feature: '车速信号' })])
    expect(pinLabel(one, 0)).toBe('2 SPD')
  })

  it('两样都没有：不加尾巴，不写占位符', () => {
    const one = house([pin({ no: '7', wire: 150, color: '黑' })])
    expect(pinLabel(one, 0)).toBe('7-1.5 BK')
  })

  it('信号名超长时截到上限（12 字），不整段塞进去', () => {
    const one = house([pin({ no: '1', signal: 'LEFT_REAR_TURN_LAMP_POSITIVE' })])
    const text = pinLabel(one, 0)
    // `1` + 空格 + 11 个字 + 省略号（连省略号一共 12 个字）
    expect(text).toBe('1 LEFT_REAR_T…')
  })

  it('放不下就截断加省略号，且不会越界', () => {
    const text = fitText('4-0.75 B LEFT_REAR_TURN_LAMP', 76, 8.5)
    expect(text.endsWith('…')).toBe(true)
    expect(text.length).toBeLessThan('4-0.75 蓝 LEFT_REAR_TURN_LAMP'.length)
  })

  it('放得下就原样返回，不画蛇添足加省略号', () => {
    for (const text of ['4-0.75 B CAN_H', '2 SPD', '7-1.5 BK']) {
      expect(fitText(text, 76, 8.5)).toBe(text)
    }
  })
})