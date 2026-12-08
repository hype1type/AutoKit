/**
 * 接插件型号解析（对应 core 的 `connector` 模块）。
 *
 * 规则一条都不在这里：分段、查表、置信度全在 `carre_core::connector`
 * （那边有单测）。前端只负责把型号摆成能看的样子。
 */
import { call } from './ipc'

/** 型号里的一段：界面上一个色块。 */
export interface ConnectorSegment {
  /** 原文这一段（`6.3`、`BS2`）。 */
  text: string
  /** 字段名（`规格代号`）。 */
  field: string
  /** 解出来的意思（`片宽 6.3`）；认不出是空串。 */
  meaning: string
  /** 这一段在规则表里找到了没有。false → 标红。 */
  ok: boolean
}

export interface ParsedConnector {
  input: string
  normalized: string
  /** 实际用的规则：`dj` / `amp` / `other`，认不出是空串。 */
  rule: string
  /** `term`（端子，能当物料）/ `unknown`（等人工归类）。 */
  kind: string
  /** 一句话结论。 */
  title: string
  segments: ConnectorSegment[]
  /** 去重键，相同即同一规格；为空表示没有可靠的规格。 */
  specKey: string
  confidence: number
  notes: string[]
}

/** 解析一组型号（一行一条；从 Excel 粘过来的名称列会被忽略）。 */
export const parseConnectors = (text: string, rule: string) =>
  call<ParsedConnector[]>('parse_connectors', { text, rule })
