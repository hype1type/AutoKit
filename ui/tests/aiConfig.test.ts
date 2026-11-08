/**
 * AI 设置页的判断（`ui/aiConfig.ts`）。
 *
 * 这一块最容易被改坏的是「改了配置反而把 key 弄丢」和「删掉当前供应商后 active 悬空」，
 * 所以两条都要有用例：前者靠掩码约定（`…456` 原样传回），后者靠 `activeAfterRemove`。
 */
import { describe, expect, it } from 'vitest'

import {
  activeAfterRemove,
  activeProvider,
  blankProvider,
  configBadge,
  isMaskedKey,
  keyPlaceholder,
  missingOf,
  nextProviderId,
  providerTag
} from '../src/ui/aiConfig'
import type { AiConfigView, AiProviderView } from '../src/api/checksAi'

function provider(overrides: Partial<AiProviderView> = {}): AiProviderView {
  return {
    id: 'p1',
    name: '公司网关',
    base_url: 'https://api.example.com/v1',
    model: 'qwen-vl-max',
    api_key: '…456',
    note: '',
    has_key: true,
    ...overrides
  }
}

function config(overrides: Partial<AiConfigView> = {}): AiConfigView {
  return {
    active: 'p1',
    providers: [provider()],
    max_tokens: 16000,
    timeout_sec: 120,
    max_px: 1600000,
    tile_overlap: 120,
    temperature: 0,
    system_as_user: false,
    use_max_completion_tokens: false,
    json_mode: true,
    ready: true,
    message: '',
    ...overrides
  }
}

describe('new id / blank provider', () => {
  it('id 不撞已有的', () => {
    expect(nextProviderId([])).toBe('p1')
    expect(nextProviderId([provider({ id: 'p1' }), provider({ id: 'p2' })])).toBe('p3')
    // 删掉中间那条也不复用，避免「保存后才想起来指向谁」
    expect(nextProviderId([provider({ id: 'p1' }), provider({ id: 'p3' })])).toBe('p2')
  })

  it('空白供应商不带任何厂商预置值', () => {
    const blank = blankProvider([])
    expect(blank).toEqual({
      id: 'p1',
      name: '',
      base_url: '',
      model: '',
      api_key: '',
      note: '',
      has_key: false
    })
  })
})

describe('missingOf / providerTag', () => {
  it('按「名称 → 地址 → 模型 → 密钥」的顺序说缺什么', () => {
    expect(missingOf(provider())).toEqual([])
    expect(missingOf(provider({ name: ' ', base_url: '', model: '' }))).toEqual([
      '名称',
      '接口地址',
      '模型名'
    ])
    expect(missingOf(provider({ has_key: false, api_key: '' }))).toEqual(['密钥'])
  })

  it('标签一句话说清状态', () => {
    expect(providerTag(provider())).toEqual({ text: '可用于识别', type: 'success' })
    expect(providerTag(provider({ model: '' }))).toEqual({ text: '缺模型名', type: 'warning' })
  })

  it('掩码只认前缀（`…` 或 `...`）', () => {
    expect(isMaskedKey('…456')).toBe(true)
    expect(isMaskedKey('...456')).toBe(true)
    expect(isMaskedKey('sk-123456')).toBe(false)
    expect(isMaskedKey('')).toBe(false)
  })

  it('已存 key 时占位提示「留空即不修改」', () => {
    expect(keyPlaceholder(provider())).toContain('留空表示不修改')
    expect(keyPlaceholder(provider({ has_key: false }))).toContain('粘贴 API key')
  })
})

describe('activeProvider / configBadge', () => {
  it('active 指向不存在时返回 null', () => {
    expect(activeProvider(config({ active: 'p9' }))).toBeNull()
    expect(activeProvider(null)).toBeNull()
    expect(activeProvider(config())?.name).toBe('公司网关')
  })

  it('能用时说清是谁在干活，不能用时说原因', () => {
    expect(configBadge(config())).toEqual({ text: '当前用「公司网关」识别', type: 'success' })
    expect(
      configBadge(config({ ready: false, message: '还没配置 AI 识别' })).text
    ).toBe('还没配置 AI 识别')
    // 后端没给 message 时也要有话说，不能空白标签
    expect(configBadge(config({ ready: false, message: '' })).text).toContain('还不能识别')
    expect(configBadge(null).type).toBe('warning')
  })
})

describe('activeAfterRemove', () => {
  it('删的正好是当前那条 → 落到第一条', () => {
    const before = config({
      providers: [provider({ id: 'p1' }), provider({ id: 'p2', name: '备用' })]
    })
    const after = activeAfterRemove(before, 'p1')
    expect(after.active).toBe('p2')
    expect(after.providers.map((item) => item.id)).toEqual(['p2'])
  })

  it('删别的条目不动 active', () => {
    const before = config({
      providers: [provider({ id: 'p1' }), provider({ id: 'p2' })]
    })
    const after = activeAfterRemove(before, 'p2')
    expect(after.active).toBe('p1')
    expect(after.providers).toHaveLength(1)
  })

  it('删光之后 active 清空（后端会据此报「还没配置」）', () => {
    const after = activeAfterRemove(config(), 'p1')
    expect(after.active).toBe('')
    expect(after.providers).toEqual([])
  })
})
