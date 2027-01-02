/**
 * 回收站表格向父组件回传动作时携带的「是哪一栏的哪一行」。
 *
 * 各栏行结构各不相同，用带 `kind` 的联合让父组件的分发能收窄到具体行类型，
 * 子组件只负责显示并原样回传，不自己调后端。
 */
import type { TrashRow } from '../../api/image'
import type { DataTrashRow } from '../../api/dataTrash'
import type { EntryTrashRow } from '../../api/pages'
import type { HistoryTrashRow } from '../../api/parser'
import type {
  LeftoverTrashRow,
  OrphanTrashRow,
  SchematicTrashRow,
  SyncTrashRow,
  TrashFileRow
} from '../../api/maintenance'
import type { HarnessTrashView } from '../../composables/useTrashActions'

export type TrashActionRow =
  | { kind: 'harnesses'; row: HarnessTrashView }
  | { kind: 'projects'; row: HarnessTrashView }
  | { kind: 'images'; row: TrashRow }
  | { kind: 'orphans'; row: OrphanTrashRow }
  | { kind: 'pages'; row: TrashFileRow }
  | { kind: 'schematics'; row: SchematicTrashRow }
  | { kind: 'templates'; row: TrashFileRow }
  | { kind: 'entries'; row: EntryTrashRow }
  | { kind: 'history'; row: HistoryTrashRow }
  | { kind: 'sync'; row: SyncTrashRow }
  | { kind: 'leftovers'; row: LeftoverTrashRow }
  | { kind: 'codebooks'; row: DataTrashRow }
  | { kind: 'checks'; row: DataTrashRow }
  | { kind: 'records'; row: DataTrashRow }