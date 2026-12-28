/** 原理图绘制导出：把结构化图纸转成干净 SVG / PNG 并弹保存框。 */
import type { SchematicPage } from '../api/schematicEditor'
import { buildEditorSvg } from './schematicEditorSvg'
import { exportSchematicPng, exportSchematicSvg } from './schematicExport'
import { paperSize } from './schematicEditorModel'
import type { SymbolDef } from './symbolLibrary'

function safeName(page: SchematicPage): string {
  return (page.name || '原理图').replace(/[\\/:*?"<>|]/g, '_')
}

export async function exportPageSvg(
  page: SchematicPage,
  symbols: SymbolDef[]
): Promise<string | null> {
  return exportSchematicSvg(
    buildEditorSvg(page, symbols, true),
    `${safeName(page)}.svg`
  )
}

export async function exportPagePng(
  page: SchematicPage,
  symbols: SymbolDef[]
): Promise<{ path: string; bytes: number } | null> {
  const size = paperSize(page.paper)
  return exportSchematicPng(
    buildEditorSvg(page, symbols, true),
    `${safeName(page)}.png`,
    Math.round(size.width * 3.2),
    Math.round(size.height * 3.2)
  )
}
