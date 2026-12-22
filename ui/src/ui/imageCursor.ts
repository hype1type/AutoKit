import type { Point } from './imageView'

/**
 * 每个槽位各自保存「钉住的十字」。
 *
 * 方案 B 把标准件 / 技术条件 / 规格 改成同一张大画布，只换当前槽位的图。
 * 画布组件只有一个实例，如果钉住点只放一个 ref，切槽位时上一张图的十字就会
 * 留在下一张图上（三个槽位共用一个光标状态）。这里按槽位键把钉住点分开：
 * 切走时把当前点存回旧键，切回来时恢复那个槽位自己的点。
 */
export function switchCursorPin(
  store: Map<string, Point>,
  previousKey: string,
  current: Point | null,
  nextKey: string
): Point | null {
  if (current) store.set(previousKey, current)
  else store.delete(previousKey)
  if (previousKey === nextKey) return current
  return store.get(nextKey) ?? null
}