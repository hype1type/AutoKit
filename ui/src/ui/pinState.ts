/**
 * 孔位表的录入联动（纯函数，不碰组件状态）。
 *
 * 为什么单拎出来：`PinTable.vue` 早就超了 §1.2 的 600 行，新逻辑不该再往里面堆；
 * 而「填信号名 → 孔变已用」是一条定下来的规则（`docs/harness-model.md` §3.3.1），
 * 放在这里能单独测，也不用扛着整张表的依赖去验证。
 */
import type { PinRow } from '../api/harness'
import { applyRule, matchSignal, type SignalRule } from './signalRules'

/**
 * 把端子代号写进孔位，并联动状态 / 代号 / 描述。
 *
 * - **填了名字就把孔标成「已用」**：导线端点只能从已用孔里选，漏了这一步的孔在导线表里
 *   根本选不到，报出来的却是「端点失效」—— 一个录入顺序问题被说成数据坏掉。
 *   只往「已用」推，**清空名字不往回退**：改回空置 / 预留是人的决定（预留孔将来要用、
 *   空置孔要装盲堵），删个名字不该顺手改掉它们。
 * - **代号跟着端子代号走**，不从旧值继承：`30` 改成 `CAN_H` 还留着 `30` 的代号，
 *   后面的查重和校验全会认错。
 * - 描述、类型、方向这些由规则填**只在空位时**动（`applyRule` 内部判断），手写过的留着。
 *
 * `rules` 要传**当前那册代号表**（`useTerminalBooks` 的 `rules`）：传默认值就退回内置
 * DIN，而用户切到自家公司那册之后，他家独有的代号会全被当成「认不出」。
 */
export function applyPinSignal(pin: PinRow, value: unknown, rules?: SignalRule[]): void {
  const text = String(value ?? '').trim()
  pin.signal = text
  if (text && pin.state !== '已用') pin.state = '已用'

  const hit = matchSignal(text, rules)
  if (hit) {
    pin.code = hit.rule.code
    applyRule(pin, hit.rule)
  } else {
    pin.code = ''
  }
}

/**
 * 有多少个「已用孔填了代号、但这册里认不出」。
 *
 * 单独一个函数是为了让 `PinTable.vue` 别再变长（它已经超了 600 的上限）；
 * 语义就是提示条上那句话的数字：认不出的孔，功能描述得自己写。
 */
export function unmatchedCount(pins: PinRow[], rules?: SignalRule[]): number {
  return pins.filter((pin) => {
    const text = typeof pin.signal === 'string' ? pin.signal.trim() : ''
    return pin.state === '已用' && text !== '' && !matchSignal(text, rules)
  }).length
}