/**
 * 「这份数据是什么时候读的」——知识工程块和 BOM 清单块共用。
 *
 * 两块存进条目的都是**快照**：CATIA 那边改了，这里不会自动变。所以头部必须写清
 * 读取时间，超过一天标黄 —— 隔天还在对着看，很可能对的是旧数据。
 */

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
 * `stale` 超过一天为真。解析不出来（老数据 / 手工改过）就返回空串，界面上不显示
 * —— 不猜。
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
