/**
 * 离线注册只读模式的界面判定（纯函数 + 少量 DOM 判断，方便单测）。
 *
 * 原则：
 * - 只读 = 能看、能搜、能切页、能筛选、能导出，但不能改数据；
 * - 表单控件除了「搜索 / 筛选」类输入框和显式标了 `data-readonly-allow` 的区域（设置页注册码）
 *   以外，一律当作锁住；
 * - 按钮按文字 / title / aria-label 判定：带写操作动词的拦下，取消 / 关闭 / 刷新 / 查看 /
 *   复制 / 导出 / 筛选这些安全动作放行。后端还有一层命令白名单兜底。
 */

/** 只读模式下点击被拦时的统一提示（与后端 `commands/readonly.rs` 对齐）。 */
export const READONLY_MESSAGE =
  '未注册或注册码无效：软件当前为只读模式，不能修改内容。请到「设置 → 注册」填写有效注册码。'

/** 平台范围只读（Android 汽车标准件）的提示，不能误报成未注册。 */
export const PLATFORM_READONLY_MESSAGE =
  '当前平台的汽车标准件为只读：可以查看、检索和导出，不能编辑或保存。'

/** 显式放行的区域（注册码输入框和「保存注册码」按钮）。 */
export const READONLY_ALLOW_ATTR = 'data-readonly-allow'

const SEARCH_INPUT_RE = /搜索|筛选|查找|过滤|查询|search|filter/i
const SAFE_PHRASE_RE = /清空筛选|清除筛选|重置筛选|重置缩放|恢复缩放|适应窗口|重新连接|重新加载/
const WRITE_WORD_RE =
  /保存|新增|新建|添加|加入|移出|删除|移除|编辑|修改|导入|清空|清除|重置|恢复|还原|重命名|改名|应用|确定|确认|合并|拆分|并成|拆成|设为|设置当前|切换当前|上传|绘制|粘贴|生成|创建|开始|执行|运行|提交|登记|绑定|解绑|补齐|读取|重建|重算|共用|去重|上移|下移/
const ALWAYS_BLOCK_RE = /取消绑定|解除绑定|取消关联|取消选择|移除绑定/
const SAFE_HEAD_RE =
  /^(取消|关闭|返回|刷新|查看|预览|详情|展开|收起|复制|导出|打印|搜索|查询|筛选|全部|折叠|定位|打开|放大|缩小|适应|上一个|下一个|上一页|下一页|去注册|去设置|设置)/

/** 复杂控件：只读时整个控件不允许点开 / 改值。 */
export const VALUE_CONTROL_SELECTOR = [
  '.el-select',
  '.el-select-v2',
  '.el-cascader',
  '.el-date-editor',
  '.el-input-number',
  '.el-switch',
  '.el-checkbox',
  '.el-checkbox-button',
  '.el-radio',
  '.el-radio-button',
  '.el-color-picker',
  '.el-slider',
  '.el-upload',
  '.el-transfer',
  '.el-autocomplete'
].join(',')

export interface InputAttrs {
  type?: string | null
  placeholder?: string | null
  ariaLabel?: string | null
  title?: string | null
}

/** 这个输入框是不是「搜索 / 筛选」框（只读时仍可用）。 */
export function isSearchLikeInput(attrs: InputAttrs): boolean {
  if ((attrs.type ?? '').toLowerCase() === 'search') return true
  const text = [attrs.placeholder, attrs.ariaLabel, attrs.title].filter(Boolean).join(' ')
  return SEARCH_INPUT_RE.test(text)
}

/** 按钮（或菜单项）文字是否属于会改数据的写操作。 */
export function isReadonlyButtonBlocked(label: string): boolean {
  const text = label.replace(/\s+/g, '')
  if (!text) return false
  if (text.includes('保存注册码')) return false
  if (ALWAYS_BLOCK_RE.test(text)) return true
  if (SAFE_PHRASE_RE.test(text)) return false
  if (WRITE_WORD_RE.test(text)) return true
  if (SAFE_HEAD_RE.test(text)) return false
  return false
}

/** 是否在显式放行区域（设置页注册区）。 */
export function inReadonlyAllowArea(el: Element | null): boolean {
  return Boolean(el?.closest(`[${READONLY_ALLOW_ATTR}]`))
}

/** 原生输入框 / 文本域 / 下拉是否属于只读时可继续用的例外。 */
export function isAllowedNativeControl(el: Element | null): boolean {
  if (!(el instanceof HTMLElement)) return false
  if (inReadonlyAllowArea(el)) return true
  if (el instanceof HTMLInputElement) {
    if (el.type === 'checkbox' || el.type === 'radio' || el.type === 'file') return false
    return isSearchLikeInput({
      type: el.type,
      placeholder: el.placeholder,
      ariaLabel: el.getAttribute('aria-label'),
      title: el.title
    })
  }
  return false
}

/** 原生可编辑控件（输入框、文本域、下拉、contenteditable）。 */
export function editableControlOf(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof Element)) return null
  const el = target.closest('input, textarea, select, [contenteditable="true"]')
  return el instanceof HTMLElement ? el : null
}

/** 当前聚焦的原生控件是否应该锁住输入。 */
export function isBlockedEditable(el: Element | null): boolean {
  if (!(el instanceof HTMLElement)) return false
  if (inReadonlyAllowArea(el)) return false
  if (el instanceof HTMLInputElement) {
    return !isAllowedNativeControl(el)
  }
  if (el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement) return true
  if (el.isContentEditable || el.closest('[contenteditable="true"]')) return true
  return false
}

/** 这个元素是否是只读时需要拦下的复杂控件（下拉 / 开关 / 勾选 / 日期 / 数字框等）。 */
export function blockedValueControlOf(target: EventTarget | null): Element | null {
  if (!(target instanceof Element)) return null
  if (inReadonlyAllowArea(target)) return null
  const ctrl = target.closest(VALUE_CONTROL_SELECTOR)
  return ctrl
}

/** 下拉 / 日期 / 自动补全弹层里的选项（点一下就会改值，只读时一律拦）。 */
export function blockedFloatingValueOf(target: EventTarget | null): Element | null {
  if (!(target instanceof Element)) return null
  if (inReadonlyAllowArea(target)) return null
  return target.closest(
    '.el-select-dropdown__item, .el-cascader-node, .el-picker-panel, .el-autocomplete-suggestion li'
  )
}

/** element-plus 输入框上的清除/后缀按钮（不锁的话点一下就把值清掉）。 */
export function blockedInputAffixOf(target: EventTarget | null): Element | null {
  if (!(target instanceof Element)) return null
  if (inReadonlyAllowArea(target)) return null
  const affix = target.closest('.el-input__suffix, .el-input__prefix, .el-input-group__append, .el-input-group__prepend')
  if (!affix) return null
  const box = affix.closest('.el-input, .el-textarea')
  const input = box?.querySelector('input, textarea') ?? null
  if (input && isAllowedNativeControl(input)) return null
  return affix
}

/** 从按钮 / 菜单项上取用于判定的文字（正文 + title + aria-label）。 */
export function controlLabel(el: Element): string {
  const parts = [
    el.textContent ?? '',
    el.getAttribute('title') ?? '',
    el.getAttribute('aria-label') ?? ''
  ]
  return parts.join(' ').replace(/\s+/g, ' ').trim()
}