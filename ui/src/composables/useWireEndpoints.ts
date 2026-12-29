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

import type {
  ConnectorRow,
  DeviceRow,
  FuseRow,
  GroundRow,
  PinSetRow,
  SpliceRow,
  TreeDoc,
  WireRow
} from '../api/harness'
import {
  endpointGroups,
  flattenOptions,
  localIssues,
  localStats,
  wireRowIssues
} from '../ui/harnessWire'

export function useWireEndpoints(
  /** 本条线束的接插件。 */
  connectors: () => ConnectorRow[],
  /** 它们的孔位表。 */
  pins: () => PinSetRow[],
  /** 本束的并接点（端点也可以落在它上面，§23）。 */
  splices: () => SpliceRow[],
  /** 草稿导线。 */
  rows: () => WireRow[],
  /**
   * 走向树。有它才能查「这一行填的长度和它走的路径对不对得上」：
   * 没填长度算不出路径，也就算不出这条账，所以它缺席时那两条安静跳过。
   */
  tree: () => TreeDoc | null = () => null,
  /**
   * 本束的搭铁点（`电源` 页那几条）。**没接线束的搭铁点就不该出现**：
   * 端点候选里混进别条线束的螺栓，选完就是一条接错车的线。
   */
  grounds: () => GroundRow[] = () => [],
  /**
   * 器件功能端口（`port:` 端点）：蓄电池极柱、起动机螺栓这类线直接进器件的落点。
   * 没传 = 下拉里不出现器件端口组（旧测试 / 旧调用不受影响）。
   */
  devices: () => DeviceRow[] = () => [],
  /**
   * 电源页保险丝（`fuse:` 端点）：导线可直接压到保险丝 IN / OUT 端子上。
   */
  fuses: () => FuseRow[] = () => []
) {
  /**
   * 能当导线端点的东西，按接插件分组，并接点与搭铁点各自成一组放最后。
   *
   * 只有「已用」孔进得来：空置孔没端子、预留孔是将来用的。**从源头限制**，
   * 比事后报错便宜十倍 —— 这也是「不做校核页」的前提（约束前移到录入）。
   */
  const groups = computed(() =>
    endpointGroups(connectors(), pins(), splices(), grounds(), devices(), fuses())
  )
  const options = computed(() => flattenOptions(groups.value))
  /** 录入时的即时提示；真正的门在后端保存时（`wire_problems`）。 */
  const issues = computed(() => localIssues(rows(), options.value, tree()))
  /** 即时统计（存过之后以后端返回的为准，两者同规则）。 */
  const stats = computed(() => localStats(rows(), options.value))
  /** 每一行、每个格子的问题清单：导线表用它把具体哪根线错在哪标出来。 */
  const rowIssues = computed(() => wireRowIssues(rows(), options.value, tree()))

  return { groups, options, issues, stats, rowIssues }
}
