/**
 * 文本差异（`ui/textDiff.ts`）：条目历史靠它把「从什么变成什么」标出来。
 */
import { describe, expect, it } from 'vitest'

import { diffChars, diffText, diffValue } from '../src/ui/textDiff'

/** 拼回「左侧删掉的原文」，方便断言。 */
const removed = (before: string, after: string) =>
  diffChars(before, after)
    .filter((seg) => seg.kind === '-')
    .map((seg) => seg.text)
    .join('')

const added = (before: string, after: string) =>
  diffChars(before, after)
    .filter((seg) => seg.kind === '+')
    .map((seg) => seg.text)
    .join('')

describe('diffChars', () => {
  it('相同时只有一段', () => {
    expect(diffChars('M10', 'M10')).toEqual([{ kind: '=', text: 'M10' }])
    expect(diffChars('', '')).toEqual([])
  })

  it('只挑出改掉的那一段（不改的当上下文）', () => {
    const segs = diffChars('内六角花形半沉头螺钉', '内六角花形沉头螺钉')
    expect(segs[0]).toEqual({ kind: '=', text: '内六角花形' })
    expect(removed('内六角花形半沉头螺钉', '内六角花形沉头螺钉')).toBe('半')
    expect(added('内六角花形半沉头螺钉', '内六角花形沉头螺钉')).toBe('')
  })

  it('整段新增 / 整段删除', () => {
    expect(diffChars('', 'Q320')).toEqual([{ kind: '+', text: 'Q320' }])
    expect(diffChars('Q320', '')).toEqual([{ kind: '-', text: 'Q320' }])
  })

  it('emoji 之类按码点切，不会劈成半个字符', () => {
    expect(added('好', '好👍')).toBe('👍')
  })
})

describe('diffText', () => {
  it('行数相同时逐行比，只高亮动了的那一行', () => {
    const segs = diffText('Q320\nQ324\n', 'Q320\nYQ324\n')
    const marks = segs.filter((seg) => seg.kind !== '=')
    expect(marks.map((seg) => seg.kind + seg.text)).toEqual(['+Y'])
  })

  it('行数不同时整段剥前后缀（加一行就是一行新增）', () => {
    const before = 'Q320'
    const after = 'Q320\nQ324'
    expect(added(before, after)).toBe('\nQ324')
    expect(removed(before, after)).toBe('')
  })
})

describe('diffValue（界面直接用这个）', () => {
  it('只改一两个字：就地标字，上下文留着', () => {
    expect(diffValue('M10', 'M12')).toEqual([
      { kind: '=', text: 'M1' },
      { kind: '-', text: '0' },
      { kind: '+', text: '2' }
    ])
  })

  it('整句换掉：旧的整行划掉、新的另起一行', () => {
    const segs = diffValue('六角头自攻锁紧螺钉', '内六角花形半沉头螺钉')
    expect(segs).toEqual([
      { kind: '-', text: '六角头自攻锁紧螺钉' },
      { kind: '=', text: '\n' },
      { kind: '+', text: '内六角花形半沉头螺钉' }
    ])
  })

  it('多行的块按行比：只把删掉的那几行标出来', () => {
    const before = 'Q320\nQ324\nQ325'
    const after = 'Q320\nQ324'
    const segs = diffValue(before, after)
    const marks = segs.filter((seg) => seg.kind !== '=').map((seg) => seg.kind + seg.text)
    expect(marks).toEqual(['-\nQ325'])
  })
})
