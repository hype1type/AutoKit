import { describe, expect, it } from 'vitest'

import { fileNameOf, hintText, noteText, pageLineText, signed, titleText } from '../src/ui/pdfStatus'

describe('signed', () => {
  it('正数带 +，负数和 0 原样', () => {
    expect(signed(3)).toBe('+3')
    expect(signed(0)).toBe('+0')
    expect(signed(-2)).toBe('-2')
  })
})

describe('titleText', () => {
  it('有名称时「编号 · 名称」', () => {
    expect(titleText('Q120', '焊接螺柱')).toBe('Q120 · 焊接螺柱')
  })

  it('只有编号时就是编号', () => {
    expect(titleText('Q120', '')).toBe('Q120')
  })

  it('什么都没有时给个通用标题（独立窗口的标题栏不能是空的）', () => {
    expect(titleText('', '')).toBe('PDF 取图')
  })
})

describe('fileNameOf', () => {
  it('取路径最后一段', () => {
    expect(fileNameOf('D:\\手册\\QC-T-1.pdf')).toBe('QC-T-1.pdf')
    expect(fileNameOf('/home/wld/manual.pdf')).toBe('manual.pdf')
  })

  it('没打开时说明白', () => {
    expect(fileNameOf('')).toBe('还没有打开 PDF')
  })

  it('以分隔符结尾时退回整串（不至于是空字符串）', () => {
    expect(fileNameOf('D:\\手册\\')).toBe('D:\\手册\\')
  })
})

describe('pageLineText', () => {
  it('知道页次时给出「手册 P? → PDF 第 ? 页」和偏移', () => {
    expect(pageLineText({ pageNo: 42, pdfPage: 47, offset: 5, pages: 200 })).toBe(
      '手册 P42 → PDF 第 47 页（偏移 +5）'
    )
  })

  it('偏移为负时也带符号', () => {
    expect(pageLineText({ pageNo: 1, pdfPage: 1, offset: -3, pages: 10 })).toBe(
      '手册 P1 → PDF 第 1 页（偏移 -3）'
    )
  })

  it('没有页次时提示自己去对齐，并给出总页数', () => {
    expect(pageLineText({ pageNo: 0, pdfPage: 3, offset: 0, pages: 88 })).toBe(
      'PDF 第 3 页 / 88 · 这个编号没有页次，自己翻到那页再「对齐」'
    )
  })

  it('连总页数都不知道时不写「/ 0」', () => {
    expect(pageLineText({ pageNo: 0, pdfPage: 1, offset: 0, pages: 0 })).toBe(
      'PDF 第 1 页 · 这个编号没有页次，自己翻到那页再「对齐」'
    )
  })
})

describe('hintText', () => {
  const base = { error: '', hasBitmap: false, loading: false, rendering: false, hasPath: false, pdfPage: 1 }

  it('有报错就先显示报错（别的状态都可能同时成立）', () => {
    expect(hintText({ ...base, error: '文件被占用', loading: true, hasPath: true })).toBe('文件被占用')
  })

  it('有位图时什么都不显示', () => {
    expect(hintText({ ...base, hasBitmap: true, loading: true, hasPath: true })).toBe('')
  })

  it('正在打开', () => {
    expect(hintText({ ...base, loading: true, hasPath: true })).toBe('正在打开 PDF…')
  })

  it('正在渲染第几页', () => {
    expect(hintText({ ...base, rendering: true, hasPath: true, pdfPage: 7 })).toBe('正在渲染第 7 页…')
  })

  it('还没打开过任何 PDF', () => {
    expect(hintText(base)).toBe('还没有打开 PDF：点上面「打开 PDF…」选一份标准手册')
  })

  it('打开了但一页都没有', () => {
    expect(hintText({ ...base, hasPath: true })).toBe('还没有页面')
  })
})

describe('noteText', () => {
  const base = {
    pdfPage: 3,
    srcW: 1240,
    srcH: 1754,
    scale: 0.25,
    fit: true,
    pointerRatio: null
  }

  it('没有位图时不显示（尺寸都没得说）', () => {
    expect(noteText({ ...base, srcW: 0, srcH: 0 })).toBe('')
  })

  it('整页模式带「（整页）」，倍率是真实的源像素倍率', () => {
    expect(noteText(base)).toBe('第 3 页 · 1240×1754 · 显示 25%（整页）')
  })

  it('放大之后不再标「整页」', () => {
    expect(noteText({ ...base, fit: false, scale: 0.5 })).toBe('第 3 页 · 1240×1754 · 显示 50%')
  })

  it('光标在页面内时补「页内 x, y」', () => {
    expect(noteText({ ...base, pointerRatio: { x: 0.5, y: 0.25 } })).toBe(
      '第 3 页 · 1240×1754 · 显示 25%（整页） · 页内 620, 439'
    )
  })

  it('光标在页面外的留白上时不报坐标（那不是页面里的点）', () => {
    expect(noteText({ ...base, pointerRatio: { x: 1.2, y: 0.5 } })).toBe(
      '第 3 页 · 1240×1754 · 显示 25%（整页）'
    )
  })
})
