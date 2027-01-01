/**
 * 设置 → 更新说明的纯逻辑（`ui/releaseNotes.ts`）与内置数据完整性。
 *
 * 这里钉住两件事：
 * 1. 搜索 / 类型筛选 / 计数 / 当前版本判断的规则，不依赖组件也能回归；
 * 2. 历史数据覆盖所有版本且结构完整，最新一条必须跟 `package.json` 的版本对齐，
 *    防止以后升版本号忘了补更新说明。
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

import { describe, expect, it } from 'vitest'

import {
  RELEASES,
  adjacentReleases,
  countReleasesByKind,
  filterReleases,
  findCurrentRelease,
  isCurrentRelease,
  normalizeVersion,
  releaseKinds,
  releaseSearchText,
  resolveSelection
} from '../src/ui/releaseNotes'

const pkg = JSON.parse(readFileSync(join(process.cwd(), 'package.json'), 'utf8')) as { version: string }

describe('更新记录数据', () => {
  it('按版本号从新到旧排列，版本号不重复', () => {
    expect(RELEASES.length).toBeGreaterThan(0)
    const versions = RELEASES.map((release) => release.version)
    expect(new Set(versions).size).toBe(versions.length)
    const sorted = [...versions].sort((a, b) => compareVersion(b, a))
    expect(versions).toEqual(sorted)
  })

  it('每条记录都有完整字段，且至少包含一段非空更新内容', () => {
    for (const release of RELEASES) {
      expect(release.version).toMatch(/^\d+\.\d+\.\d+$/)
      expect(release.date).toMatch(/^\d{4}-\d{2}-\d{2}$/)
      expect(release.title.trim()).not.toBe('')
      expect(release.summary.trim()).not.toBe('')
      expect(release.modules.length).toBeGreaterThan(0)
      expect(release.sections.length).toBeGreaterThan(0)
      for (const section of release.sections) {
        expect(['feat', 'opt', 'fix']).toContain(section.kind)
        expect(section.items.length).toBeGreaterThan(0)
        for (const item of section.items) expect(item.trim()).not.toBe('')
      }
    }
  })

  it('覆盖全部历史版本：最新记录与 package.json 版本一致，并保留最早记录', () => {
    expect(RELEASES[0]?.version).toBe(pkg.version)
    expect(RELEASES.some((release) => release.version === '1.3.0')).toBe(true)
    expect(RELEASES.length).toBeGreaterThanOrEqual(78)
  })
})

describe('版本号与筛选规则', () => {
  it('版本号比较时忽略 v 前缀与空白', () => {
    expect(normalizeVersion(' v1.30.49 ')).toBe('1.30.49')
    expect(normalizeVersion('1.30.49')).toBe('1.30.49')
    expect(normalizeVersion(undefined)).toBe('')
  })

  it('按类型统计版本数量，并受搜索词限制', () => {
    const counts = countReleasesByKind(RELEASES)
    expect(counts.all).toBe(RELEASES.length)
    expect(counts.feat + counts.opt + counts.fix).toBeGreaterThanOrEqual(counts.all)
    const narrowed = countReleasesByKind(RELEASES, '1.30.49')
    expect(narrowed.all).toBe(1)
    expect(narrowed.opt).toBe(1)
  })

  it('搜索支持版本号带不带 v、标题、摘要、模块与条目内容', () => {
    expect(filterReleases(RELEASES, 'v1.30.47').map((release) => release.version)).toEqual(['1.30.47'])
    expect(filterReleases(RELEASES, '1.30.47').map((release) => release.version)).toEqual(['1.30.47'])
    const byTitle = filterReleases(RELEASES, '连线模式')
    expect(byTitle[0]?.version).toBe('1.30.47')
    const byModule = filterReleases(RELEASES, 'MCP 接入')
    expect(byModule.some((release) => release.version === '1.30.49')).toBe(false)
    expect(byModule.some((release) => release.version === '1.30.44')).toBe(true)
    const byItem = filterReleases(RELEASES, '预览、校验、提交、复验')
    expect(byItem.some((release) => release.version === '1.30.41')).toBe(true)
  })

  it('多个关键词需要同时命中', () => {
    expect(filterReleases(RELEASES, '1.30.47 分支点').map((release) => release.version)).toEqual(['1.30.47'])
    expect(filterReleases(RELEASES, '1.30.47 不存在的词')).toEqual([])
  })

  it('类型筛选只保留含该类型条目的版本', () => {
    const fixes = filterReleases(RELEASES, '', 'fix')
    expect(fixes.length).toBeGreaterThan(0)
    expect(fixes.every((release) => releaseKinds(release).includes('fix'))).toBe(true)
    expect(fixes.some((release) => release.version === '1.30.49')).toBe(true)
    expect(fixes.some((release) => release.version === '1.30.46')).toBe(false)
  })

  it('搜索文本包含可检索的全部字段，且为小写', () => {
    const latest = RELEASES[0]!
    const text = releaseSearchText(latest)
    expect(text).toContain(latest.version)
    expect(text).toContain(`v${latest.version}`)
    expect(text).toContain('线束图')
    expect(text).toBe(text.toLowerCase())
  })
})

describe('当前版本与界面提示', () => {
  it('当前版本按归一化后的版本号识别', () => {
    const release = RELEASES[0]!
    expect(isCurrentRelease(release, ` v${release.version} `)).toBe(true)
    expect(isCurrentRelease(release, '0.0.1')).toBe(false)
    expect(isCurrentRelease(release, undefined)).toBe(false)
    expect(findCurrentRelease(RELEASES, release.version)?.version).toBe(release.version)
  })

  it('筛选后保持当前选中项，原选中项被筛掉时落到第一条', () => {
    expect(resolveSelection(RELEASES, '1.30.47')).toBe('1.30.47')
    expect(resolveSelection(RELEASES.filter((release) => release.version === '1.30.49'), '1.30.47')).toBe('1.30.49')
    expect(resolveSelection([], '1.30.47')).toBeNull()
  })

  it('详情底部导航按完整历史顺序取更新 / 更早版本', () => {
    const latest = RELEASES[0]!
    const second = RELEASES[1]!
    const third = RELEASES[2]!
    const latestNav = adjacentReleases(RELEASES, latest.version)
    expect(latestNav.newer).toBeNull()
    expect(latestNav.older?.version).toBe(second.version)
    const secondNav = adjacentReleases(RELEASES, second.version)
    expect(secondNav.newer?.version).toBe(latest.version)
    expect(secondNav.older?.version).toBe(third.version)

    const middle = adjacentReleases(RELEASES, '1.30.28')
    expect(middle.newer?.version).toBe('1.30.29')
    expect(middle.older?.version).toBe('1.30.27')

    const earliest = RELEASES[RELEASES.length - 1]!
    expect(adjacentReleases(RELEASES, earliest.version).older).toBeNull()
    expect(adjacentReleases(RELEASES, '不存在')).toEqual({ newer: null, older: null })
  })
})

function compareVersion(a: string, b: string): number {
  const pa = a.split('.').map(Number)
  const pb = b.split('.').map(Number)
  for (let index = 0; index < 3; index += 1) {
    const diff = (pa[index] ?? 0) - (pb[index] ?? 0)
    if (diff !== 0) return diff
  }
  return 0
}
