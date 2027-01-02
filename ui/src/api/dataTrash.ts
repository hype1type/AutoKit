/** 资料与库回收站接口（代号册 / 校核文件 / 记录型快照，对应 commands/data_trash.rs）。 */

import { call } from './ipc'

export interface DataTrashRow {
  file: string
  path: string
  /** codebook: terminal / harness / connector；check；record: connector_part / device / symbol */
  kind: string
  kindLabel: string
  name: string
  note: string
  time: string
  sizeText: string
}

export type DataTrashKind = 'codebooks' | 'checks' | 'records'

export const codebookTrashList = () => call<DataTrashRow[]>('codebook_trash_list')
export const codebookTrashRestore = (kind: string, path: string) =>
  call<string>('codebook_trash_restore', { kind, path })
export const codebookTrashPurge = (kind: string, path: string) =>
  call<void>('codebook_trash_purge', { kind, path })
export const codebookTrashEmpty = () => call<[number, number]>('codebook_trash_empty')

export const checkTrashList = () => call<DataTrashRow[]>('check_trash_list')
export const checkTrashRestore = (path: string) => call<string>('check_trash_restore', { path })
export const checkTrashPurge = (path: string) => call<void>('check_trash_purge', { path })
export const checkTrashEmpty = () => call<[number, number]>('check_trash_empty')

export const recordTrashList = () => call<DataTrashRow[]>('record_trash_list')
export const recordTrashRestore = (file: string) => call<string>('record_trash_restore', { file })
export const recordTrashPurge = (file: string) => call<void>('record_trash_purge', { file })
export const recordTrashEmpty = () => call<[number, number]>('record_trash_empty')
