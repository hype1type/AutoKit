/**
 * 线束完成度与待办的纯函数（ProgressPanel 与右侧检查器共用一份口径）。
 *
 * 为什么抽出来：完成度页和检查器都要回答「还缺什么、做到几分了」。两处各写一套，
 * 改了完成度页的判定，检查器的环和待办就会悄悄对不上 —— 同样的错以前在
 * 旧版多套白名单里出过。这里只做计算，不碰组件状态。
 *
 * **只统计「缺什么」，不判对错** —— 口径与 `ProgressPanel` 原来那版一致。
 */
import type { ProgressRow, WireStatsRow } from '../api/harness'

/** 别的分区摘出来的数：孔总数、配对、走向。没给就按「不知道」处理。 */
export interface HarnessExtra {
  pins: number
  matesOpen: number
  matesTotal: number
  treeNodes: number
  treeConnectors: number
}

export interface HarnessTodo {
  text: string
  /** 为什么算一项（不是「错了」，是「还缺」）。 */
  why: string
  tab: string
  /** 去哪个分区。 */
  where: string
  /** `bad` = 挡保存 / 挡事，`warn` = 提示。 */
  tone: 'bad' | 'warn'
}

/** 待办：只有「缺什么」才算，不算对错。顺序就是先做哪一件的顺序。 */
export function harnessTodos(
  p: ProgressRow,
  w: WireStatsRow | null,
  x: HarnessExtra | undefined
): HarnessTodo[] {
  const out: HarnessTodo[] = []

  if (p.missingPins > 0) {
    out.push({
      text: `${p.missingPins} 个接插件还没有孔位表`,
      why: '没有孔位表，导线就没有落点，图纸也画不出端子',
      tab: 'pins',
      where: '接插件',
      tone: 'bad'
    })
  }
  if (p.pinsWithoutSignal > 0) {
    out.push({
      text: `${p.pinsWithoutSignal} 个已用孔没填端子代号`,
      why: '孔用了却不知道走哪个端子代号，别人看不懂这张图',
      tab: 'pins',
      where: '接插件',
      tone: 'bad'
    })
  }
  if (w && w.dangling > 0) {
    out.push({
      text: `${w.dangling} 根导线端点失效`,
      why: '端点指着一个不存在的孔或并接点，打印出来就是断头线',
      tab: 'wires',
      where: '导线',
      tone: 'bad'
    })
  }
  if (w && w.duplicateNo > 0) {
    out.push({
      text: `${w.duplicateNo} 根线号重复`,
      why: '线号是这根线的钥匙，重号就没法查线',
      tab: 'wires',
      where: '导线',
      tone: 'bad'
    })
  }
  if (w && w.noWire > 0) {
    out.push({
      text: `${w.noWire} 根缺线径`,
      why: '缺线径的线算不进物料，用量会少算',
      tab: 'wires',
      where: '导线',
      tone: 'bad'
    })
  }
  if (w && w.noLengthSrc > 0) {
    out.push({
      text: `${w.noLengthSrc} 根有长度没写来源`,
      why: '实测 / 计算 / 估算差一个量级，不分来源就等于一律可信',
      tab: 'wires',
      where: '导线',
      tone: 'warn'
    })
  }
  if (x && x.treeConnectors > 0 && x.treeNodes === 0) {
    out.push({
      text: '走向还没铺',
      why: '没有节点就画不出包扎图；可以先「按接插件铺一版」再改',
      tab: 'tree',
      where: '走向',
      tone: 'warn'
    })
  }
  if (x && x.matesOpen > 0) {
    out.push({
      text: `${x.matesOpen} 个接插件没配对或只填了一头`,
      why: '全路径会在这里断（提示，不是错 —— 现实里常常只有一头有数据）',
      tab: 'link',
      where: '连接',
      tone: 'warn'
    })
  }
  return out
}

export interface ScorePart {
  label: string
  done: number
  total: number
  /** 分母为 0 时是 null（不参与均值，不能当 0 把分拉低）。 */
  ratio: number | null
}

/**
 * 完成度分数：孔 / 导线 / 走向 / 配对四项「已就绪占比」的均值。
 *
 * 口径取自 `ProgressPanel` 的四张进度卡：
 * - 孔 = (总孔 − 空置 − 预留) / 总孔
 * - 导线 = (总根 − 缺线径) / 总根
 * - 走向 = 节点数 / 接插件数（封顶 1）
 * - 配对 = (总数 − 没配/单头) / 总数
 *
 * 分母为 0 的项不算（比如还没有导线时不该把完成度按 0 算），四项都没分母时给 0。
 * **这是给人看进度的粗指标，不是后端校核结论**。
 */
export function harnessScore(
  p: ProgressRow,
  w: WireStatsRow | null,
  x: HarnessExtra | undefined
): { pct: number; parts: ScorePart[] } {
  const pinsTotal = x?.pins ?? 0
  const usedPins = Math.max(0, pinsTotal - p.blankPins - p.reservedPins)
  const wiresTotal = w?.total ?? 0
  const goodWires = Math.max(0, wiresTotal - (w?.noWire ?? 0))
  const pairs = x?.matesTotal ?? 0
  const pairedOk = Math.max(0, pairs - (x?.matesOpen ?? 0))
  const treeDone = x && x.treeConnectors > 0 ? Math.min(1, x.treeNodes / x.treeConnectors) : null

  const parts: ScorePart[] = [
    { label: '孔', done: usedPins, total: pinsTotal, ratio: pinsTotal > 0 ? usedPins / pinsTotal : null },
    { label: '导线', done: goodWires, total: wiresTotal, ratio: wiresTotal > 0 ? goodWires / wiresTotal : null },
    {
      label: '走向',
      done: Math.min(x?.treeConnectors ?? 0, x?.treeNodes ?? 0),
      total: x?.treeConnectors ?? 0,
      ratio: treeDone
    },
    { label: '配对', done: pairedOk, total: pairs, ratio: pairs > 0 ? pairedOk / pairs : null }
  ]
  const valid = parts.filter((part) => part.ratio !== null) as (ScorePart & { ratio: number })[]
  const pct = valid.length
    ? Math.round((valid.reduce((sum, part) => sum + part.ratio, 0) / valid.length) * 100)
    : 0
  return { pct, parts }
}