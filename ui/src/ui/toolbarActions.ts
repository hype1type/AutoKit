/**
 * 画板工具栏「更多」面板的动作模型（平板端用）。
 *
 * 桌面上工具栏能横着一排放二十来个按钮；平板屏幕窄、手指点按热区要大，
 * 平铺二十个按钮会折成三四行把画布挤没。所以平板端只留常用按钮在工具栏单行里，
 * 其余收进底部「更多」面板：每个动作带自己的状态（active/disabled）和回调。
 */
export interface ToolbarAction {
  /** 稳定 key（v-for 与测试定位用）。 */
  key: string
  label: string
  /** 长按 / 悬停提示；可选。 */
  title?: string
  /** 开关类动作：当前是否打开。 */
  active?: boolean
  disabled?: boolean
  danger?: boolean
  /** 点下去做什么（面板会先关闭再执行）。 */
  run: () => void
}