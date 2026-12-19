/**
 * 线束图常量与束径换算：坐标比例、护套格子、线宽换算。
 */

/** 孔位格子（护套里孔与孔的间距）。绘制层要照着画格子，所以导出。 */
export const CELL_W = 24
export const CELL_H = 20
/**
 * 护套里孔区之上留多高。
 *
 * 编号和型号**不再写在护套里**，挪到图形外面（插合面那一侧，见 `boardDraw` 的 `pillTitle`），
 * 所以这里只剩胶囊圆头需要的边距 —— 原来 38 的标题条一去掉，一台矮了 26 上下。
 */
export const HEAD_H = 16
export const HEAD_PAD = 15
/** 孔区之下留多高（胶囊圆头的另一半）。 */
export const FOOT_PAD = 12
/** 端子线间距：所有接插件统一，不随护套宽窄变形。 */
export const PIN_STEP = 20
/** 一列最多几根端子线；超过就拆列，列与列之间空一段。 */
export const MAX_PER_COL = 8
export const COL_GAP = 24
/** 端子线长度：统一，够放下最长的「21-1.5 白蓝」还有余量。 */
export const LINE_LEN = 84
/** 圆点离护套的距离。 */
export const STUB = 9
/**
 * 上/下挂的**最短**画多长（不是比例尺）：只够放下护套上方那行长度字和圆点。
 *
 * 以前这里是 260，而且同时当「没填长度的默认值」用 —— 结果是 200mm 的段
 * （200×0.6=120）和 750mm 的段（450）**都被撑成一样长的 260**，
 * 「图上谁长谁短」这条最该有的信息被这条兜底吃掉了（HX-0101 的 CN3 200 与 CN2 350
 * 画出来一样长）。比例归比例、兜底归兜底，两件事分开。
 */
export const DROP_MIN = 90
/** 二级分支点离母件外缘多远：只是「再分一层」的意思，不必像主干吊线那么远。 */
export const SIDE_GAP = 46
/** 二级分支上的接插件离子分支点多远（最小）。 */
export const SIDE_DROP = 150
/** 同一个子分支点下并排的接插件之间**至少**留多少（护套更宽时按实际宽度让开）。 */
export const SIDE_SPREAD = 132
/** 侧枝最多画到第几层：顶棚三层够用，再多图就撑爆了 —— 超过的层数仍记数据，只是不画。 */
export const MAX_SIDE_DEPTH = 4
/** 1 mm 画多少世界单位。段长是实际长度，图上按这个比例走。 */
export const SCALE = 0.6
/** 主干所在的那条水平线。 */
export const TRUNK_Y = 600

/**
 * 同一个分支点上同侧挂了好几台时，后面几台的横线拉在基线外多远（世界单位）。
 *
 * 不能是 0：几条线的横线和主干重合在一起，看起来就成了「从主干中间长出一条线」，
 * 分支点等于没画出来。30 够分出「一起捆扎了一小段再分开」的那一小段。
 */
export const FEED_GAP = 30

/**
 * 主干笔宽的上下限（世界单位）。下限比原来的 2.4 略细、上限加粗，
 * 这样「A 之后束明显变细」在图上才看得出来。
 */
export const TRUNK_W = 2.4
export const TRUNK_W_MIN = 2.2
export const TRUNK_W_MAX = 6.2
/**
 * 束的填充率。六方最密堆积是 0.907，实际绞合线束 0.7~0.8；
 * 胶带捆扎取 0.72 —— 它同时把「线是圆的、排不满」和「绞合有缝隙」两件事算进去了。
 */
export const FILL = 0.72

/**
 * 导线外径（mm），按导体截面查。取 AV / FLRY 一类车用线（薄壁绝缘）的典型值，
 * **不是**按导体截面反算的直径 —— 0.75 mm² 的铜只有 1 mm 粗，带上绝缘层是 1.85 mm，
 * 差别就是「一根线」和「一根线芯」的差别。
 */
const OD_TABLE: Array<[number, number]> = [
  [0.35, 1.3],
  [0.5, 1.55],
  [0.75, 1.85],
  [1.0, 2.05],
  [1.5, 2.35],
  [2.0, 2.6],
  [2.5, 2.9],
  [4.0, 3.55],
  [6.0, 4.3],
  [10.0, 5.6],
  [16.0, 7.0],
  [25.0, 8.6]
]

/** 截面（mm²）→ 外径（mm）。表外按最近的两点线性外推，不返回 0。 */
export function wireOd(mm2: number): number {
  if (!Number.isFinite(mm2) || mm2 <= 0) return OD_TABLE[2][1]
  const last = OD_TABLE[OD_TABLE.length - 1]
  const first = OD_TABLE[0]
  if (mm2 <= first[0]) return first[1]
  if (mm2 >= last[0]) return last[1]
  for (let i = 1; i < OD_TABLE.length; i += 1) {
    const hi = OD_TABLE[i]
    const lo = OD_TABLE[i - 1]
    if (mm2 <= hi[0]) {
      const k = (mm2 - lo[0]) / (hi[0] - lo[0])
      return lo[1] + k * (hi[1] - lo[1])
    }
  }
  return last[1]
}

/**
 * 一束线的外径：**按截面算，不按根数算**。
 *
 * 每根线连同绝缘层占的面积 A_i = π (d_i/2)²，捆成一束之后的总截面是
 * `ΣA_i / η`（η = 填充率），再折回圆的直径：
 *
 *   A_out = Σ π (d_i/2)²
 *   D = √(4 A_out / (π η)) = √(Σ d_i² / η)
 *
 * 20 根 0.75 的束：Σ d² = 20 × 3.42 = 68.4，D = √(68.4/0.72) = 9.7 mm。
 * 换成「根数 × 单根直径」会得 37 mm，那是 20 根并排、没捆起来的样子。
 *
 * `sumD2` 是 Σ d²（已经平方过，调用方累加时不用再开方），`count` 只用来判空。
 */
export function bundleDia(sumD2: number, count: number): number | null {
  if (count <= 0 || !Number.isFinite(sumD2) || sumD2 <= 0) return null
  return Math.sqrt(sumD2 / FILL)
}

/**
 * 束径 → 图上笔宽（世界单位）。
 *
 * 8 米的束要是按真实比例画，10 mm 的束是 6 个世界单位，会把吊线和断面字全盖住；
 * 反过来按根数线性映射，4 根和 26 根挤在 2~3 像素里看不出差别。所以取**对数刻度**：
 * 每翻一倍粗 1.8 个世界单位，D=3 mm 时正好是 2.2。
 */
export function trunkWidth(diaMm: number | null): number {
  if (diaMm === null || diaMm <= 0) return TRUNK_W
  const raw = TRUNK_W_MIN + 1.8 * Math.log2(diaMm / 3)
  return Math.min(TRUNK_W_MAX, Math.max(TRUNK_W_MIN, raw))
}
