/**
 * 线束颜色设置页的字段说明。
 *
 * 只放 label / desc 这类展示文案，颜色默认值与校验仍归 `domainColorDefaults.ts`。
 * 把字段表集中在这里，设置页模板只负责遍历画色块，不会漏掉某个新字段。
 */
import type {
  BoardColorSet,
  ChromeColorSet,
  SchematicColorSet
} from './domainColorDefaults'

export interface ColorFieldMeta<K extends string = string> {
  key: K
  label: string
  desc: string
}

export type HarnessColorTab = 'wire' | 'board' | 'chrome' | 'schematic'

export const HARNESS_COLOR_TABS: Array<{ value: HarnessColorTab; label: string; desc: string }> = [
  { value: 'wire', label: '导线颜色', desc: '导线表色点、线束图与回路图共用的导线颜色' },
  { value: 'board', label: '线束图纸', desc: '线束拓扑图的纸面、墨色与符号颜色' },
  { value: 'chrome', label: '图框标题栏', desc: '图框、标题栏与图例面板的颜色' },
  { value: 'schematic', label: '回路图', desc: '原理图 / 回路图画布与面板配色' }
]

export const BOARD_COLOR_FIELDS: Array<ColorFieldMeta<keyof BoardColorSet>> = [
  { key: 'sheet', label: '纸面', desc: '画布底色与孔内芯' },
  { key: 'ink', label: '主干 / 墨色', desc: '主干、汇总线、吊线与主要文字' },
  { key: 'houseFill', label: '护套底色', desc: '接插件护套的面色' },
  { key: 'pinEdge', label: '母头孔圈', desc: '母头孔描边；公头用次要色' },
  { key: 'muted', label: '次要文字', desc: '公头轮廓、次要标注' },
  { key: 'accent', label: '强调色', desc: '当前聚焦的分支点 / 二级环' },
  { key: 'splice', label: '并接点', desc: '并接点实心点与图例' },
  { key: 'dimText', label: '段长数字', desc: '次要但要读的尺寸文字' },
  { key: 'freePin', label: '空置孔叉', desc: '空置孔的叉号' },
  { key: 'hotFill', label: '聚焦孔底', desc: '校验提醒聚焦时的孔号底色' },
  { key: 'danger', label: '错误 / 警示', desc: '错误标记与警示文字' },
  { key: 'ok', label: '正常', desc: '已核对 / 正常状态' },
  { key: 'info', label: '未画分支', desc: '未画分支断口的虚线' },
  { key: 'haloColor', label: '同色线内芯', desc: '与纸面同色的导线内芯（浅纸白 / 深纸黑）' },
  { key: 'haloEdge', label: '同色线描边', desc: '同色线内芯的描边，保证看得见' },
  { key: 'wireUnknown', label: '未知线色', desc: '认不出的自定义线色回落值' }
]

export const CHROME_COLOR_FIELDS: Array<ColorFieldMeta<keyof ChromeColorSet>> = [
  { key: 'paper', label: '图框纸底', desc: '图框与导出图纸的底色' },
  { key: 'panel', label: '面板底色', desc: '图例与标题栏的底色' },
  { key: 'ink', label: '图框文字', desc: '标题栏、页眉与图例正文' },
  { key: 'muted', label: '次要文字', desc: '页眉副标题与图例辅助字' },
  { key: 'border', label: '边框 / 分隔线', desc: '双层边框与标题栏格线' },
  { key: 'accent', label: '强调色', desc: '版本号与图例导线' },
  { key: 'splice', label: '并接点图例', desc: '图例里的并接点符号' },
  { key: 'ground', label: '搭铁图例', desc: '图例里的搭铁点符号' },
  { key: 'info', label: '未画分支图例', desc: '图例里的未画分支断口' },
  { key: 'danger', label: '警示线', desc: '图例警示 / 错误线' },
  { key: 'ok', label: '正常符号', desc: '正常状态图例' }
]

export const SCHEMATIC_COLOR_FIELDS: Array<ColorFieldMeta<keyof SchematicColorSet>> = [
  { key: 'canvas', label: '画布底', desc: '回路图工作区背景' },
  { key: 'paper', label: '纸面', desc: '图纸导出与面板底色' },
  { key: 'panel', label: '面板', desc: '器件 / 连接器块的面' },
  { key: 'panelAlt', label: '次级面板', desc: '表头、空态等次级区域' },
  { key: 'border', label: '边框', desc: '普通边框与网格线' },
  { key: 'borderStrong', label: '强调边框', desc: '可选中 / 悬停的边框' },
  { key: 'text', label: '正文', desc: '主要文字与符号描边' },
  { key: 'muted', label: '次要文字', desc: '说明与次要标注' },
  { key: 'faint', label: '弱文字', desc: '占位、辅助信息' },
  { key: 'accent', label: '强调色', desc: '选中态与可交互元素' },
  { key: 'accentDeep', label: '深强调色', desc: '深色强调描边' },
  { key: 'accentSoft', label: '浅强调底', desc: '选中行 / 选中节点的底色' },
  { key: 'accentBorder', label: '强调边框', desc: '强调元素的轮廓' },
  { key: 'wireEdge', label: '导线描边', desc: '导线外沿，保证浅色线可见' },
  { key: 'wireFallback', label: '未知导线', desc: '认不出的线色回落值' },
  { key: 'junction', label: '并接点', desc: '并接点实心圆' },
  { key: 'warn', label: '电源 / 提醒', desc: '电源线、提醒标记' },
  { key: 'warnSoft', label: '提醒底色', desc: '提醒标签的浅底' },
  { key: 'error', label: '错误', desc: '错误标记与错误线' },
  { key: 'errorSoft', label: '错误底色', desc: '错误标签的浅底' },
  { key: 'ok', label: '接地 / 正常', desc: '接地线、正常状态' },
  { key: 'chipBg', label: '标签底', desc: '引脚 / 芯片小块底色' },
  { key: 'shadow', label: '阴影', desc: '面板与节点投影' }
]