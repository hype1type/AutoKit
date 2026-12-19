/**
 * 器件 → 符号库纯逻辑：自动匹配、显式引用、失效 / 停用回退、可选列表。
 */
import { describe, expect, it } from 'vitest'

import {
  autoDeviceSymbol,
  autoSymbolId,
  pickerSymbols,
  resolveDeviceSymbol
} from '../src/ui/deviceSymbols'
import { BUILTIN_SYMBOLS, type SymbolDef } from '../src/ui/symbolLibrary'

function custom(patch: Partial<SymbolDef> = {}): SymbolDef {
  return {
    id: 'user-ca01',
    name: '自定义开关',
    en: '',
    category: '控制与开关',
    standard: '',
    clause: '',
    status: '启用',
    source: 'custom',
    usage: 0,
    version: 'v1',
    description: '',
    keywords: [],
    pins: [],
    template: '',
    elements: [],
    ...patch
  }
}

describe('器件符号解析', () => {
  it('空 symbolId 走自动匹配：开关类别 → switch', () => {
    const r = resolveDeviceSymbol('', { category: '开关', name: '', tag: 'S1' }, BUILTIN_SYMBOLS)
    expect(r.auto).toBe(true)
    expect(r.missing).toBe(false)
    expect(r.disabled).toBe(false)
    expect(r.symbol?.id).toBe('switch')
  })

  it('显式 symbolId 优先于自动匹配', () => {
    const r = resolveDeviceSymbol('motor', { category: '开关', name: '', tag: 'S1' }, BUILTIN_SYMBOLS)
    expect(r.auto).toBe(false)
    expect(r.symbol?.id).toBe('motor')
    expect(r.requested?.id).toBe('motor')
  })

  it('引用不存在的符号：回退自动匹配并标 missing', () => {
    const r = resolveDeviceSymbol('gone', { category: '继电器', name: '', tag: 'K1' }, BUILTIN_SYMBOLS)
    expect(r.auto).toBe(true)
    expect(r.missing).toBe(true)
    expect(r.symbol?.id).toBe('relay')
    expect(r.requested).toBeNull()
  })

  it('引用已停用符号：回退自动匹配并标 disabled', () => {
    const symbols = [...BUILTIN_SYMBOLS, custom({ status: '已停用' })]
    const r = resolveDeviceSymbol('user-ca01', { category: '电机', name: '', tag: 'M1' }, symbols)
    expect(r.auto).toBe(true)
    expect(r.disabled).toBe(true)
    expect(r.missing).toBe(false)
    expect(r.requested?.name).toBe('自定义开关')
    expect(r.symbol?.id).toBe('motor')
  })

  it('自动匹配合成 id 与回退链', () => {
    expect(autoSymbolId({ category: '继电器', name: '', tag: 'K1' })).toBe('relay')
    expect(autoSymbolId(null)).toBe('load')
    expect(autoDeviceSymbol({ category: '不存在', name: '', tag: 'X1' }, BUILTIN_SYMBOLS)?.id).toBe('load')
    expect(autoDeviceSymbol({ category: '开关', name: '', tag: 'S1' }, [])).toBeNull()
  })

  it('可选列表排除已停用，并按关键词过滤', () => {
    const symbols = [custom({ status: '已停用' }), custom({ id: 'user-2', name: '门控开关', keywords: ['车门'] })]
    const all = pickerSymbols(symbols)
    expect(all.some((item) => item.id === 'user-ca01')).toBe(false)
    expect(all.some((item) => item.id === 'user-2')).toBe(true)
    const hit = pickerSymbols(symbols, '车门')
    expect(hit.map((item) => item.id)).toEqual(['user-2'])
  })
})