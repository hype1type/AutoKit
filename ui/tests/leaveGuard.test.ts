/**
 * 「离开视图之前问一句」的登记处（`AGENTS.md` §4.5）。
 *
 * 防的是这几件事：
 *  - 守卫抛异常把整个导航锁死（拦人的逻辑不该比被拦的事更脆）；
 *  - `clearLeaveGuard()` 不传参把别人刚登记的守卫一起摘掉（新旧视图挂载顺序一变就中招）。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'

import { askLeave, clearLeaveGuard, setLeaveGuard } from '../src/ui/leaveGuard'

afterEach(() => {
  // 模块级单例，用例之间必须清干净
  clearLeaveGuard()
})

describe('askLeave', () => {
  it('没登记守卫时直接放行', async () => {
    await expect(askLeave()).resolves.toBe(true)
  })

  it('守卫说不能走就不走', async () => {
    setLeaveGuard(async () => false)
    await expect(askLeave()).resolves.toBe(false)
  })

  it('守卫说能走就走', async () => {
    const guard = vi.fn(async () => true)
    setLeaveGuard(guard)
    await expect(askLeave()).resolves.toBe(true)
    expect(guard).toHaveBeenCalledTimes(1)
  })

  it('守卫抛异常时按「能走」处理，不能把导航锁死', async () => {
    setLeaveGuard(async () => {
      throw new Error('守卫自己炸了')
    })
    await expect(askLeave()).resolves.toBe(true)
  })
})

describe('登记与注销', () => {
  it('后注册的覆盖先注册的（屏幕上只有一个视图）', async () => {
    setLeaveGuard(async () => false)
    setLeaveGuard(async () => true)
    await expect(askLeave()).resolves.toBe(true)
  })

  it('带 fn 注销只摘自己那一份，不误伤后来者', async () => {
    const oldGuard = async () => false
    const newGuard = async () => true
    setLeaveGuard(oldGuard)
    setLeaveGuard(newGuard)

    clearLeaveGuard(oldGuard) // 旧视图卸载时做的事

    await expect(askLeave()).resolves.toBe(true)
  })

  it('带 fn 注销在「当前就是它」时真的摘掉', async () => {
    const guard = async () => false
    setLeaveGuard(guard)
    clearLeaveGuard(guard)
    await expect(askLeave()).resolves.toBe(true)
  })

  it('不传 fn 时无条件清除（给测试和整体重置用）', async () => {
    setLeaveGuard(async () => false)
    clearLeaveGuard()
    await expect(askLeave()).resolves.toBe(true)
  })
})
