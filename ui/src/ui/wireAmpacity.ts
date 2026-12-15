/**
 * 线径载流量与降额。
 *
 * ## 口径（写死，不留可填）
 *
 * 表值是 **ISO 6722 薄壁单根、30 ℃ 环境、自由散热** 的参考载流量。
 * 车上没有「单根自由散热」这回事：线束一捆几十根，热量出不去，所以默认乘
 * **成束系数 0.7**。另外两档是高温区（顶棚靠近暖风管、发动机舱）用的。
 *
 * 系数只放在这里一处，**不做成界面可填**：可填就得让人先填「这条束怎么敷设」，
 * 而那个决策本来要等敷设图。写死 + 文档写清口径，比留一个没人填的空格强。
 *
 * ## 单位
 *
 * `wire` 是 `mm² × 100` 的整数（`75` = 0.75 mm²），全项目同一套。
 * 返回值是**安培数**，一位小数。
 *
 * ## 不在表里的线径
 *
 * 取「不大于它的最大档」—— 保守方向。`120`（1.2 mm²，非标）按 1.0 算，
 * `800`（8 mm²）超过最大档时按 6.0 算：宁可少给，不能多给。
 */

/** 敷设条件。只有这三档，多了没人分得清。 */
export type Duty = 'single' | 'loom' | 'hot'

/** 降额系数。`single` 只在「就一根线、不在束里」时用（测试台、单芯线）。 */
export const DUTY_FACTOR: Record<Duty, number> = {
  single: 1,
  loom: 0.7,
  hot: 0.85
}

/** `[mm²×100, 载流 A]`，按线径升序。 */
const TABLE: readonly (readonly [number, number])[] = [
  [35, 8],
  [50, 11],
  [75, 14],
  [100, 16],
  [150, 20],
  [250, 27],
  [400, 35],
  [600, 45]
]

/**
 * 这个线径在给定敷设条件下能带多少安。线径没填 → `null`（不是 0：没填不等于不通）。
 */
export function ampacityOf(wire: number | null | undefined, duty: Duty = 'loom'): number | null {
  if (wire === null || wire === undefined || wire <= 0) return null
  let picked = TABLE[0][1]
  for (const [size, amp] of TABLE) {
    if (wire >= size) picked = amp
  }
  return Math.round(picked * DUTY_FACTOR[duty] * 10) / 10
}

/** 界面与提示语里用的一句话：`0.75 mm² 成束 9.8 A`。 */
export function ampacityText(wire: number | null | undefined, duty: Duty = 'loom'): string {
  const amp = ampacityOf(wire, duty)
  if (amp === null || wire === null || wire === undefined) return '线径没填'
  const size = (wire / 100).toFixed(2).replace(/\.?0+$/, '')
  const how = duty === 'single' ? '单根' : duty === 'hot' ? '高温区' : '成束'
  return `${size} mm² ${how} ${amp} A`
}