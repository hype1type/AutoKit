/** 原理图工作台里当前选中的对象（导线 / 元件 / 孔 / 校核问题）。 */

export type BoardSelection =
  | { kind: 'wire'; id: string }
  | { kind: 'logical'; id: string }
  | { kind: 'node'; key: string }
  | { kind: 'pin'; key: string; pin: string }
  | { kind: 'issue'; id: string }
  | null

export function sameBoardSelection(a: BoardSelection, b: BoardSelection): boolean {
  if (a === null || b === null) return a === b
  if (a.kind !== b.kind) return false
  if (a.kind === 'wire' && b.kind === 'wire') return a.id === b.id
  if (a.kind === 'logical' && b.kind === 'logical') return a.id === b.id
  if (a.kind === 'node' && b.kind === 'node') return a.key === b.key
  if (a.kind === 'pin' && b.kind === 'pin') return a.key === b.key && a.pin === b.pin
  if (a.kind === 'issue' && b.kind === 'issue') return a.id === b.id
  return false
}

export function selectedNodeKey(sel: BoardSelection): string {
  if (sel === null) return ''
  if (sel.kind === 'node') return sel.key
  if (sel.kind === 'pin') return sel.key
  return ''
}