/**
 * 模板编辑器弹窗的表单规则（`ui/src/ui/templateForms.ts`）。
 *
 * 这些规则原来埋在 `TemplateView.vue` 的 `confirmBlock` / `confirmColumn` 里，
 * 只能靠手点。最贵的一条是 `选项` 的拼装：每种块类型语义都不一样，错一次的表现
 * 分别是「脚本块选的脚本保存后没了」和「复制块里多出一个空块名」。
 */
import { describe, expect, it } from 'vitest'

import type { BlockDef, ColumnDef } from '../src/api/pages'
import {
  blankBlockForm,
  blankColumnForm,
  blockFormError,
  blockFormOf,
  blockFromForm,
  columnFormError,
  columnFormOf,
  columnFromForm,
  uniqueName
} from '../src/ui/templateForms'

function block(patch: Partial<BlockDef> = {}): BlockDef {
  return {
    键: '规格',
    显示名: '规格',
    类型: '文字',
    分组: '',
    占宽: '半栏',
    必填: false,
    单位: '',
    选项: [],
    说明: '',
    对齐: '居左',
    字号: '正常',
    ...patch
  }
}

function column(patch: Partial<ColumnDef> = {}): ColumnDef {
  return { 键: 'd', 表头: ['d'], 单位: '', 类型: '文字', 对齐: '', 宽度: 0, ...patch }
}

describe('uniqueName', () => {
  it('没占用就用原名，占用了从 2 开始加', () => {
    expect(uniqueName('新块', [])).toBe('新块')
    expect(uniqueName('新块', ['新块'])).toBe('新块2')
    expect(uniqueName('新块', ['新块', '新块2'])).toBe('新块3')
    expect(uniqueName('新块', ['新块2'])).toBe('新块')
  })
})

describe('块的表单', () => {
  it('新增时按类型编码起键：txt01，避开已有的', () => {
    expect(blankBlockForm([]).键).toBe('txt01')
    expect(blankBlockForm(['txt01', 'txt02']).键).toBe('txt03')
    // 只算同前缀：别的类型占了 3 号不影响文字块
    expect(blankBlockForm(['sel01', 'sel02']).键).toBe('txt01')
  })

  it('新增时显示名按类型填上（不空着、不叫「新块」）', () => {
    expect(blankBlockForm([]).显示名).toBe('文字')
    expect(blankBlockForm([], ['文字']).显示名).toBe('文字2')
  })

  it('打开已有块：下拉候选值拼成一行', () => {
    const form = blockFormOf(block({ 类型: '下拉', 选项: ['A', 'B'] }))
    expect(form.选项文本).toBe('A、B')
  })

  it('打开已有块是深拷贝：改表单不会动到原块', () => {
    const source = block({ 选项: ['A'] })
    const form = blockFormOf(source)
    form.选项.push('B')
    expect(source.选项).toEqual(['A'])
  })

  it('确定时把首尾空白剪掉（键上带空格会让数据落错地方）', () => {
    const out = blockFromForm({ ...blankBlockForm([]), 键: '  规格 ', 显示名: ' 规格 ', 单位: ' mm ' })
    expect(out.键).toBe('规格')
    expect(out.显示名).toBe('规格')
    expect(out.单位).toBe('mm')
  })

  describe('选项按块类型拼装', () => {
    it('下拉：拆 顿号 / 中文逗号 / 半角逗号，去空去空白', () => {
      const out = blockFromForm({
        ...blankBlockForm([]),
        类型: '下拉',
        选项文本: 'A、B， C ,, ,D '
      })
      expect(out.选项).toEqual(['A', 'B', 'C', 'D'])
    })

    it('CATIA宏：固定三个位置，空位必须留着', () => {
      const out = blockFromForm({
        ...blankBlockForm([]),
        类型: 'CATIA宏',
        选项: ['宏.catvbs', '', '状态']
      })
      expect(out.选项).toEqual(['宏.catvbs', '', '状态'])
    })

    it('CATIA宏：多出来的丢弃，缺的补空', () => {
      expect(
        blockFromForm({ ...blankBlockForm([]), 类型: 'CATIA宏', 选项: ['a', 'b', 'c', 'd'] }).选项
      ).toEqual(['a', 'b', 'c'])
      expect(blockFromForm({ ...blankBlockForm([]), 类型: 'CATIA宏', 选项: ['a'] }).选项).toEqual([
        'a',
        '',
        ''
      ])
    })

    it('脚本 / 复制 / 判断：过滤空串但不留空位', () => {
      for (const 类型 of ['脚本', '复制', '判断']) {
        const out = blockFromForm({ ...blankBlockForm([]), 类型, 选项: ['a', '', 'b'] })
        expect(out.选项, 类型).toEqual(['a', 'b'])
      }
    })

    it('BOM清单：第一项是下拉列标题，后面是候选值；没有候选值就不配这一列', () => {
      const form = { ...blankBlockForm([]), 类型: 'BOM清单', 选项: ['类别'], 选项文本: ' 自制、外购，自制, ' }
      expect(blockFromForm(form).选项).toEqual(['类别', '自制', '外购'])
      // 标题留空位（界面上显示时退回默认名），候选值仍按位置跟在后面
      expect(
        blockFromForm({ ...blankBlockForm([]), 类型: 'BOM清单', 选项: [], 选项文本: 'A、B' }).选项
      ).toEqual(['', 'A', 'B'])
      // 老模板 / 清空候选值：选项整个清掉，结构页不显示下拉列
      expect(blockFromForm({ ...blankBlockForm([]), 类型: 'BOM清单', 选项: ['类别'] }).选项).toEqual([])
      expect(blockFormOf(block({ 类型: 'BOM清单', 选项: ['类别', '自制', '外购'] })).选项文本).toBe(
        '自制、外购'
      )
    })

    it('其它类型一律清空选项（以前留着会让 core 的校验看得莫名其妙）', () => {
      for (const 类型 of ['文字', '长文本', '图片', '分隔线']) {
        const out = blockFromForm({ ...blankBlockForm([]), 类型, 选项: ['脏数据'] })
        expect(out.选项, 类型).toEqual([])
      }
    })
  })

  it('键空 / 键重名都要拦，文案要说清是哪个键', () => {
    expect(blockFormError(block({ 键: '' }), [])).toContain('不能空')
    expect(blockFormError(block({ 键: '规格' }), ['规格'])).toContain('规格')
    expect(blockFormError(block({ 键: '规格' }), ['别的'])).toBeNull()
  })
})

describe('列的表单', () => {
  it('新增时避开已有的列键，表头跟着键走', () => {
    const form = blankColumnForm(['新列'])
    expect(form.键).toBe('新列2')
    expect(form.表头).toEqual(['新列2'])
  })

  it('打开已有列：多段表头拼成一行', () => {
    expect(columnFormOf(column({ 表头: ['对边', 's max'] })).表头文本).toBe('对边 / s max')
  })

  it('确定时把表头拆回数组（去空白、去空段）', () => {
    const out = columnFromForm({ ...blankColumnForm([]), 键: 'k', 表头文本: ' 对边 /  s max / ' })
    expect(out.表头).toEqual(['对边', 's max'])
  })

  it('表头留空时退回键名（空着看不出来是什么）', () => {
    const out = columnFromForm({ ...blankColumnForm([]), 键: 'k', 表头文本: '   ' })
    expect(out.表头).toEqual(['k'])
  })

  it('宽度转成数字，填不了就是 0（0 = 用统一列宽）', () => {
    expect(columnFromForm({ ...blankColumnForm([]), 键: 'k', 宽度: 120 }).宽度).toBe(120)
    expect(columnFromForm({ ...blankColumnForm([]), 键: 'k', 宽度: 0 }).宽度).toBe(0)
    // 输入框里清空后是 null，Number(null) = 0
    expect(columnFromForm({ ...blankColumnForm([]), 键: 'k', 宽度: null as unknown as number }).宽度).toBe(0)
  })

  it('键空 / 键重名都要拦', () => {
    expect(columnFormError(column({ 键: '' }), [])).toContain('不能空')
    expect(columnFormError(column({ 键: 'd' }), ['d'])).toContain('d')
    expect(columnFormError(column({ 键: 'd' }), ['其它'])).toBeNull()
  })
})
