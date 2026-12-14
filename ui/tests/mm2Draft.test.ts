import { describe, expect, it } from 'vitest'

import { keepMm2Draft, showMm2, typeMm2 } from '../src/ui/mm2Draft'

/**
 * 线径格子打不进小数点这件事，根子在「每按一个键就把输入串规范化回写」：
 * 打 `1.` 的瞬间被回写成 `1`，小数点当场消失，再打 `5` 就成了 15 mm²。
 * 这三条规则就是修法，组件（`components/common/Mm2Input.vue`）只负责把草稿接进 `el-input`。
 */
describe('线径草稿', () => {
  it('打「1.」时显示还是「1.」，数据已经是 1 mm²', () => {
    const typed = typeMm2('1.')
    expect(typed.draft).toBe('1.')
    expect(typed.value).toBe(100)
    // 关键：显示走草稿，所以小数点不会被格式化掉
    expect(showMm2(typed.draft, typed.value)).toBe('1.')
  })

  it('接着打「1.5」得 150，显示照原样', () => {
    const typed = typeMm2('1.5')
    expect(typed.value).toBe(150)
    expect(showMm2(typed.draft, typed.value)).toBe('1.5')
  })

  it('只有一个小数点也留得住（用户刚按下键的那一刻）', () => {
    expect(showMm2('.', typeMm2('.').value)).toBe('.')
    expect(showMm2('0.', typeMm2('0.').value)).toBe('0.')
  })

  it('0.35 / 0.75 这种两位小数不被四舍五入', () => {
    expect(typeMm2('0.35').value).toBe(35)
    expect(typeMm2('0.75').value).toBe(75)
    expect(showMm2('0.35', 35)).toBe('0.35')
  })

  it('自己打字引起的变更：草稿要留（否则小数点又被吞）', () => {
    expect(keepMm2Draft('1.', 100)).toBe(true)
    expect(keepMm2Draft('1.5', 150)).toBe(true)
    expect(keepMm2Draft('.', null)).toBe(true)
  })

  it('外部改的线径：草稿作废，回到格式化显示', () => {
    // 从孔位同步成 2.5，而输入框里还停着「1.」
    expect(keepMm2Draft('1.', 250)).toBe(false)
    expect(keepMm2Draft('1.5', null)).toBe(false)
  })

  it('没有草稿时按数据格式化，空值显示空串而不是 0', () => {
    expect(showMm2(null, 150)).toBe('1.5')
    expect(showMm2(null, 100)).toBe('1')
    expect(showMm2(null, 35)).toBe('0.35')
    expect(showMm2(null, null)).toBe('')
  })

  it('认不出的字不猜成 0，落盘点时就变空', () => {
    expect(typeMm2('abc').value).toBeNull()
    expect(typeMm2('').value).toBeNull()
    expect(typeMm2('1.5mm²').value).toBe(150)
  })
})