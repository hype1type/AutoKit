/**
 * 多端能力过滤的纯函数测试（`ui/platform.ts`）。
 * Android 范围：标准件与电气都可编辑、数据工具隐藏、设置保留。
 */
import { describe, expect, it } from 'vitest'

import type { PlatformCapabilities } from '../src/api/system'
import {
  desktopCapabilities,
  joinDisplayPath,
  pathSepOf,
  toolAllowed,
  waitForBackendReady
} from '../src/ui/platform'
import { visibleTabs } from '../src/ui/settingsForm'

const android: PlatformCapabilities = {
  platform: 'android',
  standardParts: 'readWrite',
  electrical: 'readWrite',
  dataTools: false,
  multiWindow: false,
  customDataRoot: true,
  catia: false,
  pythonKb: false,
  nativePrint: false,
  folderReveal: false,
  clipboardImage: false,
  imageCrop: false,
  desktopWindow: false
}

describe('平台能力过滤', () => {
  it('Windows 默认全开：数据工具与自建页可见，标准件可编辑', () => {
    expect(desktopCapabilities.standardParts).toBe('readWrite')
    expect(toolAllowed('template', desktopCapabilities)).toBe(true)
    expect(toolAllowed('recycle', desktopCapabilities)).toBe(true)
    expect(toolAllowed('page:my-tool', desktopCapabilities)).toBe(true)
  })

  it('Android 隐藏数据工具，但保留设置、回收站、标准件与电气入口', () => {
    expect(toolAllowed('template', android)).toBe(false)
    expect(toolAllowed('recycle', android)).toBe(true)
    expect(toolAllowed('page:my-tool', android)).toBe(false)
    expect(toolAllowed('settings', android)).toBe(true)
    expect(toolAllowed('parser', android)).toBe(true)
    expect(toolAllowed('terminal', android)).toBe(true)
    expect(toolAllowed('harness', android)).toBe(true)
  })

  it('Android 标准件与电气能力都开放写入', () => {
    expect(android.standardParts).toBe('readWrite')
    expect(android.electrical).toBe('readWrite')
  })

  it('Android 设置保留外观、三类代号册、线束颜色、双端同步、MCP 接入、更新说明、关于；隐藏外部程序与备份清理', () => {
    expect(visibleTabs(android).map((tab) => tab.value)).toEqual([
      'look',
      'terminal',
      'harness-code',
      'connector-code',
      'harness-colors',
      'sync',
      'mcp',
      'updates',
      'about'
    ])
    expect(visibleTabs(android).map((tab) => tab.value)).not.toContain('paths')
    expect(visibleTabs(android).map((tab) => tab.value)).not.toContain('data')
    expect(visibleTabs(android).map((tab) => tab.value)).not.toContain('clean')
    expect(visibleTabs(desktopCapabilities).map((tab) => tab.value)).toContain('paths')
    expect(visibleTabs(desktopCapabilities).map((tab) => tab.value)).toContain('mcp')
  })

  it('路径展示按目录本身的分隔符拼接', () => {
    expect(joinDisplayPath('D:\\AutoKitData', 'harness', 'p-0001')).toBe(
      'D:\\AutoKitData\\harness\\p-0001'
    )
    expect(joinDisplayPath('/storage/emulated/0/AutoKitData/', 'harness', 'p-0001')).toBe(
      '/storage/emulated/0/AutoKitData/harness/p-0001'
    )
    expect(pathSepOf('D:\\AutoKitData')).toBe('\\')
    expect(pathSepOf('/storage/emulated/0/AutoKitData')).toBe('/')
  })
})

describe('等待后端 AppState 就绪', () => {
  it('冷启动前几次报 state not managed 时继续重试，成功后就返回', async () => {
    let calls = 0
    await waitForBackendReady(
      async () => {
        calls += 1
        if (calls < 3) throw new Error('state not managed')
        return true
      },
      5,
      0
    )
    expect(calls).toBe(3)
  })

  it('一直不就绪时把最后一次错误抛出来，不会静默吞掉', async () => {
    let calls = 0
    await expect(
      waitForBackendReady(
        async () => {
          calls += 1
          throw new Error(`not ready ${calls}`)
        },
        3,
        0
      )
    ).rejects.toThrow('not ready 3')
    expect(calls).toBe(3)
  })
})
