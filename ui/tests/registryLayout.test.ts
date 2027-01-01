/**
 * 侧边栏电气组的信息架构：
 * 线束清单（前期数据准备）→ 节点（拓扑节点 / 并接点）→ 导线（物理导线 / 显式逻辑导线）
 * → 图纸 → 器件 → 接插件库 → 符号库 → 反查 → 电源接地 → 规则中心。
 */
import { describe, expect, it } from 'vitest'

import { builtinGroups, GROUP_ELEC } from '../src/views/registry'

describe('侧边栏电气组', () => {
  it('「节点」「导线」排在「线束清单」后面、「图纸」前面，原「回路图」入口不再出现', () => {
    const elec = builtinGroups().find((group) => group.title === GROUP_ELEC)
    expect(elec).toBeDefined()
    expect(elec!.tools.map((tool) => tool.title)).toEqual([
      '线束清单',
      '节点',
      '导线',
      '图纸',
      '器件',
      '接插件库',
      '符号库',
      '反查',
      '电源接地',
      '规则中心'
    ])
    const nodes = elec!.tools.find((tool) => tool.id === 'nodes')
    expect(nodes?.title).toBe('节点')
    expect(nodes?.needsProject).toBe(true)
    const wires = elec!.tools.find((tool) => tool.id === 'wires')
    expect(wires?.title).toBe('导线')
    expect(wires?.needsProject).toBe(true)
    const schematic = elec!.tools.find((tool) => tool.id === 'schematic')
    expect(schematic?.title).toBe('图纸')
    expect(elec!.tools.some((tool) => tool.title === '回路图')).toBe(false)
  })
})