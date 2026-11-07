/**
 * 搜索词解析（前端这一份）。
 *
 * 主要跑的是 `testdata/query_cases.json` —— 同一份文件后端
 * （`crates/carre-tauri/src/query.rs` 的 `shared_cases_with_frontend`）也在跑。
 * 两份实现靠「记得同时改」是守不住的，共用用例才是护栏（`AGENTS.md` §1.1）。
 */
import { afterEach, describe, expect, it } from 'vitest'

import casesFile from '../../testdata/query_cases.json'
import { matchesQuery, matchesRegex, parseQuery, searchHint, setRegexSearch } from '../src/ui/query'

interface Case {
  input: string
  why?: string
  groups: string[][]
  hit: string[]
  miss: string[]
}

const cases = (casesFile as { cases: Case[] }).cases

afterEach(() => {
  setRegexSearch(false)
})

describe('共享基准用例', () => {
  it('文件本身不能是空的', () => {
    expect(cases.length).toBeGreaterThan(10)
  })

  for (const item of cases) {
    it(`「${item.input}」${item.why ? `：${item.why}` : ''}`, () => {
      const groups = parseQuery(item.input)
      expect(groups).toEqual(item.groups)

      for (const text of item.hit) {
        expect(matchesQuery(text, groups), `应该命中：${text}`).toBe(true)
      }
      for (const text of item.miss) {
        expect(matchesQuery(text, groups), `不该命中：${text}`).toBe(false)
      }
    })
  }
})

describe('正则模式', () => {
  it('开了之后整串当一个忽略大小写的正则', () => {
    setRegexSearch(true)
    // groups 在这里只当「装正则的壳」用：正则模式下拼成一整串
    expect(matchesQuery('Q120 焊接螺柱', [['q1.*螺柱']])).toBe(true)
    expect(matchesQuery('Q210 螺钉', [['q1.*螺柱']])).toBe(false)
  })

  it('写错的正则按「不命中」处理，不把页面炸掉', () => {
    setRegexSearch(true)
    expect(matchesQuery('随便什么', [['[']])).toBe(false)
  })

  it('空正则等于不筛', () => {
    setRegexSearch(true)
    expect(matchesRegex('随便什么', '   ')).toBe(true)
  })

  it('提示文案跟着模式切换', () => {
    expect(searchHint()).toBe('空格=且，中文逗号=或')
    setRegexSearch(true)
    expect(searchHint()).toBe('正则表达式（忽略大小写）')
  })
})

describe('matchesQuery 的边界', () => {
  it('没有词时一律命中（空查询不筛东西）', () => {
    expect(matchesQuery('任意', parseQuery(''))).toBe(true)
    expect(matchesQuery('任意', [])).toBe(true)
  })

  it('大小写不敏感', () => {
    expect(matchesQuery('Q676B 六角螺栓', parseQuery('q676b'))).toBe(true)
  })
})
