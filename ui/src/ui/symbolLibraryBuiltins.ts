/**
 * 原理图符号库内置数据（参照 GB/T 4728 / IEC 60617 / DIN 72552 摘编）。
 *
 * 数据与逻辑分离：内置符号的原始数据放在 `symbolLibraryBuiltins.json`，前端与
 * Rust `carre_core::symbol_library_builtins`（MCP 只读查询）读取同一份文件，
 * 检索 / 合并 / SVG 生成在 `symbolLibrary.ts`，页面通过 `BUILTIN_SYMBOLS` 使用。
 */
import type { SymbolDef } from './symbolLibrary'
import raw from './symbolLibraryBuiltins.json'

export const BUILTIN_SYMBOLS: SymbolDef[] = raw as unknown as SymbolDef[]
