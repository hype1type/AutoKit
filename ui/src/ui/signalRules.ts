/**
 * 信号名 → 规范代号 → 功能描述（§24）。
 *
 * 这件事的前提是**信号名本身已经是网络键**：`harnessCheck` 的「同一信号断成几段」
 * 和「两个信号短在一起」都是拿信号名比的，所以两个孔写 `CAN-H` / `CAN_H`，
 * 在电气上就是两个不同的网络。于是这里的第一职责不是「帮你少打字」，
 * 而是**把同一个网络的两种写法认成一个**（比对时归一，不回写用户原文）。
 *
 * 三条边界，写死在代码里，别在界面上讨价还价：
 *
 * 1. **不回写 `signal`**。图纸上的字要和孔位表一致，悄悄把别人写的 `CAN-H` 改成
 *    `CAN_H` 比不改更坏。归一后的键存在 `pin.code` 里，两者并存。
 * 2. **只填空位**。规则是建议值，不是裁决；已有值一律不覆盖。
 *    描述在「空着」或「上一版是规则填的」时才刷新 —— 手写过一句就不再动。
 * 3. **同名代号跨多台接插件是常态，不是错误**。`B+` 在 31 台里出现 32 次，
 *    这是线束的本质。查重只用来「沿用同一套措辞」和「发现同义不同写」，
 *    不参与 DRC 的对错判定。
 *
 * 单位跟本体一致：线径 `mm² × 100`、电流 mA。
 */
import type { PinRow, PinSetRow } from '../api/harness'

/** 一条信号规则。内置与自定义同构 —— 界面上能改的，代码里也是同一个结构。 */
export interface SignalRule {
  /** 规范代号（`30` / `CAN_H`）：**这是唯一键**。同一张表里不许重复。 */
  code: string
  /** 出处，界面上按它分组：`DIN 72552` / `通信总线` / `客车顶棚` / `自定义`。 */
  standard: string
  /** 别名，检索用。`30` 认 `KL30` / `B+` / `常电`。 */
  aliases: string[]
  /** 命中了写进「功能描述」的那句**纯职能**话（和现有 32 处「常电电源」同一种写法）。 */
  desc: string
  /** 连带填的类型 / 方向 / 线径 / 电流 / 备注：**只填空位**。 */
  kind?: string
  dir?: string
  wire?: number | null
  amp?: number | null
  remark?: string
  /** 悬停看的解释，**不落库** —— 『30 是常电』这件事不该抄进每个孔的备注。 */
  note?: string
}

/** 一条规则的可读出处顺序（下拉里分组的先后）。 */
export const RULE_STANDARDS = ['DIN 72552', '通信总线', '客车顶棚', '自定义']

/**
 * 内置规则。
 *
 * 三组混装，不按「一家标准」收口：国内客车图纸上写的是 `B+` / `GND` / `CAN-H`
 * 这种英文网络名，只上 DIN 会把现成数据全打成「未识别」。所以 DIN 的端子号做正名，
 * 常用英文写法全进别名 —— 一个代号只有一个正身，别名负责认亲。
 *
 * 默认线径按本项目现有数据取（`B+` 1.5 mm²、`CAN_*` 0.5 mm²、顶灯 0.75 mm²），
 * 新孔填出来的粗细才和旁边的孔一致。
 */
export const BUILTIN_RULES: SignalRule[] = [
  // ---- DIN 72552：端子标号 ----
  {
    code: '30',
    standard: 'DIN 72552',
    aliases: ['KL30', 'KL.30', 'B+', 'BATT+', '常电', '蓄电池正极'],
    desc: '常电电源',
    kind: '电源',
    dir: '入',
    wire: 150,
    note: '蓄电池正极直连，不经任何开关（KL30）'
  },
  {
    code: '30a',
    standard: 'DIN 72552',
    aliases: ['KL30A'],
    desc: '第二蓄电池',
    kind: '电源',
    dir: '入',
    wire: 150,
    note: '双电池系统的第二组正极'
  },
  {
    code: '31',
    standard: 'DIN 72552',
    aliases: ['KL31', 'GND', 'GROUND', 'EARTH', '搭铁', '地线', '负极'],
    desc: '搭铁',
    kind: '接地',
    dir: '入',
    wire: 150,
    note: '车身 / 车架搭铁（KL31）'
  },
  {
    code: '31a',
    standard: 'DIN 72552',
    aliases: ['KL31A'],
    desc: '搭铁回线',
    kind: '接地',
    dir: '入',
    wire: 150,
    note: '第二搭铁回线：信号地单独走，避免被负载电流串扰'
  },
  {
    code: '15',
    standard: 'DIN 72552',
    aliases: ['KL15', 'KL.15', 'IG', 'IGN', '点火', 'ON档'],
    desc: '点火电源',
    kind: '电源',
    dir: '入',
    wire: 100,
    note: '点火开关 ON / F 档后才带电（KL15）'
  },
  {
    code: '15a',
    standard: 'DIN 72552',
    aliases: ['KL15A'],
    desc: '点火电源（附加）',
    kind: '电源',
    dir: '入',
    wire: 75,
    note: '附加负载用，容量小于 KL15'
  },
  {
    code: '50',
    standard: 'DIN 72552',
    aliases: ['KL50', '起动', 'START'],
    desc: '起动机控制',
    kind: '信号',
    dir: '出',
    wire: 150,
    note: '起动机电磁开关控制线（KL50）'
  },
  {
    code: '53',
    standard: 'DIN 72552',
    aliases: ['KL53'],
    desc: '雨刮电源',
    kind: '电源',
    dir: '入',
    wire: 150,
    note: '雨刮电机电源（KL53）'
  },
  {
    code: '53a',
    standard: 'DIN 72552',
    aliases: ['KL53A'],
    desc: '雨刮回位',
    kind: '信号',
    dir: '入',
    wire: 50,
    note: '雨刮自动回位信号'
  },
  {
    code: '54',
    standard: 'DIN 72552',
    aliases: ['KL54'],
    desc: '制动灯开关',
    kind: '信号',
    dir: '入',
    wire: 50,
    note: '制动灯开关后的那一段（KL54）；到灯的那段用 `BRAKE`'
  },
  {
    code: '56a',
    standard: 'DIN 72552',
    aliases: ['KL56A'],
    desc: '远光',
    kind: '信号',
    dir: '出',
    wire: 100,
    note: '前照灯远光（KL56a）'
  },
  {
    code: '56b',
    standard: 'DIN 72552',
    aliases: ['KL56B'],
    desc: '近光',
    kind: '信号',
    dir: '出',
    wire: 100,
    note: '前照灯近光（KL56b）'
  },
  {
    code: '58',
    standard: 'DIN 72552',
    aliases: ['KL58'],
    desc: '示宽灯',
    kind: '信号',
    dir: '出',
    wire: 75,
    note: '示宽 / 尾灯 / 牌照灯（KL58）'
  },
  {
    code: '61',
    standard: 'DIN 72552',
    aliases: ['KL61', 'D+'],
    desc: '充电指示',
    kind: '信号',
    dir: '入',
    wire: 50,
    note: '发电机 D+，充电指示灯（KL61）'
  },
  {
    code: '85',
    standard: 'DIN 72552',
    aliases: ['KL85'],
    desc: '继电器线圈负极',
    kind: '信号',
    dir: '入',
    wire: 50,
    note: '线圈控制端（低边驱动）'
  },
  {
    code: '86',
    standard: 'DIN 72552',
    aliases: ['KL86'],
    desc: '继电器线圈正极',
    kind: '信号',
    dir: '入',
    wire: 50,
    note: '线圈电源端'
  },
  {
    code: '87',
    standard: 'DIN 72552',
    aliases: ['KL87'],
    desc: '继电器触点常开',
    kind: '信号',
    dir: '出',
    wire: 100,
    note: '常开触点输出（KL87）'
  },
  {
    code: '87a',
    standard: 'DIN 72552',
    aliases: ['KL87A'],
    desc: '继电器触点常闭',
    kind: '信号',
    dir: '出',
    wire: 100,
    note: '常闭触点输出（KL87a）'
  },
  {
    code: '49',
    standard: 'DIN 72552',
    aliases: ['KL49'],
    desc: '转向灯输入',
    kind: '信号',
    dir: '入',
    wire: 100,
    note: '闪光器输入（KL49）'
  },
  {
    code: '49a',
    standard: 'DIN 72552',
    aliases: ['KL49A'],
    desc: '转向灯输出',
    kind: '信号',
    dir: '出',
    wire: 100,
    note: '闪光器输出（KL49a）'
  },
  {
    code: 'W',
    standard: 'DIN 72552',
    aliases: ['KLW'],
    desc: '车速信号',
    kind: '信号',
    dir: '入',
    wire: 50,
    note: '车速传感器 / 变速箱输出（KLW）'
  },
  {
    code: 'L',
    standard: 'DIN 72552',
    aliases: ['KL L'],
    desc: '左转向灯',
    kind: '信号',
    dir: '出',
    wire: 100,
    note: '左侧转向灯（DIN 的 L）'
  },
  {
    code: 'R',
    standard: 'DIN 72552',
    aliases: ['KL R'],
    desc: '右转向灯',
    kind: '信号',
    dir: '出',
    wire: 100,
    note: '右侧转向灯（DIN 的 R）'
  },

  // ---- 通信总线 ----
  {
    code: 'CAN_H',
    standard: '通信总线',
    aliases: ['CANH', 'CAN-H', 'CAN 高', 'CAN高'],
    desc: 'CAN 高',
    kind: '总线',
    dir: '双向',
    wire: 50,
    remark: '双绞',
    note: 'CAN 高位，与 CAN_L 双绞，两端 120 Ω 终端'
  },
  {
    code: 'CAN_L',
    standard: '通信总线',
    aliases: ['CANL', 'CAN-L', 'CAN 低', 'CAN低'],
    desc: 'CAN 低',
    kind: '总线',
    dir: '双向',
    wire: 50,
    remark: '双绞',
    note: 'CAN 低位，与 CAN_H 双绞'
  },
  {
    code: 'CAN1_H',
    standard: '通信总线',
    aliases: ['CAN1H', 'CAN-H1'],
    desc: 'CAN1 高',
    kind: '总线',
    dir: '双向',
    wire: 50,
    remark: '双绞',
    note: '第一路 CAN 高位（多路 CAN 时用编号区分）'
  },
  {
    code: 'CAN1_L',
    standard: '通信总线',
    aliases: ['CAN1L', 'CAN-L1'],
    desc: 'CAN1 低',
    kind: '总线',
    dir: '双向',
    wire: 50,
    remark: '双绞',
    note: '第一路 CAN 低位'
  },
  {
    code: 'CAN2_H',
    standard: '通信总线',
    aliases: ['CAN2H', 'CAN-H2'],
    desc: 'CAN2 高',
    kind: '总线',
    dir: '双向',
    wire: 50,
    remark: '双绞',
    note: '第二路 CAN 高位'
  },
  {
    code: 'CAN2_L',
    standard: '通信总线',
    aliases: ['CAN2L', 'CAN-L2'],
    desc: 'CAN2 低',
    kind: '总线',
    dir: '双向',
    wire: 50,
    remark: '双绞',
    note: '第二路 CAN 低位'
  },
  {
    code: 'LIN',
    standard: '通信总线',
    aliases: ['LINBUS', 'LIN 总线'],
    desc: 'LIN 总线',
    kind: '总线',
    dir: '双向',
    wire: 50,
    note: '单线主从总线，常挂在 CAN 节点下当子网'
  },
  {
    code: 'K_LINE',
    standard: '通信总线',
    aliases: ['KLINE', 'K-LINE', 'K线'],
    desc: 'K 线诊断',
    kind: '总线',
    dir: '双向',
    wire: 50,
    note: 'ISO 9141 诊断 K 线'
  },
  {
    code: 'J1939_H',
    standard: '通信总线',
    aliases: ['J1939H', '1939H'],
    desc: 'J1939 高',
    kind: '总线',
    dir: '双向',
    wire: 50,
    remark: '双绞',
    note: '商用车 J1939（CAN 扩展协议）高位'
  },
  {
    code: 'J1939_L',
    standard: '通信总线',
    aliases: ['J1939L', '1939L'],
    desc: 'J1939 低',
    kind: '总线',
    dir: '双向',
    wire: 50,
    remark: '双绞',
    note: '商用车 J1939 低位'
  },
  {
    code: 'ETH_TX+',
    standard: '通信总线',
    aliases: ['ETHTX+', 'TX+'],
    desc: '以太网发送正',
    kind: '总线',
    dir: '出',
    wire: 35,
    remark: '屏蔽双绞',
    note: '车载以太网 100BASE-T1 / 1000BASE-T1'
  },
  {
    code: 'ETH_TX-',
    standard: '通信总线',
    aliases: ['ETHTX-', 'TX-'],
    desc: '以太网发送负',
    kind: '总线',
    dir: '出',
    wire: 35,
    remark: '屏蔽双绞',
    note: '车载以太网发送负极'
  },
  {
    code: 'ETH_RX+',
    standard: '通信总线',
    aliases: ['ETHRX+', 'RX+'],
    desc: '以太网接收正',
    kind: '总线',
    dir: '入',
    wire: 35,
    remark: '屏蔽双绞',
    note: '车载以太网接收正极'
  },
  {
    code: 'ETH_RX-',
    standard: '通信总线',
    aliases: ['ETHRX-', 'RX-'],
    desc: '以太网接收负',
    kind: '总线',
    dir: '入',
    wire: 35,
    remark: '屏蔽双绞',
    note: '车载以太网接收负极'
  },

  // ---- 客车顶棚：这一束里真正常用的功能网络 ----
  {
    code: 'LAMP+',
    standard: '客车顶棚',
    aliases: ['LAMP', '顶灯+', '顶灯正极'],
    desc: '顶灯正极',
    kind: '信号',
    dir: '出',
    wire: 75,
    note: '顶灯 / 阅读灯的正极那一路'
  },
  {
    code: 'DOOR',
    standard: '客车顶棚',
    aliases: ['门控', 'DOOR-SW'],
    desc: '门控信号',
    kind: '信号',
    dir: '入',
    wire: 75,
    note: '门开关状态，顶灯常由它触发'
  },
  {
    code: 'HORN',
    standard: '客车顶棚',
    aliases: ['喇叭'],
    desc: '喇叭',
    kind: '信号',
    dir: '出',
    wire: 75,
    note: '喇叭控制'
  },
  {
    code: 'SPK',
    standard: '客车顶棚',
    aliases: ['SPEAKER', '扬声器'],
    desc: '扬声器',
    kind: '信号',
    dir: '出',
    wire: 50,
    remark: '双绞',
    note: '音频输出，和回线成对双绞'
  },
  {
    code: 'MIC',
    standard: '客车顶棚',
    aliases: ['麦克', '话筒'],
    desc: '麦克风',
    kind: '信号',
    dir: '入',
    wire: 50,
    remark: '屏蔽',
    note: '话筒输入，屏蔽层单端接地'
  },
  {
    code: 'USB',
    standard: '客车顶棚',
    aliases: ['USB5V'],
    desc: 'USB 电源',
    kind: '电源',
    dir: '出',
    wire: 75,
    note: '5 V 供电，注意压降'
  },
  {
    code: 'FAN',
    standard: '客车顶棚',
    aliases: ['风扇', '风机'],
    desc: '风机',
    kind: '电源',
    dir: '出',
    wire: 150,
    note: '顶棚风机 / 空调风机'
  },
  {
    code: 'WIPER',
    standard: '客车顶棚',
    aliases: ['雨刮'],
    desc: '雨刮',
    kind: '信号',
    dir: '出',
    wire: 75,
    note: '雨刮控制（电源那一路用 DIN 的 `53`）'
  },
  {
    code: 'DEFOG',
    standard: '客车顶棚',
    aliases: ['除霜', '加热'],
    desc: '除霜',
    kind: '电源',
    dir: '出',
    wire: 150,
    note: '风窗 / 后视镜除霜加热'
  },
  {
    code: 'TAIL',
    standard: '客车顶棚',
    aliases: ['尾灯', '示宽'],
    desc: '尾灯',
    kind: '信号',
    dir: '出',
    wire: 75,
    note: '尾灯那一路（DIN 的 `58` 是示宽总路）'
  },
  {
    code: 'TURN-L',
    standard: '客车顶棚',
    aliases: ['左转', '左转向'],
    desc: '左转向灯',
    kind: '信号',
    dir: '出',
    wire: 50,
    note: '左侧转向灯到灯的那一段'
  },
  {
    code: 'TURN-R',
    standard: '客车顶棚',
    aliases: ['右转', '右转向'],
    desc: '右转向灯',
    kind: '信号',
    dir: '出',
    wire: 50,
    note: '右侧转向灯到灯的那一段'
  },
  {
    code: 'BRAKE',
    standard: '客车顶棚',
    aliases: ['刹车', '制动'],
    desc: '制动灯',
    kind: '信号',
    dir: '出',
    wire: 50,
    note: '制动灯到灯的那一段（开关那一段用 `54`）'
  },
  {
    code: 'ACC',
    standard: '客车顶棚',
    aliases: ['ACC1', '附件'],
    desc: '附件电源',
    kind: '电源',
    dir: '入',
    wire: 75,
    note: 'ACC 档带电，熄火断电'
  },
  {
    code: 'MOTOR',
    standard: '客车顶棚',
    aliases: ['电机'],
    desc: '电机',
    kind: '电源',
    dir: '出',
    wire: 150,
    note: '顶棚执行电机（遮阳帘 / 通风窗）'
  },
  {
    code: 'SENSOR',
    standard: '客车顶棚',
    aliases: ['传感'],
    desc: '传感器',
    kind: '信号',
    dir: '入',
    wire: 50,
    note: '传感器供电或信号，具体对象写进描述'
  },
  {
    code: 'SW',
    standard: '客车顶棚',
    aliases: ['开关'],
    desc: '开关',
    kind: '信号',
    dir: '入',
    wire: 50,
    note: '开关量输入'
  },
  {
    code: 'SPD',
    standard: '客车顶棚',
    aliases: ['车速'],
    desc: '车速信号',
    kind: '信号',
    dir: '入',
    wire: 50,
    note: '车速脉冲（DIN 的 `W` 是同一件事，写法不同）'
  },
  {
    code: 'ILL',
    standard: '客车顶棚',
    aliases: ['背光', '照明'],
    desc: '背光',
    kind: '信号',
    dir: '出',
    wire: 35,
    note: '仪表 / 开关背光'
  },
  {
    code: 'BUZZ',
    standard: '客车顶棚',
    aliases: ['蜂鸣器'],
    desc: '蜂鸣',
    kind: '信号',
    dir: '出',
    wire: 35,
    note: '蜂鸣提示'
  }
]

/**
 * 归一化：**只用于比对，不用于存储**。
 *
 * `CAN-H` / `CAN_H` / `CANH` / `can_h` 归一后是同一个键，`KL30` / `KL.30` / `30`
 * 也是 —— 否则同一个网络在 DRC 里会被当成两个，报一条假的「断成两段」。
 *
 * 去掉的只是**书写差异**（空格、点、横线、下划线、斜线），`+` / `-` 结尾要留着：
 * `ETH_TX+` 和 `ETH_TX-` 是两根线。
 *
 * `KL` 前缀只在其后跟数字时去掉（`KL30` → `30`），因为 `K_LINE` 归一后是
 * `KLINE`，前两个字母恰好也是 KL —— 一律去前缀会把它削成 `INE`。
 */
export function normSignal(text: string): string {
  return (text ?? '')
    .trim()
    .toUpperCase()
    .replace(/[\s._\-/]+/g, '')
    .replace(/^KL(?=\d)/, '')
}

/** 命中的结果：哪条规则、靠什么命中的、命中的那个写法本身。 */
export interface SignalMatch {
  rule: SignalRule
  /** `code` = 正名命中；`alias` = 别名命中（用户写的是 `B+`，规则是 `30`）。 */
  how: 'code' | 'alias'
  /** 命中的那个字符串（别名命中时就是那个别名）。 */
  hit: string
}

/**
 * 拿信号名去规则表里认一个代号。
 *
 * `rules` 传进来时**自定义要排在前面** —— 先命中先返回，自定义就能压过内置，
 * 不用再写一层优先级判断。同一条内置代号被自定义重写时，靠的也是这个顺序。
 */
export function matchSignal(
  signal: string,
  rules: SignalRule[] = BUILTIN_RULES
): SignalMatch | null {
  const key = normSignal(signal)
  if (!key) return null
  for (const rule of rules) {
    if (normSignal(rule.code) === key) return { rule, how: 'code', hit: rule.code }
  }
  for (const rule of rules) {
    for (const alias of rule.aliases) {
      if (normSignal(alias) === key) return { rule, how: 'alias', hit: alias }
    }
  }
  return null
}

/**
 * 端子匹配策略：
 * - `exact-then-prefix`：先全匹配；认不出时再按「代号前缀 + 纯数字流水号」认。
 * - `exact-only`：只认完整代号，不做前缀兜底。
 */
export type SignalMatchMode = 'exact-then-prefix' | 'exact-only'

/** 端子代号匹配结果（比 [`SignalMatch`] 多带全匹配 / 前缀匹配的信息）。 */
export interface SignalLooseMatch extends SignalMatch {
  mode: 'full' | 'prefix'
  /** 命中的前缀（全匹配时就是完整代号）。 */
  prefix: string
  /** 前缀后面的流水号；全匹配为空串。 */
  serial: string
}

/**
 * 端子代号匹配：**全匹配优先，前缀 + 流水号兜底**。
 *
 * 图纸上的端子号常带流水号（图里写 `12345`，代号册里只有 `12`）：
 * 1. 先走 [`matchSignal`] 做归一后的全匹配（正名优先、别名其次）；
 * 2. 没全匹配时，拿代号 / 别名的归一值去比，要求：
 *    - 归一后的代号至少 2 个字符（避免 `L` / `R` 这种单字母把 `L123` 抢走）；
 *    - 图纸文本必须以该代号开头；
 *    - 余下部分必须**全是数字**（流水号）；
 *    - 多个命中取最长前缀（`12` 比 `1` 更具体），同长时正名优先于别名。
 *
 * 前缀只在比对时用，不改写图纸原文。返回的 `prefix` / `serial` 留给界面显示
 * 「按前几位匹配」的依据。
 */
export function matchSignalLoose(
  signal: string,
  rules: SignalRule[] = BUILTIN_RULES,
  mode: SignalMatchMode = 'exact-then-prefix'
): SignalLooseMatch | null {
  const exact = matchSignal(signal, rules)
  if (exact) {
    return { ...exact, mode: 'full', prefix: exact.hit, serial: '' }
  }
  if (mode === 'exact-only') return null
  const key = normSignal(signal)
  if (!key) return null

  let best: (SignalLooseMatch & { keyLen: number; ruleIdx: number; rank: number }) | null = null
  for (let ruleIdx = 0; ruleIdx < rules.length; ruleIdx += 1) {
    const rule = rules[ruleIdx]
    const candidates: { text: string; how: 'code' | 'alias'; rank: number }[] = [
      { text: rule.code, how: 'code', rank: 0 },
      ...rule.aliases.map((alias) => ({ text: alias, how: 'alias' as const, rank: 1 }))
    ]
    for (const cand of candidates) {
      const ck = normSignal(cand.text)
      if (ck.length < 2 || ck.length >= key.length) continue
      if (!key.startsWith(ck)) continue
      const serial = key.slice(ck.length)
      if (!/^\d+$/.test(serial)) continue
      const hit: SignalLooseMatch = {
        rule,
        how: cand.how,
        hit: cand.text,
        mode: 'prefix',
        prefix: cand.text,
        serial
      }
      if (best === null) {
        best = { ...hit, keyLen: ck.length, ruleIdx, rank: cand.rank }
        continue
      }
      const better =
        ck.length > best.keyLen ||
        (ck.length === best.keyLen && cand.rank < best.rank) ||
        (ck.length === best.keyLen && cand.rank === best.rank && ruleIdx < best.ruleIdx)
      if (better) {
        best = { ...hit, keyLen: ck.length, ruleIdx, rank: cand.rank }
      }
    }
  }
  if (!best) return null
  return {
    rule: best.rule,
    how: best.how,
    hit: best.hit,
    mode: 'prefix',
    prefix: best.prefix,
    serial: best.serial
  }
}

/**
 * 把规则套到一个孔上：**只填空位**，返回实际写了哪几列（给界面提示用）。
 *
 * 描述单独一条规矩：空着、或上一版就是规则填的（`描述来源 = 规则`）才刷新；
 * 标着「手动」的一律不动 —— 谁手写过一句，系统就再也不碰它。
 */
export function applyRule(pin: PinRow, rule: SignalRule): string[] {
  const touched: string[] = []

  // 字段读法一律容错：孔位是从 JSON 文件起来的，老数据 / 手改过的可能缺键，
  // 一个 `.trim()` 打在 undefined 上就会把整张表带崩（真发生过）。
  if (!(pin.code ?? '').trim()) {
    pin.code = rule.code
    touched.push('代号')
  }

  const descIsFree = !(pin.desc ?? '').trim() || pin.descSrc === '规则'
  if (descIsFree && pin.desc !== rule.desc) {
    pin.desc = rule.desc
    pin.descSrc = '规则'
    touched.push('功能描述')
  }

  if (!(pin.kind ?? '').trim() && rule.kind) {
    pin.kind = rule.kind
    touched.push('类型')
  }
  if (!(pin.dir ?? '').trim() && rule.dir) {
    pin.dir = rule.dir
    touched.push('方向')
  }
  if ((pin.wire ?? null) === null && rule.wire !== undefined && rule.wire !== null) {
    pin.wire = rule.wire
    touched.push('线径')
  }
  if ((pin.currentMa ?? null) === null && rule.amp !== undefined && rule.amp !== null) {
    pin.currentMa = rule.amp
    touched.push('额定电流')
  }
  if (!(pin.remark ?? '').trim() && rule.remark) {
    pin.remark = rule.remark
    touched.push('备注')
  }

  return touched
}

/** 一个候选描述：这句话、本束里用过几次、是哪个孔先写的。 */
export interface DescCandidate {
  desc: string
  count: number
  /** 记着来源（`CN07-2`），点选时能说清「照哪一处抄的」。 */
  from: string
}

/**
 * 同一个代号在本束里已经用过的描述，按出现次数排序 —— 「沿用」就靠它。
 *
 * 这是这个功能真正的省力点：`B+` 在 32 个孔上，描述本来就该是同一句
 * 「常电电源」，以前靠人复制粘贴 32 遍，现在点一下。
 */
export function descCandidates(
  pins: PinRow[],
  code: string,
  labelOf: (pin: PinRow) => string = (pin) => pin.no
): DescCandidate[] {
  const key = normSignal(code)
  if (!key) return []
  const seen = new Map<string, DescCandidate>()
  for (const pin of pins) {
    const same = normSignal(pin.code) === key || normSignal(pin.signal) === key
    if (!same) continue
    const desc = (pin.desc ?? '').trim()
    if (!desc) continue
    const hit = seen.get(desc)
    if (hit) {
      hit.count += 1
    } else {
      seen.set(desc, { desc, count: 1, from: labelOf(pin) })
    }
  }
  return [...seen.values()].sort((a, b) => b.count - a.count)
}

/** 一组「同一个网络、写法不一样」的信号名。 */
export interface ConfusableGroup {
  key: string
  variants: { signal: string; count: number }[]
}

/**
 * 找出**疑似同义不同写**：归一后相同、原文不同。
 *
 * 这类才是真问题 —— `CAN-H` 和 `CAN_H` 并存时，DRC 会把一个网络认成两个，
 * 报出一条「信号断成 2 段」，人去看图却找不到断点。归一只在比对时生效之后，
 * 这类报警会消失，但**写法不一致本身仍要提示**（图纸要交付，两种写法审图会挑）。
 */
export function confusableGroups(signals: string[]): ConfusableGroup[] {
  const byKey = new Map<string, Map<string, number>>()
  for (const signal of signals) {
    const text = (signal ?? '').trim()
    const key = normSignal(text)
    if (!key) continue
    const inner = byKey.get(key) ?? new Map<string, number>()
    inner.set(text, (inner.get(text) ?? 0) + 1)
    byKey.set(key, inner)
  }
  const out: ConfusableGroup[] = []
  for (const [key, inner] of byKey) {
    if (inner.size <= 1) continue
    out.push({
      key,
      variants: [...inner.entries()]
        .map(([signal, count]) => ({ signal, count }))
        .sort((a, b) => a.signal.localeCompare(b.signal))
    })
  }
  return out.sort((a, b) => a.key.localeCompare(b.key))
}

/** 一个代号在本束里的分布：用了几处、都在哪。 */
export interface SignalUsage {
  key: string
  /** 显示用的那个写法（取第一次出现的原文）。 */
  signal: string
  count: number
  /** `CN01-1` 这种位置标签，最多留 12 个（悬停里列得下）。 */
  places: string[]
}

/**
 * 统计每个代号在本束里的分布。
 *
 * **不做对错判断**：同一代号跨 31 台接插件是线束的常态（一个网络要穿过每一台），
 * 这个数字只用来「沿用措辞」和「发现同台重复」。
 */
export function signalUsageOf(
  pinSets: PinSetRow[],
  codeOf: (connectorId: string) => string
): Map<string, SignalUsage> {
  const out = new Map<string, SignalUsage>()
  for (const set of pinSets) {
    const connectorCode = codeOf(set.connector) || set.connector
    for (const [config, pins] of Object.entries(set.configs)) {
      if (config !== '标准') continue
      for (const pin of pins) {
        const key = normSignal(pin.code) || normSignal(pin.signal)
        if (!key) continue
        const hit = out.get(key)
        const place = `${connectorCode}-${pin.no}`
        if (hit) {
          hit.count += 1
          if (hit.places.length < 12) hit.places.push(place)
        } else {
          out.set(key, { key, signal: pin.signal.trim() || pin.code, count: 1, places: [place] })
        }
      }
    }
  }
  return out
}

/** 下拉里的一项：`B+ · 常电电源 · 已用 32`。 */
export interface SignalOption {
  value: string
  label: string
}

/**
 * 信号名下拉的选项：内置规则 + 本束已有的写法，规则在前。
 *
 * 同一个代号有多种写法时**都列出来**（`B+` 和 `KL30` 各占一行）——
 * 选哪一个由人定，这里不替人挑：「统一写法」是个要负责任的改名动作。
 *
 * 选项里**不带次数**（早先写过 `· 已用 32`，那样每行都长一截、还盖住了代号本身）。
 * 次数只出现在信号名格的 `×32` 角标上，那是它的正经位置。
 */
export function signalOptions(
  used: SignalUsage[],
  rules: SignalRule[] = BUILTIN_RULES
): { label: string; options: SignalOption[] }[] {
  const groups: { label: string; options: SignalOption[] }[] = []
  const known = new Set<string>()

  // 分组顺序：先按 `RULE_STANDARDS` 排（内置那几组的固定先后），再按规则里
  // 出现的新分组补在后面 —— 用户导入自家代号表后分组名是他自己的（`YX`），
  // 只认写死的那四个会让整册下拉变成空的。
  const order: string[] = [...RULE_STANDARDS]
  for (const rule of rules) {
    if (!order.includes(rule.standard)) order.push(rule.standard)
  }

  for (const standard of order) {
    const options: SignalOption[] = []
    for (const rule of rules) {
      if (rule.standard !== standard) continue
      options.push({ value: rule.code, label: `${rule.code} · ${rule.desc}` })
      known.add(normSignal(rule.code))
    }
    if (options.length) groups.push({ label: standard, options })
  }

  const rest: SignalOption[] = []
  for (const item of used) {
    if (known.has(item.key)) continue
    rest.push({ value: item.signal, label: item.signal })
  }
  if (rest.length) groups.push({ label: '本束已用', options: rest })

  return groups
}