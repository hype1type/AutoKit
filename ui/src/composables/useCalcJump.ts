/**
 * 从核算问题跳到对应编辑位置：电源页选中保险丝 / 接地点，导线页定位导线，
 * 线束页定位到接插件孔位。规则中心、核算页、孔位表徽标共用这套路由。
 */
import type { CalcIssueRow } from '../api/harness'
import { useAppStore } from '../stores/app'

export function jumpToCalcIssue(issue: CalcIssueRow): void {
  const app = useAppStore()
  if (issue.fuseId) {
    void app.requestNav({ tool: 'power', powerTab: 'fuse', fuseId: issue.fuseId })
    return
  }
  if (issue.groundId) {
    void app.requestNav({ tool: 'power', powerTab: 'ground', groundId: issue.groundId })
    return
  }
  if (issue.wireId && issue.harnessId) {
    void app.requestNav({
      tool: 'wires',
      harnessId: issue.harnessId,
      tab: 'wires',
      wireId: issue.wireId
    })
    return
  }
  if (issue.harnessId) {
    void app.requestNav({
      tool: 'harness',
      harnessId: issue.harnessId,
      connector: issue.connectorId,
      pinNo: issue.pin,
      calcIssueKey: issue.key
    })
    return
  }
  void app.requestNav({ tool: 'power', powerTab: 'calc', calcIssueKey: issue.key })
}
