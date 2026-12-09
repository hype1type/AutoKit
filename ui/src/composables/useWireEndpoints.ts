/**
 * 导线表的四个派生值：端点候选、端点候选的拍平清单、录入即时提示、即时统计。
 *
 * 为什么提出来：这三样都是**同一份输入的不同投影**（接插件 + 孔位 + 并接点 + 导线），
 * 而 `HarnessView.vue` 已经压到 900 行的线（AGENTS §1.2）。留一个地方算，
 * 才不会出现「提示用的是旧候选、统计用的是新候选」。
 *
 * 提示与统计的口径与后端一致（`wire_problems` / `wire_stats`），但**只有后端会拒**：
 * 这里给的是边填边看见的那份，不是门。
 */

import { computed } from 'vue'

import type { ConnectorRow, PinSetRow, SpliceRow, WireRow } from '../api/harness'
import {
  endpointGroups,
  flattenOptions,
  localIssues,
  localStats
} from '../ui/harnessWire'

export function useWireEndpoints(
  /** 本条线束的接插件。 */
  connectors: () => ConnectorRow[],
  /** 它们的孔位表。 */
  pins: () => PinSetRow[],
  /** 本束的并接点（端点也可以落在它上面，§23）。 */
  splices: () => SpliceRow[],
  /** 草稿导线。 */
  rows: () => WireRow[]
) {
  /**
   * 能当导线端点的东西，按接插件分组，并接点自成一组放最后。
   *
   * 只有「已用」孔进得来：空置孔没端子、预留孔是将来用的。**从源头限制**，
   * 比事后报错便宜十倍 —— 这也是「不做校核页」的前提（约束前移到录入）。
   */
  const groups = computed(() => endpointGroups(connectors(), pins(), splices()))
  const options = computed(() => flattenOptions(groups.value))
  /** 录入时的即时提示；真正的门在后端保存时（`wire_problems`）。 */
  const issues = computed(() => localIssues(rows(), options.value))
  /** 即时统计（存过之后以后端返回的为准，两者同规则）。 */
  const stats = computed(() => localStats(rows(), options.value))

  return { groups, options, issues, stats }
}
