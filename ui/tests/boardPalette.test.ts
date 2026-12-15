/**
 * 图纸的两套纸（浅色 / 深色）。
 *
 * 深色纸最容易出的错不是「不好看」，是**漏了一种颜色**：数据里有十个色名，深色映射少写一个，
 * 那根线就落回浅色纸的深红/深蓝，在黑底上是看不见的一团。所以这里钉三件事：
 * 1. 两套映射的键完全一致（数据不会因为主题而丢颜色）；
 * 2. 深色纸真的是深底浅线（不是把浅色纸的墨色直接搬过去）；
 * 3. 和纸同色的那根线各换一种：浅色纸上是「白」，深色纸上是「黑」，靠描边可见。
 */
import { describe, expect, it } from 'vitest'

import { paletteFor } from '../src/ui/harnessBoard/boardDraw'

/** 相对亮度（sRGB 按加权近似），只用来判断「深底浅线」，不追求精确。 */
function lum(hex: string): number {
  const m = /^#([0-9a-f]{6})$/i.exec(hex)
  if (m === null) throw new Error(`不是六位色值：${hex}`)
  const n = parseInt(m[1], 16)
  const r = (n >> 16) & 255
  const g = (n >> 8) & 255
  const b = n & 255
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255
}

describe('图纸的两套纸', () => {
  it('不传 dark 就是浅色纸，传 true 才是深色纸', () => {
    expect(paletteFor(undefined).sheet).toBe('#fbfcfd')
    expect(paletteFor(false).sheet).toBe('#fbfcfd')
    expect(paletteFor(true).sheet).not.toBe('#fbfcfd')
  })

  it('两套映射的色名完全一致：深色纸不会漏掉任何一种线', () => {
    const light = Object.keys(paletteFor(false).wire).sort()
    const dark = Object.keys(paletteFor(true).wire).sort()
    expect(dark).toEqual(light)
    expect(light.length).toBeGreaterThanOrEqual(10)
  })

  it('深色纸是深底浅线，浅色纸是浅底深线', () => {
    const light = paletteFor(false)
    const dark = paletteFor(true)
    expect(lum(light.sheet)).toBeGreaterThan(0.9)
    expect(lum(light.ink)).toBeLessThan(0.25)
    expect(lum(dark.sheet)).toBeLessThan(0.2)
    expect(lum(dark.ink)).toBeGreaterThan(0.8)
  })

  it('和纸同色的那根线各换一种：浅色纸描白线、深色纸描黑线', () => {
    expect(paletteFor(false).halo?.color).toBe('#ffffff')
    expect(paletteFor(true).halo?.color).toBe('#1f2430')
    // 描边必须和纸反差得开，否则等于没描
    expect(lum(paletteFor(false).halo?.edge ?? '#000000')).toBeLessThan(0.75)
    expect(lum(paletteFor(true).halo?.edge ?? '#ffffff')).toBeGreaterThan(0.25)
  })

  it('公母按线的深浅分档：公头最实，母头退一档，孔圈再退一档', () => {
    const light = paletteFor(false)
    const dark = paletteFor(true)
    /*
     * 一台上光孔就有八圈。孔圈要是和外框一个份量，件看起来就是一叠圆环、外框反而立不住。
     * 两套纸的「实」方向相反：浅色纸上越深越实，深色纸上越亮越实。
     */
    expect(lum(light.ink)).toBeLessThan(lum(light.muted))
    expect(lum(light.muted)).toBeLessThan(lum(light.pinEdge))
    expect(lum(dark.ink)).toBeGreaterThan(lum(dark.muted))
    expect(lum(dark.muted)).toBeGreaterThan(lum(dark.pinEdge))
    // 护套底必须和纸分得开，否则件的「面」和空白一样
    expect(Math.abs(lum(light.houseFill) - lum(light.sheet))).toBeGreaterThan(0.01)
    expect(Math.abs(lum(dark.houseFill) - lum(dark.sheet))).toBeGreaterThan(0.005)
  })
})
