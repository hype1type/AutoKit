/** 回收站里「资料与库」三栏（代号册 / 校核文件 / 记录型快照）的读盘与动作。 */
import { ref } from 'vue'

import {
  checkTrashEmpty,
  checkTrashList,
  checkTrashPurge,
  checkTrashRestore,
  codebookTrashEmpty,
  codebookTrashList,
  codebookTrashPurge,
  codebookTrashRestore,
  recordTrashEmpty,
  recordTrashList,
  recordTrashPurge,
  recordTrashRestore,
  type DataTrashKind,
  type DataTrashRow
} from '../api/dataTrash'
import { confirmAction, toastError, toastOk } from '../ui/feedback'

export function useDataTrash(onChanged: () => void) {
  const codebookRows = ref<DataTrashRow[]>([])
  const checkRows = ref<DataTrashRow[]>([])
  const recordRows = ref<DataTrashRow[]>([])

  function rowsOf(kind: DataTrashKind) {
    if (kind === 'codebooks') return codebookRows.value
    if (kind === 'checks') return checkRows.value
    return recordRows.value
  }

  function count(kind: DataTrashKind): number {
    return rowsOf(kind).length
  }

  async function reload() {
    const [books, checks, records] = await Promise.all([
      codebookTrashList().catch(() => [] as DataTrashRow[]),
      checkTrashList().catch(() => [] as DataTrashRow[]),
      recordTrashList().catch(() => [] as DataTrashRow[])
    ])
    codebookRows.value = books
    checkRows.value = checks
    recordRows.value = records
  }

  async function restore(kind: DataTrashKind, row: DataTrashRow) {
    try {
      const text =
        kind === 'codebooks'
          ? await codebookTrashRestore(row.kind, row.path)
          : kind === 'checks'
            ? await checkTrashRestore(row.path)
            : await recordTrashRestore(row.file)
      await reload()
      onChanged()
      toastOk(text)
    } catch (err) {
      toastError(err, '还原失败')
    }
  }

  async function purge(kind: DataTrashKind, row: DataTrashRow) {
    const ok = await confirmAction(
      `彻底删除「${row.kindLabel} · ${row.name}」？不可恢复，之后只能重做。`,
      { title: '彻底删除', danger: true, confirmText: '删除' }
    )
    if (!ok) return
    try {
      if (kind === 'codebooks') await codebookTrashPurge(row.kind, row.path)
      else if (kind === 'checks') await checkTrashPurge(row.path)
      else await recordTrashPurge(row.file)
      await reload()
      toastOk('已彻底删除')
    } catch (err) {
      toastError(err, '删除失败')
    }
  }

  async function empty(kind: DataTrashKind) {
    if (kind === 'codebooks') await codebookTrashEmpty()
    else if (kind === 'checks') await checkTrashEmpty()
    else await recordTrashEmpty()
  }

  return { codebookRows, checkRows, recordRows, count, reload, restore, purge, empty }
}
