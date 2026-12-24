/**
 * 器件 → 符号库的纯逻辑：自动匹配、显式引用解析、可选符号列表。
 *
 * 铁律：**器件只存 symbolId**，图形永远以符号库当前版本为准；空 id 走自动分类，
 * 指向已删 / 已停用的符号时回退自动分类并给提示，不让器件页打不开。
 */
import type { DeviceRow } from '../api/harness'
import { classifyDevice, type DeviceLike } from './schematicSymbols'
import { filterSymbols, type SymbolDef } from './symbolLibrary'

export interface DeviceSymbolResolution {
  /** 实际用于绘制的符号（显式选择，或自动匹配到的库符号）。 */
  symbol: SymbolDef | null
  /** true = 没指定有效 symbolId，走按功能 / 类别自动匹配。 */
  auto: boolean
  /** 显式指定了 id，但符号库里找不到。 */
  missing: boolean
  /** 显式指定了 id，但符号已停用。 */
  disabled: boolean
  /** 失效 / 停用时原引用指向的符号（用于显示提示名称）。 */
  requested: SymbolDef | null
}

export function autoSymbolId(device: DeviceLike | null | undefined): string {
  return classifyDevice(device) || 'load'
}

export function findSymbol(symbols: SymbolDef[], id: string): SymbolDef | null {
  const target = id.trim()
  if (!target) return null
  return symbols.find((item) => item.id === target) ?? null
}

export function autoDeviceSymbol(
  device: DeviceLike | null | undefined,
  symbols: SymbolDef[]
): SymbolDef | null {
  return (
    findSymbol(symbols, autoSymbolId(device)) ??
    findSymbol(symbols, 'load') ??
    symbols[0] ??
    null
  )
}

export function resolveDeviceSymbol(
  symbolId: string | undefined | null,
  device: DeviceLike | null | undefined,
  symbols: SymbolDef[]
): DeviceSymbolResolution {
  const id = (symbolId ?? '').trim()
  if (!id) {
    return {
      symbol: autoDeviceSymbol(device, symbols),
      auto: true,
      missing: false,
      disabled: false,
      requested: null
    }
  }
  const found = findSymbol(symbols, id)
  if (!found) {
    return {
      symbol: autoDeviceSymbol(device, symbols),
      auto: true,
      missing: true,
      disabled: false,
      requested: null
    }
  }
  if (found.status === '已停用') {
    return {
      symbol: autoDeviceSymbol(device, symbols),
      auto: true,
      missing: false,
      disabled: true,
      requested: found
    }
  }
  return { symbol: found, auto: false, missing: false, disabled: false, requested: found }
}

/** 新建器件可选符号：排除已停用，按关键词 / 名称 / 类别过滤。 */
export function pickerSymbols(symbols: SymbolDef[], query = ''): SymbolDef[] {
  return filterSymbols(
    symbols.filter((item) => item.status !== '已停用' && item.category !== '图纸辅助'),
    { query }
  )
}

/** 器件是「接线 / 器件类型」说明：给选择器与映射图标题用。 */
export function deviceSubtitle(device: Pick<DeviceRow, 'category' | 'name' | 'tag'>): string {
  return [device.category, device.name || device.tag].map((item) => (item ?? '').trim()).filter(Boolean).join(' · ')
}