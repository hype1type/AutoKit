/**
 * 信号规则：归一化、认代号、只填空位、描述候选、疑似同写、分布统计。
 *
 * 这几条都是「一改就静默错」的地方：归一化错了 DRC 会误报断成两段；
 * applyRule 写多了会把用户手写的描述冲掉；代号表里重复了永远只会命中前面那条。
 */
import { describe, expect, it } from 'vitest'

import type { PinRow, PinSetRow } from '../src/api/harness'
import {
  BUILTIN_RULES,
  RULE_STANDARDS,
  applyRule,
  confusableGroups,
  descCandidates,
  matchSignal,
  normSignal,
  signalOptions,
  signalUsageOf,
  type SignalRule
} from '../src/ui/signalRules'

let seq = 0

/** 造一行孔：没写的属性一律空着，省得每处都列全。 */
function pin(no: string, patch: Partial<PinRow> = {}): PinRow {
  seq += 1
  return {
    no,
    state: '已用',
    signal: '',
    code: '',
    desc: '',
    descSrc: '',
    kind: '',
    dir: '',
    currentMa: null,
    wire: null,
    terminal: '',
    fuse: '',
    ground: '',
    remark: '',
    ...patch
  }
}

function pinSet(connector: string, rows: PinRow[]): PinSetRow {
  return { connector, configs: { 标准: rows } }
}

describe('normSignal：比对前把同一个网络的不同写法压成一串', () => {
  it('大小写、空白、`.` `_` `-` `/` 全不算数', () => {
    const keys = ['CAN-H', 'CAN_H', 'can h', 'CAN.H', ' CAN/H ', 'CANH'].map(normSignal)
    expect(new Set(keys).size).toBe(1)
    expect(keys[0]).toBe('CANH')
  })

  it('`KL30` 这类端子号去掉前缀，才和 `30` 认成同一个', () => {
    expect(normSignal('KL30')).toBe('30')
    expect(normSignal('kl.15')).toBe('15')
    expect(normSignal('KL30a')).toBe('30A')
  })

  it('`K_LINE` 不能被削成 `INE`：`KL` 后面必须跟数字才去前缀', () => {
    expect(normSignal('K_LINE')).toBe('KLINE')
    expect(matchSignal('K_LINE')?.rule.code).toBe('K_LINE')
  })

  it('`ETH_TX+` 与 `ETH_TX-` 归一后仍不同（`+` / `-` 是极性，不能抹）', () => {
    expect(normSignal('ETH_TX+')).not.toBe(normSignal('ETH_TX-'))
  })

  it('空串归一成空串，调用方好判', () => {
    expect(normSignal('   ')).toBe('')
    expect(normSignal(undefined as unknown as string)).toBe('')
  })
})

describe('matchSignal：认代号', () => {
  it('正名命中优先于别名（`30` 走 code，不靠 `KL30` 的别名兜）', () => {
    expect(matchSignal('30')).toMatchObject({ how: 'code' })
    expect(matchSignal('B+')).toMatchObject({ how: 'alias' })
    expect(matchSignal('B+')?.rule.code).toBe('30')
  })

  it('客车顶棚的常用写法都认得出（这些是现成数据里的真实名字）', () => {
    for (const signal of ['B+', 'GND', 'LAMP+', 'CAN-H', 'CAN_L', 'DOOR', 'ACC', 'IG']) {
      expect(matchSignal(signal), signal).not.toBeNull()
    }
  })

  it('没见过的名字返回 null，不瞎猜', () => {
    expect(matchSignal('XYZ-42')).toBeNull()
    expect(matchSignal('')).toBeNull()
  })

  it('自定义规则排在前面就压过内置（同代号重写靠的是顺序，不是优先级字段）', () => {
    const custom: SignalRule = {
      code: 'LAMP+',
      standard: '自定义',
      aliases: ['顶灯'],
      desc: '顶灯（本厂口径）'
    }
    const hit = matchSignal('LAMP+', [custom, ...BUILTIN_RULES])
    expect(hit?.rule.standard).toBe('自定义')
    expect(hit?.rule.desc).toBe('顶灯（本厂口径）')
  })
})

describe('applyRule：只填空位', () => {
  it('空孔一次填齐代号 / 描述 / 类型 / 方向 / 线径 / 电流', () => {
    const row = pin('1', { signal: 'B+' })
    applyRule(row, matchSignal('B+')!.rule)
    expect(row).toMatchObject({
      code: '30',
      desc: '常电电源',
      descSrc: '规则',
      kind: '电源',
      dir: '入',
      wire: 150
    })
  })

  it('手写过的描述不覆盖（`手动` 是用户的，规则不许碰）', () => {
    const row = pin('2', { signal: 'B+', desc: '左前门升降开关电源', descSrc: '手动' })
    applyRule(row, matchSignal('B+')!.rule)
    expect(row.desc).toBe('左前门升降开关电源')
    expect(row.descSrc).toBe('手动')
  })

  it('上一版是规则填的描述可以刷新（换信号名时不会留旧句子）', () => {
    const row = pin('3', { signal: 'GND', desc: '常电电源', descSrc: '规则' })
    applyRule(row, matchSignal('GND')!.rule)
    expect(row.desc).toBe('搭铁')
  })

  it('已有的类型 / 线径不动（人手改过的粗细比规则默认值可信）', () => {
    const row = pin('4', { signal: 'GND', kind: '模拟', wire: 75 })
    applyRule(row, matchSignal('GND')!.rule)
    expect(row.kind).toBe('模拟')
    expect(row.wire).toBe(75)
  })
})

describe('descCandidates：沿用同代号用过的说法', () => {
  const pins = [
    pin('1', { signal: 'B+', code: '30', desc: '常电电源' }),
    pin('2', { signal: 'KL30', code: '30', desc: '常电电源' }),
    pin('3', { signal: 'B+', code: '30', desc: '蓄电池直供' }),
    pin('4', { signal: 'GND', code: '31', desc: '搭铁' })
  ]

  it('按代号聚起来、按次数排序，并记着来源孔', () => {
    const list = descCandidates(pins, '30')
    expect(list.map((item) => item.desc)).toEqual(['常电电源', '蓄电池直供'])
    expect(list[0].count).toBe(2)
    expect(list[0].from).toBe('1')
  })

  it('写法不同但同代号（`B+` 与 `KL30`）算一处', () => {
    expect(descCandidates(pins, 'KL30').length).toBe(2)
  })

  it('别的代号不混进来', () => {
    expect(descCandidates(pins, '31').map((item) => item.desc)).toEqual(['搭铁'])
  })

  it('代号本身认不出就返回空 —— 没得沿用', () => {
    expect(descCandidates(pins, '')).toEqual([])
    expect(descCandidates(pins, 'NOTHING')).toEqual([])
  })
})

describe('confusableGroups：归一后相同、原文不同', () => {
  it('`CAN-H` 与 `CAN_H` 归成一组，带各自出现次数', () => {
    const groups = confusableGroups(['CAN-H', 'CAN_H', 'CAN-H', 'B+'])
    expect(groups.length).toBe(1)
    expect(groups[0].key).toBe('CANH')
    expect(groups[0].variants).toHaveLength(2)
    expect([...groups[0].variants].sort((a, b) => b.count - a.count)).toEqual([
      { signal: 'CAN-H', count: 2 },
      { signal: 'CAN_H', count: 1 }
    ])
  })

  it('写法统一的信号不进结果（否则一条干净的束也天天报警）', () => {
    expect(confusableGroups(['B+', 'B+', 'GND'])).toEqual([])
  })
})

describe('signalUsageOf：本束分布', () => {
  it('跨接插件累计，位置写成 `代号-孔号`', () => {
    const sets = [
      pinSet('c1', [pin('1', { signal: 'B+', code: '30' }), pin('2', { signal: 'GND', code: '31' })]),
      pinSet('c2', [pin('1', { signal: 'KL30', code: '30' })])
    ]
    const usage = signalUsageOf(sets, (id) => (id === 'c1' ? 'CN01' : 'CN02'))
    expect(usage.get('30')).toMatchObject({ count: 2, places: ['CN01-1', 'CN02-1'] })
    expect(usage.get('31')?.count).toBe(1)
  })

  it('空信号名不占一格（空孔不是网络）', () => {
    const sets = [pinSet('c1', [pin('1', { signal: '', code: '' })])]
    expect(signalUsageOf(sets, (id) => id).size).toBe(0)
  })
})

describe('signalOptions：下拉分组', () => {
  const used = [{ key: '30', signal: 'B+', count: 32, places: ['CN01-1'] }]

  it('分组标题按标准来，且都来自 RULE_STANDARDS', () => {
    const groups = signalOptions(used, BUILTIN_RULES)
    for (const group of groups) expect(RULE_STANDARDS).toContain(group.label)
  })

  it('选项里不带次数（次数只在信号名格的 `×32` 角标上，别把每行都撑长）', () => {
    const all = signalOptions(used, BUILTIN_RULES).flatMap((group) => group.options)
    expect(all.find((item) => item.value === '30')?.label).toBe('30 · 常电电源')
  })

  it('规则表里没有、但本束在用的写法收进「本束已用」，不丢', () => {
    const odd = [{ key: 'XYZ42', signal: 'XYZ-42', count: 2, places: ['CN01-9'] }]
    const all = signalOptions(odd, BUILTIN_RULES).flatMap((group) => group.options)
    expect(all.some((item) => item.value === 'XYZ-42')).toBe(true)
  })
})

describe('缺字段的老数据不许把界面带崩', () => {
  it('行里连 `kind` / `desc` / `code` 都没有时，applyRule 与 descCandidates 都不炸', () => {
    // 真发生过：老版本存的文件少几个键，`.trim()` 打在 undefined 上整页白屏
    const broken = { no: '1', state: '已用', signal: 'B+' } as unknown as PinRow
    expect(() => applyRule(broken, matchSignal('B+')!.rule)).not.toThrow()
    expect(() => descCandidates([broken], '30')).not.toThrow()
    expect(broken.code).toBe('30')
    expect(broken.desc).toBe('常电电源')
    expect(broken.kind).toBe('电源')
  })

  it('line 里没有 signal 时 matchSignal / normSignal 都不炸', () => {
    expect(normSignal(undefined as unknown as string)).toBe('')
    expect(matchSignal(undefined as unknown as string)).toBeNull()
  })
})

describe('内置规则表本身', () => {
  it('代号唯一：重复的永远只会命中前一条，后面的等于没写', () => {
    const keys = BUILTIN_RULES.map((rule) => normSignal(rule.code))
    expect(new Set(keys).size).toBe(keys.length)
  })

  it('别名不许撞别人的正名（`KL31` 既当别名又当正名，认出来就是两条）', () => {
    const codes = new Set(BUILTIN_RULES.map((rule) => normSignal(rule.code)))
    const clash: string[] = []
    for (const rule of BUILTIN_RULES) {
      for (const alias of rule.aliases) {
        const key = normSignal(alias)
        if (key !== normSignal(rule.code) && codes.has(key)) clash.push(`${rule.code} ← ${alias}`)
      }
    }
    expect(clash).toEqual([])
  })

  it('每条都有描述和标准，界面才不会出现空行', () => {
    for (const rule of BUILTIN_RULES) {
      expect(rule.desc.trim(), rule.code).not.toBe('')
      expect(RULE_STANDARDS, rule.code).toContain(rule.standard)
    }
  })
})