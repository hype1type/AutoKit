/**
 * 接插件弹窗里那几个外键字段的候选、显示与提示（纯函数，可单测）。
 *
 * 这些字段以前是自由文本：要人背 `d-0003` 和 `h-0002/c-0001`，填错了不会报错 ——
 * 只在追路径时表现为「这根线就到这儿」。换成选择器以后**判断仍然一条都不在这里**：
 * 配对状态是后端算的（`MateState`），这里只回答「下拉里有哪些项、当前值显示成什么」。
 *
 * 一条硬规矩：**当前值不在候选里也必须出现**（`gone`）。只从候选里取值会留一个
 * 看不见的坑：打开弹窗、什么都没改、点确定，那个查不到的值就被静默清掉了。
 * 「读的时候退化为空」是对的，「原样写回去的时候退化为空」是数据丢失。
 */

import type { DeviceRow, MateRow } from '../api/harness'
import { mateOptionLabel } from './harnessMate'

export interface PickOption {
  value: string
  label: string
  /** 当前值已经查不到了：保留它只为「原样保存」不把它抹掉，界面上要画成灰的。 */
  gone: boolean
}

/** 器件那一行写成什么：位号是图纸上认的，名称用来确认是不是那台。 */
export function deviceLabel(device: DeviceRow): string {
  const tag = device.tag.trim()
  const name = device.name.trim()
  if (tag && name) return `${tag} · ${name}`
  return tag || name || device.id
}

/**
 * 器件候选。空值不在列表里 —— 「没挂器件」由 `clearable` 表达，
 * 硬塞一个「（无）」选项会和「挂了一台叫无的电器」长得一样。
 */
export function deviceOptions(devices: DeviceRow[], current: string): PickOption[] {
  const options: PickOption[] = devices.map((device) => ({
    value: device.id,
    label: deviceLabel(device),
    gone: false
  }))
  // 位号排序按数字走：A2 要排在 A10 前面，字典序会反过来
  options.sort((a, b) => a.label.localeCompare(b.label, 'zh', { numeric: true }))

  const key = current.trim()
  if (key && !options.some((item) => item.value === key)) {
    // 放最前面：它只能是「原来挂的那台被删了」，是打开弹窗时最该看见的一条
    options.unshift({ value: key, label: `${key}（器件表里已没有）`, gone: true })
  }
  return options
}

/**
 * 配对候选：平铺，每条 label 带线束号（`HX-0102.C01 · 线束 HX-0102`）。
 *
 * 不按线束分组：label 里已经有线束号，分组只是把同一件事再说一遍，而且
 * `el-select` 的过滤只看 option 的 label —— 分组头不参与搜索，搜 `HX-0102`
 * 还是靠 label 命中。连接分区那张配对表也是这么平铺的，**同一个字段两处要长得一样**。
 */
export function mateOptions(mates: MateRow[], selfKey: string, current: string): PickOption[] {
  const options: PickOption[] = []
  for (const row of mates) {
    // 自己不能配自己（后端也会报「配对件写的是它自己」）
    if (row.key === selfKey) continue
    options.push({ value: row.key, label: mateOptionLabel(row), gone: false })
  }

  const key = current.trim()
  const known = key !== selfKey && mates.some((row) => row.key === key)
  if (key && !known) {
    // 兜底放最前面：打开弹窗时这是最该看见的一条（对方那条线束被删了，或填的是自己）
    options.unshift({
      value: key,
      label: `${key}${key === selfKey ? '（填的是自己）' : '（这一条已不存在）'}`,
      gone: true
    })
  }
  return options
}

/**
 * 选完配对件以后那一行提示（空 = 不用说话）。
 *
 * 只读本地已知的 `mate` 字段，**不推算配对状态** —— 草稿还没落盘，后端算的状态
 * 是上次保存时的，拿它显示就是骗人（连接分区里那条「待保存」同一个道理）。
 * 所以这里说的是「对方那头现在写着什么」，而不是「配好了没有」。
 */
export function mateHint(mates: MateRow[], selfKey: string, mate: string): string {
  const key = mate.trim()
  if (!key) return ''
  if (key === selfKey) return '这一项填的是它自己：对插不会发生在同一个插头里'
  if (!key.includes('/')) return '看不懂：要写成 线束id/接插件id（如 h-0002/c-0001）'

  const other = mates.find((row) => row.key === key)
  if (!other) return '这一条不在任何线束里：那条线束或那个接插件可能被删了'
  const back = other.mate.trim()
  if (!back) {
    return `对方（${other.code.trim() || other.id}）还没填配对件：追溯会在这里断掉`
  }
  if (back !== selfKey) return `对方填的是 ${back}，不是这一条`
  return ''
}
