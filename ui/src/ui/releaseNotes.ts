/**
 * 设置 → 更新说明：数据读取、筛选与计数。
 *
 * 版本数据全部放在 `releaseNotesData.json`，按发布时间倒序；这里只负责把
 * 搜索、类型筛选、当前版本判断等规则提成纯函数，组件只负责展示与选中 / 返回交互。
 */

import raw from './releaseNotesData.json'

export type ReleaseKind = 'feat' | 'opt' | 'fix'
export type ReleaseFilterKind = 'all' | ReleaseKind

export interface ReleaseSection {
  kind: ReleaseKind
  items: string[]
}

export interface ReleaseNote {
  version: string
  date: string
  title: string
  summary: string
  modules: string[]
  sections: ReleaseSection[]
}

export const RELEASE_KINDS: readonly { value: ReleaseKind; label: string }[] = [
  { value: 'feat', label: '新功能' },
  { value: 'opt', label: '优化' },
  { value: 'fix', label: '修复' }
]

export const RELEASE_FILTERS: readonly { value: ReleaseFilterKind; label: string }[] = [
  { value: 'all', label: '全部' },
  ...RELEASE_KINDS
]

export const RELEASE_KIND_LABEL: Readonly<Record<ReleaseKind, string>> = {
  feat: '新功能',
  opt: '优化',
  fix: '修复'
}

/** 全部历史版本，数据文件已按新版本在前排好序。 */
export const RELEASES: readonly ReleaseNote[] = raw as unknown as ReleaseNote[]

/** 版本号去掉前缀 v 与空白，方便把包版本和更新记录版本对齐。 */
export function normalizeVersion(version: string | null | undefined): string {
  return String(version ?? '')
    .trim()
    .replace(/^v/i, '')
}

/** 这个版本实际包含哪些更新类型（按新功能 → 优化 → 修复固定顺序）。 */
export function releaseKinds(release: ReleaseNote): ReleaseKind[] {
  return RELEASE_KINDS.map((item) => item.value).filter((kind) =>
    release.sections.some((section) => section.kind === kind && section.items.length > 0)
  )
}

/** 搜索范围：版本号（带不带 v 都能搜）、标题、摘要、模块与全部条目。 */
export function releaseSearchText(release: ReleaseNote): string {
  return [
    release.version,
    `v${release.version}`,
    release.title,
    release.summary,
    release.modules.join(' '),
    ...release.sections.flatMap((section) => section.items)
  ]
    .join(' ')
    .toLowerCase()
}

/**
 * 按关键词与更新类型筛选版本。
 *
 * 关键词按空格拆成多个词时必须同时命中；类型筛选匹配包含该类型条目的版本。
 */
export function filterReleases(
  releases: readonly ReleaseNote[],
  query: string,
  kind: ReleaseFilterKind = 'all'
): ReleaseNote[] {
  const tokens = String(query ?? '')
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
  return releases.filter((release) => {
    if (kind !== 'all' && !releaseKinds(release).includes(kind)) return false
    if (tokens.length === 0) return true
    const haystack = releaseSearchText(release)
    return tokens.every((token) => haystack.includes(token))
  })
}

/** 各筛选页签上的数量：受搜索词影响，但不受当前选中的类型影响。 */
export function countReleasesByKind(
  releases: readonly ReleaseNote[],
  query = ''
): Record<ReleaseFilterKind, number> {
  const base = filterReleases(releases, query, 'all')
  const counts: Record<ReleaseFilterKind, number> = {
    all: base.length,
    feat: 0,
    opt: 0,
    fix: 0
  }
  for (const release of base) {
    for (const kind of releaseKinds(release)) counts[kind] += 1
  }
  return counts
}

/** 当前运行版本是否就是这条记录。 */
export function isCurrentRelease(release: ReleaseNote, currentVersion: string | null | undefined): boolean {
  const current = normalizeVersion(currentVersion)
  return current !== '' && normalizeVersion(release.version) === current
}

/** 在当前历史里查找当前版本记录。 */
export function findCurrentRelease(
  releases: readonly ReleaseNote[],
  currentVersion: string | null | undefined
): ReleaseNote | null {
  return releases.find((release) => isCurrentRelease(release, currentVersion)) ?? null
}

/** 在筛选后的列表里保持选中项；原选中项被筛掉时自动落到第一条。 */
export function resolveSelection(
  releases: readonly ReleaseNote[],
  selectedVersion: string | null | undefined
): string | null {
  if (selectedVersion && releases.some((release) => release.version === selectedVersion)) {
    return selectedVersion
  }
  return releases[0]?.version ?? null
}

/** 版本详情底部的新旧版本导航：按完整历史顺序取相邻两条。 */
export function adjacentReleases(
  releases: readonly ReleaseNote[],
  version: string | null | undefined
): { newer: ReleaseNote | null; older: ReleaseNote | null } {
  const index = releases.findIndex((release) => release.version === version)
  if (index < 0) return { newer: null, older: null }
  return {
    newer: releases[index - 1] ?? null,
    older: releases[index + 1] ?? null
  }
}
