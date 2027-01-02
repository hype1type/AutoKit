/**
 * 电气校验（ERC）规则的统一索引：规则 ID、中文名与修复提示。
 *
 * 规则判定本身仍在 `harnessCheck.ts`；这里只补「给人看」的元信息，保证问题中心、
 * 线束图检查器以后展示同一套编号与修复建议，不再各自猜一条。
 */
import type { CheckRule } from './harnessCheck'

export interface CheckRuleMeta {
  /** 稳定规则编号，界面与导出都按它引用。 */
  id: string
  label: string
  /** 修复提示（能直接照着改的一句话）。 */
  fix: string
}

export const CHECK_RULE_META: Record<CheckRule, CheckRuleMeta> = {
  'pin-missing': {
    id: 'ERC-PIN-01',
    label: '孔位缺失',
    fix: '补齐孔位表，或把导线端点改到存在的接插件 / 孔号上'
  },
  'wire-orphan': {
    id: 'ERC-WIRE-01',
    label: '导线端点悬空',
    fix: '在导线表给这根线补齐两端落点（孔、并接点、搭铁点、器件端口或保险丝端子）'
  },
  'wire-gauge-mismatch': {
    id: 'ERC-WIRE-02',
    label: '线径与载流不匹配',
    fix: '按载流量表调大导线线径，或降低负载 / 调整孔位与保险丝额定'
  },
  'wire-self-loop': {
    id: 'ERC-WIRE-03',
    label: '导线自环',
    fix: '把导线两端改接到不同孔位或不同节点，不要接回自身'
  },
  'wire-no-dup': {
    id: 'ERC-WIRE-04',
    label: '线号重复',
    fix: '给重复导线改唯一线号；线号留空保存时后端会自动发号'
  },
  'wire-length-missing': {
    id: 'ERC-WIRE-05',
    label: '导线缺长度 / 来源',
    fix: '在导线表补长度与长度来源，或按走向树重算后采用建议长度'
  },
  'pin-signal-empty': {
    id: 'ERC-PIN-02',
    label: '已用孔缺信号名',
    fix: '给已用孔填写信号名；没有用途就改为空置或预留'
  },
  'fuse-side': {
    id: 'ERC-FUSE-01',
    label: '保险丝侧别接反',
    fix: '电源孔只接保险丝下游 OUT，上游 IN 留给供电侧'
  },
  'pin-reserved': {
    id: 'ERC-PIN-03',
    label: '预留孔被接线',
    fix: '断开预留孔上的导线，或按实际用途改为已用 / 空置'
  },
  'pin-unwired': {
    id: 'ERC-PIN-04',
    label: '已用孔未接线',
    fix: '给已用孔补接导线，或按实际状态改为空置 / 预留'
  },
  'pin-duplicate': {
    id: 'ERC-PIN-05',
    label: '孔位重复定义',
    fix: '同一接插件同一孔号只保留一行孔位定义'
  },
  'net-open': {
    id: 'ERC-NET-01',
    label: '网络断路',
    fix: '补齐网络另一端，或检查配对件 / 并接点 / 接地连接是否漏接'
  },
  'net-short': {
    id: 'ERC-NET-02',
    label: '不同网络短路',
    fix: '查清两个网络在哪处孔位 / 导线 / 并接点被错误连通，拆开重接'
  },
  'mate-mismatch': {
    id: 'ERC-MATE-01',
    label: '配对件不匹配',
    fix: '核对配对型号与公母，把 mate 指向正确配对的接插件'
  },
  'mate-missing': {
    id: 'ERC-MATE-02',
    label: '配对件找不到',
    fix: '填写本项目里存在的配对件编号，或清空无效的 mate'
  },
  'splice-thin': {
    id: 'ERC-SPLICE-01',
    label: '并接点线径偏细',
    fix: '给并接点改用足够载流的线径，或拆成多路 / 改单点直连'
  },
  'branch-single': {
    id: 'ERC-BRANCH-01',
    label: '分支点单下级',
    fix: '给分支点补第二条下级去向，或并入相邻节点'
  },
  'branch-dead': {
    id: 'ERC-BRANCH-02',
    label: '分支点无下级',
    fix: '删除无下级分支点，或把它挂到有效的上级分支下'
  },
  'gnd-crowded': {
    id: 'ERC-GND-01',
    label: '搭铁点超容量',
    fix: '按固定形式容量拆到第二个搭铁点，或束内并接后用一根大线径落到车身'
  },
  'gnd-unset': {
    id: 'ERC-GND-02',
    label: '接地孔未指定搭铁点',
    fix: '在孔位表给接地孔指定接地点（搭铁点 id / 编号）'
  },
  'pin-terminal-fit': {
    id: 'ERC-PIN-06',
    label: '端子压接范围不匹配',
    fix: '换用覆盖该线径的端子系列，或调整导线线径'
  },
  'pin-terminal-amp': {
    id: 'ERC-PIN-07',
    label: '端子额定电流不足',
    fix: '换额定电流更高的端子，或降低负载 / 加粗导线'
  },
  'pin-wire-amp': {
    id: 'ERC-PIN-08',
    label: '导线载流量不足',
    fix: '加粗导线线径，或降低负载电流'
  },
  'pin-fanout-amp': {
    id: 'ERC-PIN-09',
    label: '分支上游载流量不足',
    fix: '给上游导线 / 保险丝提高容量，或把负载分摊到其他支路'
  },
  'fuse-match': {
    id: 'ERC-FUSE-02',
    label: '保险丝大于导线载流',
    fix: '换小一档保险丝或加粗它保护的导线；负载余量 / 累计过载看电源分配核算的 PWR 规则'
  },
  'fuse-load-missing': {
    id: 'ERC-PWR-01',
    label: '负载电流缺失',
    fix: '在孔位表给这个保险丝下的电源孔补负载电流（mA）'
  },
  'fuse-overload': {
    id: 'ERC-PWR-02',
    label: '保险丝过载',
    fix: '按累计负载与余量换大一档保险丝，或把一部分负载分到其他保险丝'
  },
  'fuse-rating-missing': {
    id: 'ERC-PWR-03',
    label: '保险丝缺额定电流',
    fix: '在电源分配页给这条保险丝补额定电流'
  },
  'fuse-upstream-missing': {
    id: 'ERC-PWR-04',
    label: '保险丝上游未接',
    fix: '在电源分配页给这条保险丝填上游（BAT / IG / ACC 或上游保险丝编号）'
  },
  'fuse-margin-low': {
    id: 'ERC-PWR-05',
    label: '保险丝余量不足',
    fix: '按负载率口径换大一档保险丝，或降低这条支路的负载'
  },
  'feed-overload': {
    id: 'ERC-PWR-06',
    label: '馈电总通道过载',
    fix: '把负载分摊到其他馈电，或核对并提高配电盒馈电额定电流'
  },
  'power-unassigned': {
    id: 'ERC-PWR-07',
    label: '电源孔未指定保险丝',
    fix: '在孔位表给这个电源孔指定保险丝，或确认它不需要经保险丝保护'
  }
}

export function ruleIdOf(rule: CheckRule): string {
  return CHECK_RULE_META[rule]?.id ?? rule
}

export function ruleMetaOf(rule: CheckRule): CheckRuleMeta {
  return (
    CHECK_RULE_META[rule] ?? {
      id: rule,
      label: rule,
      fix: '按问题描述核对数据并修正'
    }
  )
}
