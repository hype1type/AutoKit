/**
 * 线径格子的「草稿」逻辑。
 *
 * 数据里线径是 `mm² × 100` 的整数（`150` = 1.5 mm²），格子上要显示成 `1.5`。
 * 以前格子是「每按一个键就把输入串解析成整数、再格式化回输入框」：
 *
 * - 打 `1` → 存 100 → 回显 `1`（没问题）
 * - 打 `.` → 输入串 `1.` → `Number("1.")` = 1 → 存 100 → 回显却变成 `1`，**小数点当场被抹掉**
 * - 接着打 `5` → 输入串变成 `15` → 存 1500（15 mm²）
 *
 * 也就是说不是键盘拦了小数点，是**回写把「还没打完的字」冲掉了**。
 * 数字输入框只要受控回写，就必须允许中间态（`1.`、`0.`、`.`）存在一会儿。
 *
 * 做法：输入框显示的是**草稿**，数据存的是**解析值**，两者分开走。
 * 失焦 / 回车时才丢掉草稿、回到格式化显示。这三个函数就是这套状态的全部规则，
 * 抽出来是为了能脱离组件直接断言（`ui/tests/mm2Draft.test.ts`）。
 */
import { mm2Text, parseMm2 } from './connectorLibraryForm'

/** 输入框里当前该显示什么：有草稿就照用户打的字显示，没有就按数据格式化。 */
export function showMm2(draft: string | null, value: number | null): string {
  return draft ?? mm2Text(value)
}

/** 用户打了一个字：草稿原样留着，数据取能认出来的部分（认不出就是 `null`，不猜 0）。 */
export function typeMm2(text: string): { draft: string; value: number | null } {
  return { draft: text, value: parseMm2(text) }
}

/**
 * 数据被改了之后，草稿还要不要留。
 *
 * - **自己打字引起的变更**：`next` 就是 `parseMm2(draft)`，必须留 —— 留就是把小数点留住。
 * - **外部改的**（比如从孔位同步、撤销）：解析结果对不上，草稿作废，回到格式化显示。
 */
export function keepMm2Draft(draft: string, next: number | null): boolean {
  return parseMm2(draft) === next
}