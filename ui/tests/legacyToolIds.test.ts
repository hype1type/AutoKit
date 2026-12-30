import { describe, expect, it } from 'vitest'

import { migratePaneFolded, normalizeToolId } from '../src/ui/legacyToolIds'

describe('旧版工具 id 迁移', () => {
  it('electric 折算为 connector_library，其它 id 原样返回', () => {
    expect(normalizeToolId('electric')).toBe('connector_library')
    expect(normalizeToolId('connector_library')).toBe('connector_library')
    expect(normalizeToolId('harness')).toBe('harness')
  })

  it('目录折叠旧键迁移到新键，新键存在时不覆盖', () => {
    expect(migratePaneFolded({ electric: true, harness: false })).toEqual({
      connector_library: true,
      harness: false
    })
    expect(migratePaneFolded({ electric: true, connector_library: false })).toEqual({
      connector_library: false
    })
  })
})
