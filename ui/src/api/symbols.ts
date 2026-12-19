/**
 * 符号库接口（对应 carre-tauri 的 commands/symbols.rs）。
 *
 * 只存自定义符号；内置符号在前端 `ui/symbolLibrary.ts`。
 */

import { call } from './ipc'
import type { SymbolDef } from '../ui/symbolLibrary'

export const listCustomSymbols = () => call<SymbolDef[]>('symbols_list')

export const saveCustomSymbol = (symbol: SymbolDef) =>
  call<SymbolDef>('symbols_save', { symbol })

export const deleteCustomSymbol = (id: string) => call<boolean>('symbols_delete', { id })