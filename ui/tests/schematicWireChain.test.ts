import { describe, expect, it } from 'vitest'

import type { BoardWire } from '../src/ui/schematicBoard'
import { traceWireChain } from '../src/ui/schematicBoardNets'

function wire(
  id: string,
  no: string,
  from: BoardWire['from'],
  to: BoardWire['to']
): BoardWire {
  return {
    id,
    no,
    size: 75,
    color: '蓝',
    color2: '',
    from,
    to,
    lengthMm: null,
    remark: ''
  }
}

const WIRES: BoardWire[] = [
  wire('w-1', 'W0001', { nodeKey: 'c-hx01', pin: '3' }, { nodeKey: 's-j1' }),
  wire('w-2', 'W0025', { nodeKey: 's-j1' }, { nodeKey: 'c-hx02', pin: '5' }),
  wire('w-3', 'W0026', { nodeKey: 's-j1' }, { nodeKey: 'c-hx03', pin: '5' }),
  wire('w-4', 'W0027', { nodeKey: 's-j1' }, { nodeKey: 's-j2' }),
  wire('w-5', 'W0028', { nodeKey: 's-j2' }, { nodeKey: 'c-hx04', pin: '2' }),
  wire('w-6', 'W0002', { nodeKey: 'c-hx01', pin: '2' }, { nodeKey: 's-j3' }),
  wire('w-7', 'W0003', { nodeKey: 's-j3' }, { nodeKey: 'c-hx06', pin: '2' })
]

describe('traceWireChain · 线号沿并接点查到最终孔位', () => {
  it('跨多个并接点把整条通路展开，不在并接点停住', () => {
    const chain = traceWireChain(WIRES, 'w-1')
    expect(chain.wireIds).toEqual(['w-1', 'w-2', 'w-3', 'w-4', 'w-5'])
    expect(chain.spliceKeys).toEqual(['s-j1', 's-j2'])
    expect(chain.terminals).toEqual([
      { nodeKey: 'c-hx01', pin: '3' },
      { nodeKey: 'c-hx02', pin: '5' },
      { nodeKey: 'c-hx03', pin: '5' },
      { nodeKey: 'c-hx04', pin: '2' }
    ])
  })

  it('同束里另一个独立并接点网络不会被混进来', () => {
    const chain = traceWireChain(WIRES, 'w-6')
    expect(chain.wireIds).toEqual(['w-6', 'w-7'])
    expect(chain.spliceKeys).toEqual(['s-j3'])
    expect(chain.wireIds).not.toContain('w-1')
  })

  it('从并接点一侧的导线也能回到全部最终孔位', () => {
    const chain = traceWireChain(WIRES, 'w-4')
    expect(new Set(chain.wireIds)).toEqual(new Set(['w-1', 'w-2', 'w-3', 'w-4', 'w-5']))
  })

  it('找不到导线返回空结果', () => {
    expect(traceWireChain(WIRES, 'missing')).toEqual({ wireIds: [], spliceKeys: [], terminals: [] })
  })
})