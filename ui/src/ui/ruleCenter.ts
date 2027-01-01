/**
 * ERC 问题中心：把单束校验结果整理成可筛选的跨线束条目（纯函数）。
 */
import type { CheckIssue } from './harnessCheck'
import { ruleMetaOf } from './harnessRules'

export interface ErcEntry {
  key: string
  harnessId: string
  harnessCode: string
  harnessName: string
  issue: CheckIssue
  ruleId: string
  ruleLabel: string
  fix: string
  /** 对象定位：接插件 / 孔位 / 分支段；没有具体对象时显示「整条线束」。 */
  objects: string[]
}

export interface ErcFilter {
  keyword: string
  level: '' | 'error' | 'warn'
  family: '' | 'electrical' | 'manufacturing'
  harnessId: string
}

export interface ErcSummary {
  total: number
  errors: number
  warnings: number
  electrical: number
  manufacturing: number
}

/** 问题里涉及的接插件 id → 显示编号；孔位/分支段直接照抄已有标签。 */
export function issueObjects(
  issue: CheckIssue,
  connectorName: Map<string, string>
): string[] {
  const out: string[] = []
  for (const id of issue.connectors ?? []) {
    const name = connectorName.get(id) ?? id
    if (name) out.push(`接插件 ${name}`)
  }
  for (const pin of issue.pins ?? []) {
    if (pin) out.push(`孔位 ${pin}`)
  }
  for (const seg of issue.segments ?? []) {
    if (seg) out.push(`分支段 ${seg}`)
  }
  return [...new Set(out)]
}

export function buildErcEntries(
  harnesses: {
    id: string
    code: string
    name: string
    connectors: { id: string; code: string }[]
    issues: CheckIssue[]
  }[]
): ErcEntry[] {
  const entries: ErcEntry[] = []
  for (const harness of harnesses) {
    const nameMap = new Map(
      harness.connectors.map((item) => [item.id, item.code.trim() || item.id])
    )
    harness.issues.forEach((issue, index) => {
      const meta = ruleMetaOf(issue.rule)
      const objects = issueObjects(issue, nameMap)
      entries.push({
        key: `${harness.id}:${issue.rule}:${index}`,
        harnessId: harness.id,
        harnessCode: harness.code,
        harnessName: harness.name,
        issue,
        ruleId: meta.id,
        ruleLabel: meta.label,
        fix: meta.fix,
        objects: objects.length ? objects : ['整条线束']
      })
    })
  }
  return entries.sort((a, b) => {
    if (a.issue.level !== b.issue.level) return a.issue.level === 'error' ? -1 : 1
    if (a.harnessCode !== b.harnessCode) return a.harnessCode.localeCompare(b.harnessCode)
    return a.ruleId.localeCompare(b.ruleId)
  })
}

export function filterErcEntries(entries: ErcEntry[], filter: ErcFilter): ErcEntry[] {
  const keyword = filter.keyword.trim().toLowerCase()
  return entries.filter((entry) => {
    if (filter.level && entry.issue.level !== filter.level) return false
    if (filter.family && entry.issue.family !== filter.family) return false
    if (filter.harnessId && entry.harnessId !== filter.harnessId) return false
    if (!keyword) return true
    const haystack = [
      entry.harnessCode,
      entry.harnessName,
      entry.ruleId,
      entry.ruleLabel,
      entry.issue.title,
      entry.issue.detail,
      entry.fix,
      ...entry.objects
    ]
      .join(' ')
      .toLowerCase()
    return haystack.includes(keyword)
  })
}

export function summarizeErc(entries: ErcEntry[]): ErcSummary {
  const summary: ErcSummary = {
    total: entries.length,
    errors: 0,
    warnings: 0,
    electrical: 0,
    manufacturing: 0
  }
  for (const entry of entries) {
    if (entry.issue.level === 'error') summary.errors += 1
    else summary.warnings += 1
    if (entry.issue.family === 'electrical') summary.electrical += 1
    else summary.manufacturing += 1
  }
  return summary
}
