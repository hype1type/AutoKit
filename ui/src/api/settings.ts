/** 设置接口（对应 carre-tauri 的 commands/settings.rs）。 */

import { call } from './ipc'

export interface UiState {
  inputPaneVisible: boolean
  windowTopmost: boolean
  floatingBall: boolean
  geometry: string
  activeTool: string
  catalogSplit: number
  pickRatio: number
  parserInputWidth: number
  clipboardWatch: boolean
  themeDark: boolean
  /** 配色方案 id（见 ui/colorSchemes.ts）。 */
  colorScheme: string
  /** 启动时把窗口摆到鼠标所在那块显示器的正中间。 */
  followCursor: boolean
}

export interface UiPatch {
  inputPaneVisible?: boolean
  windowTopmost?: boolean
  floatingBall?: boolean
  activeTool?: string
  catalogSplit?: number
  pickRatio?: number
  parserInputWidth?: number
  clipboardWatch?: boolean
  themeDark?: boolean
  colorScheme?: string
  followCursor?: boolean
}

export interface Limits {
  splitMin: number
  splitMax: number
  pickMin: number
  pickMax: number
  inputMin: number
  inputMax: number
}

export interface SettingsView {
  ui: UiState
  order: string[]
  checked: Record<string, boolean>
  selected: string[]
  enableDupCheck: boolean
  autoAddHistory: boolean
  limits: Limits
  configPath: string
  dataDir: string
}

export const uiState = () => call<UiState>('ui_state')
export const saveUi = (patch: UiPatch) => call<UiState>('save_ui', { patch })
export const settingsView = () => call<SettingsView>('settings_view')
export const resetUi = () => call<UiState>('reset_ui')
export const setTopmost = (topmost: boolean) => call<UiState>('set_topmost', { topmost })
export const configText = () => call<string>('config_text')
export const backupConfig = () => call<boolean>('backup_config')
