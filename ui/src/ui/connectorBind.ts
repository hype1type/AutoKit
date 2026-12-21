/**
 * 接插件绑定 / 缩孔时的孔位安全检查（纯函数）。
 *
 * 「孔数先行」的占位接插件之后再绑定护套型号，或者直接改小孔数时：
 * - 多出来的孔都是空置 / 预留且没有导线引用：可以裁；
 * - 填过内容、状态是「已用」、或还有导线指着：必须拦下来，并指出是哪一孔。
 *
 * 后端 `harness::pin_trim_problems` 是同一套规则（硬校验）；这里给弹窗做即时提示
 * 与确认，两边的判定口径要一致。
 */
import type { PinRow, WireRow } from '../api/harness'

export interface PinTrimCheck {
  /** 会被裁掉的孔号（按当前孔位表顺序）。 */
  removed: string[]
  /** 不能裁的原因；空 = 可安全裁掉。 */
  problems: string[]
}

/** 孔位表里有没有除「预留 / 空置」状态以外的填写内容。 */
function pinHasContent(pin: PinRow): boolean {
  return (
    pin.state === '已用' ||
    Boolean(pin.signal.trim()) ||
    Boolean(pin.code.trim()) ||
    Boolean(pin.desc.trim()) ||
    Boolean((pin.descSrc ?? '').trim()) ||
    Boolean(pin.kind.trim()) ||
    Boolean(pin.dir.trim()) ||
    pin.currentMa !== null ||
    pin.wire !== null ||
    Boolean(pin.terminal.trim()) ||
    Boolean(pin.fuse.trim()) ||
    Boolean(pin.ground.trim()) ||
    Boolean((pin.deviceId ?? '').trim()) ||
    Boolean((pin.devicePort ?? '').trim()) ||
    Boolean(pin.remark.trim())
  )
}

/** 把孔数缩到 `nextCavities` 时，检查会被裁掉的孔还能不能动。 */
export function checkPinTrim(
  connectorId: string,
  pins: PinRow[],
  wires: WireRow[],
  nextCavities: number
): PinTrimCheck {
  const keep = new Set(
    Array.from({ length: Math.max(0, Math.floor(nextCavities)) }, (_, index) => String(index + 1))
  )
  const removedRows = pins.filter((pin) => !keep.has(pin.no))
  if (!removedRows.length) return { removed: [], problems: [] }

  const problems: string[] = []
  for (const pin of removedRows) {
    const reasons: string[] = []
    if (pinHasContent(pin)) reasons.push('已填了内容或状态是「已用」')
    const wired = connectorId
      ? wires
          .map((wire, index) => ({ wire, index }))
          .filter(
            ({ wire }) =>
              (wire.fromConnector === connectorId && wire.fromPin === pin.no) ||
              (wire.toConnector === connectorId && wire.toPin === pin.no)
          )
          .map(({ wire, index }) => wire.no.trim() || `第 ${index + 1} 行`)
      : []
    if (wired.length) reasons.push(`还有导线引用（${wired.join('、')}）`)
    if (reasons.length) problems.push(`${pin.no} 号孔：${reasons.join('，')}`)
  }
  return { removed: removedRows.map((pin) => pin.no), problems }
}