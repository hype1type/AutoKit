import { describe, expect, it } from 'vitest'

import { bytesText } from '../src/ui/trashBytes'

describe('bytesText', () => {
  it('小文件报字节，不四舍五入成 0 KB', () => {
    expect(bytesText(1)).toBe('1 B')
    expect(bytesText(1023)).toBe('1023 B')
  })

  it('KB 取整，MB 留一位', () => {
    expect(bytesText(1024)).toBe('1 KB')
    expect(bytesText(38_676)).toBe('38 KB')
    expect(bytesText(1024 * 1024)).toBe('1.0 MB')
    expect(bytesText(1_468_006)).toBe('1.4 MB')
  })

  it('没数 / 0 / 负数给占位符，不显示 NaN', () => {
    expect(bytesText(0)).toBe('—')
    expect(bytesText(-5)).toBe('—')
    expect(bytesText(Number.NaN)).toBe('—')
  })
})