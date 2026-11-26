/**
 * 「标准件」块用到的辅助命令（对应旧版 `tools/pages/parts.rs` 调的那几个 core 函数）。
 *
 * 规则都在 core 里：型号怎么对到目录编号、公称直径怎么解析、螺距档位、螺纹件名怎么拼。
 * 这里只负责转手，前端不复制任何一条。
 */
import { call } from './ipc'

/** 一行「标准件」在目录里的身份。 */
export interface PartAssist {
  code: string
  /** 型号真的解析到了目录里的一条；对不上时 `code` 只是原样大写。 */
  found: boolean
  name: string
  /** 从型号里解析出来的公称直径（解析不出是 null）。 */
  autoDiameter: string | null
  standard: string
  page: number
}

export const partAssist = (model: string) => call<PartAssist>('part_assist', { model })

/**
 * 一批型号的目录信息（顺序与入参一致）。
 *
 * 知识工程块一次要问好几个：目录里的**标准件名称**、品种代号（和「标准件」块对账）。
 * 一条命令问完，不是让前端循环调 `part_assist` —— 一屏五六个零件就是五六个 IPC。
 */
export const partInfos = (models: string[]) => call<PartAssist[]>('part_infos', { models })

export interface PartLine {
  model: string
  name: string
}

/** 粘贴一大段选型文本 → 若干行（旧版「粘贴选型…」）。 */
export const parsePartsText = (text: string) =>
  call<PartLine[]>('parse_parts_text', { text })

/** 一行存成 `型号` 或 `型号<Tab>名称`。 */
export const partsJoinLine = (model: string, name: string) =>
  call<string>('parts_join_line', { model, name })

export const partsSplitLine = (line: string) =>
  call<PartLine>('parts_split_line', { line })

export interface PitchOption {
  pitch: string
  /** 粗牙（通常是默认那个）。 */
  coarse: boolean
}

export const threadPitches = (diameter: string) =>
  call<PitchOption[]>('thread_pitches', { diameter })

/** 螺纹件名：`螺母-M05*0.8`。 */
export const threadPartName = (noun: string, diameter: string, pitch: string) =>
  call<string>('thread_part_name', { noun, diameter, pitch })

export const threadDiameterLabel = (diameter: string) =>
  call<string>('thread_diameter_label', { diameter })

/** 这个公称直径在螺纹表里有没有（手填时提示用）。 */
export const threadKnown = (diameter: string) => call<boolean>('thread_known', { diameter })
