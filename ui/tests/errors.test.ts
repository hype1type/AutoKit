/**
 * 错误诊断层：**报得出来、查得到、抄得走**。
 *
 * 这三件事以前都缺：Tauri command 失败抛的是字符串，`String(err)` 只得到
 * `[object Object]`；未捕获的异常只进浏览器控制台（打包后等于消失）；用户报障时
 * 只能口头描述。
 */
import { describe, expect, it, vi, beforeEach } from 'vitest'

const logUi = vi.fn(async (_level: string, _text: string) => {})
const copyText = vi.fn(async (_text: string) => {})
const message = vi.fn((_options: unknown) => {})

vi.mock('element-plus', () => ({ ElMessage: (options: unknown) => message(options) }))
vi.mock('../src/api/system', () => ({
  logUi: (level: string, text: string) => logUi(level, text),
  recentLogs: async () => '2026-11-09 21:00:00 INFO 启动'
}))
vi.mock('../src/api/clipboard', () => ({ copyText: (text: string) => copyText(text) }))
vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({
    activeTool: 'page:测试页',
    info: { version: '1.17.0', baseDir: '/data' },
    setStatus: vi.fn()
  })
}))

const { describeError, reportError, copyDiagnosis } = await import('../src/ui/errors')

beforeEach(() => {
  logUi.mockClear()
  message.mockClear()
  copyText.mockClear()
})

describe('describeError', () => {
  it('后端抛的字符串原样保留（不被 String() 变成 [object Object]）', () => {
    expect(describeError('脚本不存在：x.py')).toBe('脚本不存在：x.py')
  })

  it('Error 带消息和栈的前几行', () => {
    const text = describeError(new Error('boom'))
    expect(text).toContain('boom')
  })

  it('普通对象转成 JSON，不是 [object Object]', () => {
    expect(describeError({ code: 42 })).toBe('{"code":42}')
  })

  it('null / undefined 也有话说', () => {
    expect(describeError(null)).toBe('（空错误）')
  })
})

describe('reportError', () => {
  it('写后端日志（关掉程序后仍查得到）', () => {
    reportError('读页面失败', '读取页面')
    expect(logUi).toHaveBeenCalledWith('error', expect.stringContaining('读页面失败'))
  })

  it('同一条错误连报只提示一次（渲染循环不该刷屏）', () => {
    reportError('同一个错误', '渲染')
    reportError('同一个错误', '渲染')
    expect(message).toHaveBeenCalledTimes(1)
  })
})

describe('copyDiagnosis', () => {
  it('把版本、工具页和最近日志一起复制走', async () => {
    expect(await copyDiagnosis()).toBe(true)
    const text = copyText.mock.calls[0][0]
    expect(text).toContain('1.17.0')
    expect(text).toContain('page:测试页')
    expect(text).toContain('最近日志')
  })
})
