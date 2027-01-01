/** 双端同步面板的纯展示换算。 */
import { describe, expect, it } from 'vitest'

import { fmtBytes, parseQrAddress, syncModeLabel } from '../src/ui/syncFormat'

describe('双端同步格式', () => {
  it('字节数按量级换单位', () => {
    expect(fmtBytes(0)).toBe('0 B')
    expect(fmtBytes(-1)).toBe('0 B')
    expect(fmtBytes(Number.NaN)).toBe('0 B')
    expect(fmtBytes(512)).toBe('512 B')
    expect(fmtBytes(1536)).toBe('1.5 KB')
    expect(fmtBytes(20 * 1024)).toBe('20 KB')
    expect(fmtBytes(3.5 * 1024 * 1024)).toBe('3.5 MB')
    expect(fmtBytes(2 * 1024 * 1024 * 1024)).toBe('2.00 GB')
  })

  it('同步方式标签', () => {
    expect(syncModeLabel('incremental')).toBe('增量同步')
    expect(syncModeLabel('overwrite')).toBe('覆盖同步')
    expect(syncModeLabel('incremental', false)).toBe('增量同步（不含 library）')
    expect(syncModeLabel('overwrite', true)).toBe('覆盖同步（含 library）')
  })

  it('二维码地址解析：只接受合法 IPv4 与端口', () => {
    expect(parseQrAddress(' 192.168.31.16:47821 ')).toBe('192.168.31.16:47821')
    expect(parseQrAddress('autokit-sync://192.168.31.16:47821')).toBe('192.168.31.16:47821')
    expect(parseQrAddress('http://192.168.31.16:47821/')).toBe('192.168.31.16:47821')
    expect(parseQrAddress('192.168.31.16')).toBe('192.168.31.16:47821')
    expect(parseQrAddress('192.168.31.16:0')).toBe('')
    expect(parseQrAddress('192.168.31.16:65536')).toBe('')
    expect(parseQrAddress('999.168.31.16:47821')).toBe('')
    expect(parseQrAddress('hello world')).toBe('')
    expect(parseQrAddress('')).toBe('')
  })
})