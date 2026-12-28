import { describe, expect, it } from 'vitest'

import type { DeviceFunctional } from '../src/api/harness'
import {
  PORT_ROLES,
  cloneFunctional,
  emptyFunctional,
  functionalBlockHeight,
  functionalKindLabel,
  functionalProblems,
  functionalSummary,
  functionalTemplate,
  nextDeviceTag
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

  it('boxId stays on fuseBox, survives clone and is cleared when kind changes', () => {
    const box = functionalTemplate('fuseBox')
    box.boxId = 'box-0001'
    expect(cloneFunctional(box).boxId).toBe('box-0001')
    expect(functionalProblems(box)).toEqual([])
    // 切到别的类型：旧绑定清掉，不会把 boxId 带过去
    const switched = functionalTemplate('fuse', box)
    expect(switched.boxId).toBe('')
    const wrong = cloneFunctional(functionalTemplate('load'))
    wrong.boxId = 'box-0001'
    expect(functionalProblems(wrong).some((item) => item.includes('配电盒'))).toBe(true)
  })

  it('fuseId stays on fuse, survives clone and is cleared when kind changes', () => {
    const fuse = functionalTemplate('fuse')
    fuse.fuseId = 'f-0001'
    expect(cloneFunctional(fuse).fuseId).toBe('f-0001')
    expect(functionalProblems(fuse)).toEqual([])
    const switched = functionalTemplate('load', fuse)
    expect(switched.fuseId).toBe('')
    const wrong = cloneFunctional(functionalTemplate('load'))
    wrong.fuseId = 'f-0001'
    expect(functionalProblems(wrong).some((item) => item.includes('电源页保险丝'))).toBe(true)
    // 空绑定 = 仅原理图示意，不应报错
    const schematicOnly = functionalTemplate('fuse')
    expect(functionalProblems(schematicOnly)).toEqual([])
  })

  it('fuseBox ports can bind slots: format / duplicate / requires box / cleared on kind change', () => {
    const box = functionalTemplate('fuseBox')
    box.boxId = 'box-0001'
    box.ports = [
      { id: 'P1', name: '进线1', role: 'supply', slot: '3' },
      { id: 'P2', name: '进线2', role: 'supply', slot: '5' }
    ]
    expect(functionalProblems(box)).toEqual([])
    expect(cloneFunctional(box).ports[0].slot).toBe('3')
    const dup = cloneFunctional(box)
    dup.ports[1].slot = '3'
    expect(functionalProblems(dup).some((item) => item.includes('重复绑定'))).toBe(true)
    const bad = cloneFunctional(box)
    bad.ports[0].slot = '0'
    expect(functionalProblems(bad).some((item) => item.includes('不是正整数'))).toBe(true)
    bad.ports[0].slot = 'x'
    expect(functionalProblems(bad).some((item) => item.includes('不是正整数'))).toBe(true)
    const noBox = cloneFunctional(box)
    noBox.boxId = ''
    expect(functionalProblems(noBox).some((item) => item.includes('还没绑定配电盒'))).toBe(true)
    // 切到别的类型：槽位清掉，不会带过去，也不报错
    const switched = functionalTemplate('fuse', box)
    expect(switched.ports.every((port) => !port.slot)).toBe(true)
    expect(functionalProblems(switched)).toEqual([])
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

  it('simple functional kinds provide templates and pass validation', () => {
    const kinds = [
      'fuse',
      'load',
      'motor',
      'lamp',
      'horn',
      'heater',
      'valve',
      'source',
      'module',
      'sensor',
      'diode'
    ]
    for (const kind of kinds) {
      const fn = functionalTemplate(kind)
      expect(fn.kind).toBe(kind)
      expect(fn.ports.length).toBeGreaterThan(0)
      expect(functionalProblems(fn)).toEqual([])
      expect(functionalBlockHeight(fn)).toBeGreaterThan(0)
      expect(functionalSummary(fn)).toContain(functionalKindLabel(kind))
    }
    for (const kind of ['fuse', 'diode']) {
      const broken = functionalTemplate(kind)
      broken.ports = broken.ports.slice(0, 1)
      expect(functionalProblems(broken).some((item) => item.includes('端口'))).toBe(true)
    }
  })

  it('switching functional kind replaces old behavior template', () => {
    const relay = functionalTemplate('relay')
    const sensor = functionalTemplate('sensor', relay)
    expect(sensor.kind).toBe('sensor')
    expect(sensor.links).toEqual([])
    expect(sensor.ports.map((port) => port.role)).toEqual(['supply', 'ground', 'signal'])
    expect(functionalProblems(sensor)).toEqual([])
  })

  it('port roles include ground / signal / comm / diode roles', () => {
    const values = PORT_ROLES.map((item) => item.value)
    expect(values).toEqual(
      expect.arrayContaining(['ground', 'signal', 'comm', 'anode', 'cathode', 'bidirectional'])
    )
  })

  it('functional kind overrides keyword classification', () => {
    expect(classifyDevice({ tag: 'K1', name: '动作件', functional: { kind: 'relay' } })).toBe('relay')
    expect(classifyDevice({ tag: 'S1', name: '动作件', functional: { kind: 'switch' } })).toBe('switch')
    expect(classifyDevice({ tag: 'PDM', name: '动作件', functional: { kind: 'fuseBox' } })).toBe('fuse')
    expect(classifyDevice({ tag: 'F1', name: '动作件', functional: { kind: 'fuse' } })).toBe('fuse')
    expect(classifyDevice({ tag: 'M1', name: '动作件', functional: { kind: 'motor' } })).toBe('motor')
    expect(classifyDevice({ tag: 'L1', name: '动作件', functional: { kind: 'lamp' } })).toBe('lamp')
    expect(classifyDevice({ tag: 'A1', name: '动作件', functional: { kind: 'source' } })).toBe('battery')
    expect(classifyDevice({ tag: 'ECU1', name: '动作件', functional: { kind: 'module' } })).toBe('controller')
    expect(classifyDevice({ tag: 'S2', name: '动作件', functional: { kind: 'sensor' } })).toBe('controller')
    expect(classifyDevice({ tag: 'D1', name: '动作件', functional: { kind: 'diode' } })).toBe('load')
  })
})

describe('搭铁点功能与自动位号', () => {
  it('ground 模板带 GND 搭铁端口，并校验至少一个 ground 角色端口', () => {
    const tpl = functionalTemplate('ground')
    expect(tpl.kind).toBe('ground')
    expect(tpl.ports.map((p) => [p.id, p.role])).toEqual([['GND', 'ground']])
    expect(functionalProblems(tpl)).toEqual([])
    const bad = { ...tpl, ports: [{ id: 'P1', name: '信号', role: 'signal' }] }
    expect(functionalProblems(bad).some((item) => item.includes('地 / 搭铁'))).toBe(true)
    const wrongBind = { ...tpl, kind: 'load', groundId: 'gp-0001' }
    expect(functionalProblems(wrongBind).some((item) => item.includes('搭铁点'))).toBe(true)
  })

  it('项目级位号：按功能类型前缀取最大流水号 + 1，跳过非纯数字', () => {
    const existing = ['K1', 'K3', 'K3A', 'KA', 'FU2', 'G7', 'BT1', 'EL9']
    expect(nextDeviceTag('relay', existing)).toBe('K4')
    expect(nextDeviceTag('fuse', existing)).toBe('FU3')
    expect(nextDeviceTag('ground', existing)).toBe('G8')
    expect(nextDeviceTag('lamp', existing)).toBe('EL10')
    expect(nextDeviceTag('heater', existing)).toBe('EH1')
    expect(nextDeviceTag('valve', existing)).toBe('YV1')
    expect(nextDeviceTag('', existing)).toBe('E1')
  })
})
