/**
 * AI 识别规格图 → 校核文件。
 *
 * 后端在 `carre-tauri/src/ai.rs`（HTTP 与图片切片）与
 * `commands/checks_ai.rs`（命令）；配置在 `carre/config/ai.json`。
 *
 * 流程：`checkAiRecognize` 拿草稿（**不落盘**）→ 用户在预览里确认/改 →
 * `checkAiSave` 落盘（覆盖前要传 `overwrite: true`）。
 */
import { call } from './ipc'
import type { CheckRow } from './checks'

/** 识别出来的校核表草稿（字段与 `CheckFile` 一致）。 */
export interface CheckFileDraft {
  meta: {
    standard: string
    part_name: string
    table_title: string
    default_unit: string
    notes: string
    品种代号?: string
    组?: string
    /** AI 留痕：这份表是哪次、哪版 prompt、几张图识别出来的 */
    识别?: {
      model: string
      prompt版本: string
      at: string
      images: number
    }
  }
  columns: { key: string; label: string; kind: string; unit: string }[]
  rows: Record<string, unknown>[]
}

/** 一次识别的结果。 */
export interface AiRecognizeResult {
  file: CheckFileDraft
  /** 可以照常使用、但需要人看一眼的地方（`null` 格子、切片提示、缺主键…） */
  warnings: string[]
  model: string
  /** 实际发出去的图片数（长图会切片） */
  images: number
  width: number
  height: number
  elapsedMs: number
}

/** 设置页里的一条供应商（`apiKey` 是掩码，原样传回后端会保留真 key）。 */
export interface AiProviderView {
  id: string
  name: string
  base_url: string
  model: string
  api_key: string
  note: string
  has_key: boolean
}

/** 设置页看到的 AI 配置（字段名与 `ai.json` 一致，可原样回传保存）。 */
export interface AiConfigView {
  active: string
  providers: AiProviderView[]
  max_tokens: number
  timeout_sec: number
  max_px: number
  tile_overlap: number
  temperature: number
  system_as_user: boolean
  use_max_completion_tokens: boolean
  /** 要求服务端按 JSON 输出（默认开；不认这个字段的服务端会自动去掉重发） */
  json_mode: boolean
  /** 现在能不能直接点「识别」 */
  ready: boolean
  /** 不能用的原因（能用时为空串） */
  message: string
}

/** 读 AI 配置（key 已脱敏）。 */
export const checkAiConfig = () => call<AiConfigView>('check_ai_config')

/** 保存 AI 配置（`api_key` 以 `…` 开头时保留盘上的真 key）。 */
export const checkAiApplyConfig = (config: AiConfigView) =>
  call<AiConfigView>('check_ai_apply_config', { config })

/** 测试连接：不带图，只确认 base_url / key / 模型名能通。 */
export const checkAiTest = () => call<string>('check_ai_test')

/**
 * 把**粘贴进来的 JSON** 变成草稿（不联网）。
 *
 * 网页端 AI 往往一次就给对，与其在程序里等两分钟，不如直接贴进来：
 * 解析口径和模型输出完全一致，之后同样走「预览 → 改格 → 保存」。
 */
export const checkAiImportText = (code: string, text: string) =>
  call<AiRecognizeResult>('check_ai_import_text', { code, text })

/** 识别一个编号某个槽位的图，返回草稿（**不落盘**）。 */
export const checkAiRecognize = (code: string, slot: string, note = '', jobId?: string) =>
  call<AiRecognizeResult>('check_ai_recognize', { code, slot, note, jobId: jobId ?? null })

/**
 * 保存确认过的草稿。
 *
 * 目标文件已存在且 `overwrite === false` 时，后端返回以 `NEED_OVERWRITE|` 开头的
 * 错误 —— 前端据此弹「这一组已有校核文件，确认覆盖？」。
 */
export const checkAiSave = (code: string, file: CheckFileDraft, overwrite = false) =>
  call<CheckRow>('check_ai_save', { code, file, overwrite })
