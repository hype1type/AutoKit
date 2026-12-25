/**
 * 多端能力过滤的纯函数测试（`ui/platform.ts`）。
 * Android 范围：标准件只读、数据工具隐藏、设置保留、电气照常可编辑。
 */
import { describe, expect, it } from 'vitest'

import type { PlatformCapabilities } from '../src/api/system'
import {
  desktopCapabilities,
  isStandardPartsTool,
  standardPartsReadOnly,
  toolAllowed
} from '../src/ui/platform'
import { visibleTabs } from '../src/ui/settingsForm'

const android: PlatformCapabilities = {
  platform: 'android',
  standardParts: 'readOnly',
  electrical: 'readWrite',
  dataTools: false,
  multiWindow: false,
  customDataRoot: true,
  catia: false,
  pythonKb: false,
  nativePrint: false,
  folderReveal: false,
  clipboardImage: false,
  desktopWindow: false
}

describe('平台能力过滤', () => {
  it('Windows 默认全开：数据工具与自建页可见', () => {
    expect(toolAllowed('template', desktopCapabilities)).toBe(true)
    expect(toolAllowed('recycle', desktopCapabilities)).toBe(true)
    expect(toolAllowed('page:my-tool', desktopCapabilities)).toBe(true)
    expect(standardPartsReadOnly(desktopCapabilities)).toBe(false)
  })

  it('Android 隐藏数据工具，但设置入口保留', () => {
    expect(toolAllowed('template', android)).toBe(false)
    expect(toolAllowed('recycle', android)).toBe(false)
    expect(toolAllowed('page:my-tool', android)).toBe(false)
    expect(toolAllowed('settings', android)).toBe(true)
    expect(toolAllowed('harness', android)).toBe(true)
  })

  it('Android 只有标准件组是只读，电气工具不在只读范围', () => {
    expect(isStandardPartsTool('parser')).toBe(true)
    expect(isStandardPartsTool('terminal')).toBe(true)
    expect(isStandardPartsTool('harness')).toBe(false)
    expect(isStandardPartsTool('settings')).toBe(false)
    expect(standardPartsReadOnly(android)).toBe(true)
  })

  it('Android 设置只留外观、线束颜色、关于（数据根入口）', () => {
    expect(visibleTabs(android).map((tab) => tab.value)).toEqual(['look', 'harness-colors', 'about'])
    expect(visibleTabs(desktopCapabilities).map((tab) => tab.value)).toContain('paths')
  })
})