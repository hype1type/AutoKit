/**
 * blob URL 的建与回收。
 *
 * 这些 URL 不会自己回收（`AGENTS.md` §1.4），建了不还就是几十份原图躺在内存里。
 * 这里钉的是「还」这一半：换 URL 时还、卸载时整表还、空值不误伤。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { makeBlobUrl, releaseBlobUrl, releaseBlobUrls } from '../src/ui/blobUrl'

/** 被 revoke 的 URL，按调用顺序记下来。 */
let revoked: string[] = []
let seq = 0

beforeEach(() => {
  revoked = []
  seq = 0
  // jsdom 不保证实现这两个方法，直接装替身（本文件不需要真的造出 blob）
  URL.createObjectURL = vi.fn(() => `blob:carre/${(seq += 1)}`) as typeof URL.createObjectURL
  URL.revokeObjectURL = vi.fn((url: string) => {
    revoked.push(url)
  }) as typeof URL.revokeObjectURL
})

afterEach(() => {
  vi.restoreAllMocks()
})

describe('makeBlobUrl', () => {
  it('ArrayBuffer 会被包成 Blob 再交给 createObjectURL', () => {
    const bytes = new Uint8Array([1, 2, 3]).buffer
    const url = makeBlobUrl(bytes)

    expect(url).toBe('blob:carre/1')
    const arg = vi.mocked(URL.createObjectURL).mock.calls[0]?.[0]
    expect(arg).toBeInstanceOf(Blob)
    expect((arg as Blob).size).toBe(3)
  })

  it('Blob 原样传进去（不再套一层）', () => {
    const blob = new Blob(['abc'])
    makeBlobUrl(blob)

    expect(vi.mocked(URL.createObjectURL).mock.calls[0]?.[0]).toBe(blob)
  })
})

describe('releaseBlobUrl', () => {
  it('回收一个建过的 URL', () => {
    releaseBlobUrl('blob:carre/9')
    expect(revoked).toEqual(['blob:carre/9'])
  })

  it('空值安全跳过（没建过就别 revoke 别人的）', () => {
    releaseBlobUrl(null)
    releaseBlobUrl(undefined)
    releaseBlobUrl('')
    expect(revoked).toEqual([])
    expect(URL.revokeObjectURL).not.toHaveBeenCalled()
  })
})

describe('releaseBlobUrls', () => {
  it('整表回收并清空，组件卸载时不会再留着一堆死 URL', () => {
    const map: Record<string, string> = {
      a: 'blob:carre/1',
      b: 'blob:carre/2',
      c: ''
    }

    releaseBlobUrls(map)

    expect(revoked.sort()).toEqual(['blob:carre/1', 'blob:carre/2'])
    expect(Object.keys(map)).toEqual([])
  })

  it('空表不出错', () => {
    const map: Record<string, string> = {}
    releaseBlobUrls(map)
    expect(revoked).toEqual([])
  })
})
