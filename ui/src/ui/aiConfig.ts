/**
 * AI 设置页的判断：哪个供应商能用、缺什么、当前生效的是谁。
 *
 * 「能不能识别」的最终裁决在 Rust（`AiConfig::active_provider`），这里只负责
 * **在按钮旁边说清楚缺什么** —— 让用户不用点一次、看一次报错才知道。
 */
import type { AiConfigView, AiProviderView } from '../api/checksAi'

/** key 的掩码长这样：`…456`（后端只给后 3 位）。原样传回去表示「不改」。 */
export function isMaskedKey(text: string): boolean {
  return text.startsWith('…') || text.startsWith('...')
}

/** 新供应商的 id：`p1` / `p2` …（删了再加也不撞）。 */
export function nextProviderId(providers: AiProviderView[]): string {
  const used = new Set(providers.map((item) => item.id))
  for (let index = 1; index < 1000; index += 1) {
    const id = `p${index}`
    if (!used.has(id)) return id
  }
  return `p${Date.now()}`
}

/** 空白的一条供应商（不给任何厂商预置值 —— 程序不绑供应商）。 */
export function blankProvider(providers: AiProviderView[]): AiProviderView {
  return {
    id: nextProviderId(providers),
    name: '',
    base_url: '',
    model: '',
    api_key: '',
    note: '',
    has_key: false
  }
}

/** 这一条还缺哪些必填项（用来在标签上直说）。 */
export function missingOf(provider: AiProviderView): string[] {
  const missing: string[] = []
  if (!provider.name.trim()) missing.push('名称')
  if (!provider.base_url.trim()) missing.push('接口地址')
  if (!provider.model.trim()) missing.push('模型名')
  if (!provider.has_key && !provider.api_key.trim()) missing.push('密钥')
  return missing
}

/** 供应商标签：能用 / 缺什么。 */
export function providerTag(provider: AiProviderView): { text: string; type: 'success' | 'warning' } {
  const missing = missingOf(provider)
  if (missing.length === 0) return { text: '可用于识别', type: 'success' }
  return { text: `缺${missing.join(' / ')}`, type: 'warning' }
}

/** 密钥输入框的占位：已有 key 时提示「留空即不修改」。 */
export function keyPlaceholder(provider: AiProviderView): string {
  return provider.has_key ? '已保存，留空表示不修改' : '粘贴 API key（只存在本机 config/ai.json）'
}

/** 当前生效的供应商（active 指向的那条；找不到返回 null）。 */
export function activeProvider(config: AiConfigView | null): AiProviderView | null {
  if (!config) return null
  return config.providers.find((item) => item.id === config.active) ?? null
}

/** 设置页顶部那句状态：能用时说明是谁在干活，不能用时说原因。 */
export function configBadge(config: AiConfigView | null): { text: string; type: 'success' | 'warning' } {
  if (!config) return { text: '读取中…', type: 'warning' }
  const current = activeProvider(config)
  if (!config.ready) {
    return { text: config.message || '还不能识别：先加一个供应商并填齐地址 / 模型 / 密钥', type: 'warning' }
  }
  return { text: `当前用「${current?.name || current?.model || '未命名'}」识别`, type: 'success' }
}

/**
 * 删除一条供应商：**先删掉**，再处理 `active`。
 * 删的正好是当前那条 → 落到第一条；一条都不剩 → 清空。
 */
export function activeAfterRemove(config: AiConfigView, id: string): AiConfigView {
  const rest = config.providers.filter((item) => item.id !== id)
  const active = config.active === id ? (rest[0]?.id ?? '') : config.active
  return { ...config, providers: rest, active }
}
