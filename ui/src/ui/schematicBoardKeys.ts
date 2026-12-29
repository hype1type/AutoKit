/** 原理图节点尺寸常量与节点 key 约定（两个视图与路由共用）。 */

export const BOARD_HEADER_H = 40
export const BOARD_ROW_H = 22
export const BOARD_CONN_W = 236
export const BOARD_CONN_PAD = 10
export const BOARD_SPLICE_W = 110
export const BOARD_SPLICE_H = 44
export const BOARD_FUSE_W = 204
export const BOARD_FUSE_H = 64
export const BOARD_GROUND_W = 144
export const BOARD_GROUND_H = 74
export const BOARD_DEVICE_W = 236

export function connectorHeight(rows: number, functionalHeight = 0): number {
  return BOARD_HEADER_H + Math.max(1, rows) * BOARD_ROW_H + functionalHeight + BOARD_CONN_PAD
}

export function connKey(id: string): string {
  return `conn:${id}`
}
export function spliceKey(id: string): string {
  return `node:${id}`
}
export function fuseKey(id: string): string {
  return `fuse:${id}`
}
export function groundKey(id: string): string {
  return `ground:${id}`
}
export function deviceKey(id: string): string {
  return `device:${id}`
}