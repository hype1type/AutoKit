import { describe, expect, it } from 'vitest'

import type { DeviceFunctional } from '../src/api/harness'
import {
  cloneFunctional,
  emptyFunctional,
  functionalBlockHeight,
  functionalProblems,
  functionalSummary,
  functionalTemplate
} from '../src/ui/deviceFunctional'
import { classifyDevice } from '../src/ui/schematicSymbols'

describe('deviceFunctional', () => {
  it('relay template passes validation and links coil to contact', () => {
    const relay = functionalTemplate('relay')
    expect(relay.links).toHaveLength(1)
    expect(relay.links[0]).toMatchObject({ coilA: '86', coilB: '85', common: '30', no: '87' })
    expect(functionalProblems(relay)).toEqual([])
    expect(functionalSummary(relay)).toContain('继电器')
  })

  it('switch template validates positions and catches bad pairs', () => {
    const sw = functionalTemplate('switch')
    expect(functionalProblems(sw)).toEqual([])
    const broken = cloneFunctional(sw)
    broken.positions[1].closed.push(['1', '99'])
    expect(functionalProblems(broken).some((item) => item.includes('99'))).toBe(true)
    broken.positions[1].closed.push(['1', '1'])
    expect(functionalProblems(broken).some((item) => item.includes('自己'))).toBe(true)
  })

  it('rejects missing coil end and unknown port', () => {
    const relay: DeviceFunctional = functionalTemplate('relay')
    relay.links[0].coilA = ''
    relay.links[0].no = '88'
    const problems = functionalProblems(relay)
    expect(problems.some((item) => item.includes('线圈 A 端'))).toBe(true)
    expect(problems.some((item) => item.includes('88'))).toBe(true)
  })

  it('empty functional is valid but ports without a kind are not', () => {
    expect(functionalProblems(emptyFunctional())).toEqual([])
    const orphan = emptyFunctional()
    orphan.ports.push({ id: '1', name: '', role: 'in' })
    expect(functionalProblems(orphan).length).toBeGreaterThan(0)
  })

  it('clearing kind drops template ports', () => {
    const relay = functionalTemplate('relay')
    const cleared = functionalTemplate('', relay)
    expect(cleared.kind).toBe('')
    expect(cleared.ports).toEqual([])
    expect(cleared.links).toEqual([])
  })

  it('functional block reserves height only when a kind is set', () => {
    expect(functionalBlockHeight(undefined)).toBe(0)
    expect(functionalBlockHeight(emptyFunctional())).toBe(0)
    const relay = functionalBlockHeight(functionalTemplate('relay'))
    expect(relay).toBeGreaterThan(60)
    const sw = functionalBlockHeight(functionalTemplate('switch'))
    expect(sw).toBeGreaterThan(80)
    const single = functionalTemplate('fuseBox')
    expect(single.ports).toHaveLength(1)
    expect(functionalBlockHeight(single)).toBe(48)
    const multi = cloneFunctional(single)
    multi.ports.push({ id: 'OUT1', name: '输出', role: 'out' }, { id: 'OUT2', name: '输出', role: 'out' })
    expect(functionalBlockHeight(multi)).toBeGreaterThan(functionalBlockHeight(single))
  })

  it('functional kind overrides keyword classification', () => {
    expect(classifyDevice({ tag: 'K1', name: '动作件', functional: { kind: 'relay' } })).toBe('relay')
    expect(classifyDevice({ tag: 'S1', name: '动作件', functional: { kind: 'switch' } })).toBe('switch')
    expect(classifyDevice({ tag: 'PDM', name: '动作件', functional: { kind: 'fuseBox' } })).toBe('fuse')
  })
})