/**
 * 知识工程块的纯逻辑（排序、读取时间、与「标准件」块对账）。
 *
 * 为什么单独一个文件：`KbField.vue` 贴着「组件 ≤ 600 行」的上限（AGENTS §1.2），
 * 而这些规则**不碰 DOM、不碰 Tauri**，放这儿能直接单测 ——
 * 之前「参数按字母序排、校对时对着图纸一行行找」的毛病，就是因为规则埋在模板里。
 */

/** 一个 CATPart 的参数（脚本原样返回的 + 我们的「已校对」标记）。 */
export interface KbPart {
  文件名: string
  路径?: string
  参数: Record<string, string>
  已校对?: boolean
}

/** 一个参数上一次的校核结论。 */
export interface KbParamVerdict {
  label?: string
  status: string
  expected: string
  actual: string
}

/** 一个零件上一次的校核结论（持久化在块值里）。 */
export interface KbCheckRecord {
  时间?: string
  说明?: string
  /** 参数名 → 结论。**键的顺序就是校核表的列顺序**，排序用它。 */
  参数?: Record<string, KbParamVerdict>
}

/** 块的值。 */
export interface KbValue {
  读取时间?: string
  零件?: KbPart[]
  /** 文件名 → 上一次校核的结论 */
  校核?: Record<string, KbCheckRecord>
  /** 第一版的老数据（一条条目一个零件）在这里兼容。 */
  文件名?: string
  路径?: string
  参数?: Record<string, string>
}

/** 身份参数：永远排第一行（校对时先看「这一块是谁」）。 */
const IDENTITY = '零件编号'

/**
 * 参数行的顺序：`零件编号` → **校核表的列顺序** → 其余保持原名。
 *
 * 后端返回的参数是 `BTreeMap`（字典序），中文参数名排出来基本是乱的；
 * 校对时眼睛要在图纸和列表之间来回找行。有校核结论时就按校核表的列序排
 * —— 校核表的列序就是图纸的列序，这是最省劲的一种。
 */
export function orderParams(
  names: string[],
  checked?: Record<string, KbParamVerdict>
): string[] {
  const columns = Object.keys(checked ?? {})
  const columnRank = new Map(columns.map((name, index) => [name, index]))
  const rankOf = (name: string): number => {
    if (name === IDENTITY) return -1
    const rank = columnRank.get(name)
    // 校核表里没有的参数排最后，内部仍保持后端的顺序（稳定排序）
    return rank === undefined ? Number.MAX_SAFE_INTEGER : rank
  }
  return [...names].sort((a, b) => rankOf(a) - rankOf(b))
}

/** 读回的时间戳（`2026/11/8 14:20:30`，也认 `2026-11-08 14:20`）。 */
export function parseReadTime(text?: string): Date | null {
  const match = /(\d{4})[/-](\d{1,2})[/-](\d{1,2})[ T,]+(\d{1,2}):(\d{2})(?::(\d{2}))?/.exec(
    (text ?? '').trim()
  )
  if (!match) return null
  const [, year, month, day, hour, minute, second] = match
  return new Date(
    Number(year),
    Number(month) - 1,
    Number(day),
    Number(hour),
    Number(minute),
    Number(second ?? 0)
  )
}

/** 相对时间：`刚刚` / `12 分钟前` / `3 小时前` / `2 天前`。 */
export function ageLabel(time: Date, now: Date): string {
  const minutes = Math.floor((now.getTime() - time.getTime()) / 60000)
  if (!Number.isFinite(minutes) || minutes < 0) return ''
  if (minutes < 1) return '刚刚'
  if (minutes < 60) return `${minutes} 分钟前`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return `${hours} 小时前`
  return `${Math.floor(hours / 24)} 天前`
}

/**
 * 头部那行「读取于 11-08 14:20 · 2 小时前」。
 *
 * `stale` 超过一天为真：参数是快照，隔天还在对，很可能对的是旧数据。
 * 解析不出来（老数据 / 手工改过）就返回空串，界面上不显示 —— 不猜。
 */
export function readTimeNote(
  text: string | undefined,
  now: Date = new Date()
): { text: string; stale: boolean } {
  const time = parseReadTime(text)
  if (!time) return { text: '', stale: false }
  const pad = (value: number) => String(value).padStart(2, '0')
  const stamp = `${pad(time.getMonth() + 1)}-${pad(time.getDate())} ${pad(time.getHours())}:${pad(
    time.getMinutes()
  )}`
  const age = ageLabel(time, now)
  return {
    text: age ? `读取于 ${stamp} · ${age}` : `读取于 ${stamp}`,
    stale: now.getTime() - time.getTime() > 24 * 3600 * 1000
  }
}

/** 标准件块里一行是 `型号` 或 `型号<Tab>名称`，取型号那一段。 */
export function modelOfLine(line: string): string {
  const [model] = line.split('\t')
  return (model ?? '').trim()
}

/**
 * 知识工程读到的零件里，哪些在「标准件」块里找不到对应型号。
 *
 * 只比**品种**（`varietyOf` 由调用方从目录信息里取，例如 `Q32005` → `Q320`）：
 * 同一品种在一次装配里出现不同规格很常见，按完整编号比会一片误报，反而没人看。
 *
 * 返回的是**零件编号**（不是品种），提示里要能对上「哪一块」。
 * 标准件块为空时返回空数组（没填就是没填，不算冲突）。
 */
export function partsMissingInStandard(
  partModels: string[],
  standardModels: string[],
  varietyOf: (model: string) => string
): string[] {
  // 标准件块里存的是 `型号<Tab>名称`，先取型号那一段再问品种
  // （调用方已经 split 过也没关系：`modelOfLine` 对纯型号是恒等的）
  const known = new Set(
    standardModels.map((line) => varietyOf(modelOfLine(line))).filter((code) => code !== '')
  )
  if (known.size === 0) return []
  return partModels.filter((model) => {
    const code = varietyOf(model)
    // 目录里查不到的型号（自定义件）不报：没有依据说它错了
    return code !== '' && !known.has(code)
  })
}
