<script setup lang="ts">
/** F1 快捷键帮助（旧版 help_open 面板）。 */
import { computed } from 'vue'

import { useAppStore } from '../stores/app'
import { isAndroidClient } from '../ui/platform'

const app = useAppStore()
const props = defineProps<{ modelValue: boolean }>()
const emit = defineEmits<{ (e: 'update:modelValue', value: boolean): void }>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

interface Row {
  keys: string
  what: string
}

const ALL_GROUPS: { title: string; rows: Row[] }[] = [
  {
    title: '外壳（任何页面都有效）',
    rows: [
      { keys: 'Ctrl + T', what: '窗口置顶 / 取消置顶' },
      { keys: 'Ctrl + ,', what: '打开设置面板' },
      { keys: 'Ctrl + Shift + F', what: '跨库搜索（标准件 / 接插件库 / 线束 / 数据页）' },
      { keys: 'Ctrl + \\', what: '侧栏三档：展开 → 图标 → 全隐藏（隐藏后鼠标压左边缘可叫回来）' },
      { keys: 'Ctrl + B', what: '收起 / 展开当前页左侧的目录（线束 / 接插件物料 / 图纸）' },
      { keys: 'F1', what: '打开 / 关闭这个帮助' },
      { keys: 'Esc', what: '关闭当前弹层（逐层关，最上面那层先关）' }
    ]
  },
  {
    title: '搜索语法（所有搜索框都一样）',
    rows: [
      { keys: '空格', what: '且：两个词都出现才算命中（Q1 螺柱）' },
      { keys: '中文逗号 ，', what: '或：任意一组命中就算（Q120，Q121）' },
      { keys: '混着用', what: '（Q1 且螺柱）或（Q2 且螺钉）→ Q1 螺柱，Q2 螺钉' }
    ]
  },
  {
    title: '标准件解析',
    rows: [
      { keys: 'Ctrl + Enter', what: '解析输入栏里的编号' },
      { keys: 'Ctrl + S / Ctrl + Shift + S', what: '导出 TXT / 导出 CSV' },
      { keys: 'Ctrl + A', what: '无输入焦点时：把本批全部标记为已录入' },
      { keys: 'Ctrl + Z', what: '无输入焦点时：撤销上一次标记' },
      { keys: 'Ctrl + I', what: '收起 / 展开输入栏' }
    ]
  },
  {
    title: '标准件目录',
    rows: [
      { keys: '↑ / ↓', what: '在目录列表里挪一格（搜索框里也能用：输完直接按 ↓ 挑）' },
      { keys: 'Ctrl + F', what: '跳到目录搜索框' },
      { keys: 'Ctrl + V', what: '无输入焦点时：把剪贴板里的图片贴到当前槽位' },
      { keys: 'Ctrl + Z', what: '无输入焦点时：撤销最近一次图片操作（挂图 / 裁剪 / 摘图）' },
      { keys: '双击图片', what: '看大图（独立窗口，Esc 关，← → 换同一条的其它图）' },
      { keys: '大图里单击', what: '钉住十字参考条（再单击松开）：对位、量尺寸用，缩放平移后仍压在原处' },
      { keys: '右键编号行', what: '并组 / 拆组 / 恢复自动分组 / 编辑条目' }
    ]
  },
  {
    title: '数据页 / 模板',
    rows: [
      { keys: 'Ctrl + S', what: '保存当前条目 / 保存模板' },
      { keys: '右键条目', what: '编辑 / 删除 / 导出这一条' },
      { keys: '双击表格单元格', what: '编辑单元格内容，回车提交' }
    ]
  }
]

/**
 * Android 平板的触摸操作说明。
 *
 * 桌面那份是 Ctrl 组合键 + 鼠标右键，平板上用不了；这里只写手指能做的动作，
 * 和实际行为的对应关系：
 * - 长按 = 右键（`ui/touch.ts` 合成了 contextmenu）；
 * - 双指 = 滚轮（各画布接了 `usePinchZoom`）。
 */
const ANDROID_GROUPS: { title: string; rows: Row[] }[] = [
  {
    title: '外壳',
    rows: [
      { keys: '底部「帮助」', what: '打开 / 关闭这个说明' },
      { keys: '侧栏底部图标', what: '侧栏三档：展开 → 图标 → 全隐藏（全隐藏后点左侧「侧栏」把手找回）' },
      { keys: '设置', what: '侧栏底部的齿轮：外观、字号、数据根目录、关于' }
    ]
  },
  {
    title: '搜索语法（所有搜索框都一样）',
    rows: [
      { keys: '空格', what: '且：两个词都出现才算命中（Q1 螺柱）' },
      { keys: '中文逗号 ，', what: '或：任意一组命中就算（Q120，Q121）' },
      { keys: '混着用', what: '（Q1 且螺柱）或（Q2 且螺钉）→ Q1 螺柱，Q2 螺钉' }
    ]
  },
  {
    title: '画布（原理图 / 线束图 / 走向图）',
    rows: [
      { keys: '单指拖空白处', what: '平移画布' },
      { keys: '双指捏合', what: '缩放画布（以两指中点为锚点）' },
      { keys: '双指同向移动', what: '平移画布' },
      { keys: '长按节点 / 空白处 / 连线', what: '弹出菜单：锁定、居中、复制编号、新建、适应窗口等' },
      { keys: '点选 + 拖动节点', what: '选中节点；未锁定的节点可拖到新位置，松手吸附' },
      { keys: '工具栏按钮', what: '放大 / 缩小 / 适应窗口 / 保存版面' }
    ]
  },
  {
    title: '标准件目录',
    rows: [
      { keys: '点一行', what: '选中这个编号，右栏看详情' },
      { keys: '长按编号行', what: '并组 / 拆组 / 恢复自动分组 / 编辑条目' },
      { keys: '双指捏合图片', what: '缩放图片（单指拖动平移）' }
    ]
  },
  {
    title: '标准件解析',
    rows: [
      { keys: '解析按钮', what: '解析输入栏里的编号' },
      { keys: '导入', what: '从文本批量导入编号' },
      { keys: '输出 / 导出', what: '选择输出字段或导出结果' }
    ]
  }
]

/** 桌面专属快捷键在 Android 上不展示（与各页面实际隐藏的入口保持一致）。 */
const GROUPS = computed(() => {
  if (isAndroidClient() || !app.capabilities.desktopWindow) return ANDROID_GROUPS
  const caps = app.capabilities
  const drop = new Set<string>()
  if (!caps.desktopWindow) drop.add('Ctrl + T')
  if (!caps.clipboardImage) drop.add('Ctrl + V')
  return ALL_GROUPS.filter((group) => caps.dataTools || group.title !== '数据页 / 模板')
    .map((group) => ({
      ...group,
      rows: group.rows.filter((row) => {
        if (drop.has(row.keys)) return false
        if (!caps.multiWindow && row.keys === '双击图片') return false
        return true
      })
    }))
    .filter((group) => group.rows.length > 0)
})

const footHint = computed(() =>
  isAndroidClient() || !app.capabilities.desktopWindow
    ? `触摸操作说明（外接键盘时桌面快捷键同样可用）· 当前页面：${app.activeTool}`
    : `这些键位与旧版 gpui 一致；你正在用的页面：${app.activeTool}`
)
</script>

<template>
  <el-dialog
    v-model="visible"
    title="快捷键与操作"
    width="620px"
    align-center
    append-to-body
    class="help-dialog"
  >
    <div class="groups scroll">
      <section v-for="group in GROUPS" :key="group.title">
        <h4>{{ group.title }}</h4>
        <div v-for="row in group.rows" :key="row.keys" class="row">
          <kbd>{{ row.keys }}</kbd>
          <span class="what">{{ row.what }}</span>
        </div>
      </section>
    </div>
    <template #footer>
      <div class="foot">
        <span class="hint">{{ footHint }}</span>
        <el-button @click="visible = false">关闭</el-button>
      </div>
    </template>
  </el-dialog>
</template>

<style scoped>
.groups {
  max-height: 60vh;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

h4 {
  margin: 0 0 var(--space-2);
  font-size: var(--font-size-sm);
  color: var(--muted);
  border-bottom: 1px solid var(--border);
  padding-bottom: var(--space-1);
}

.row {
  display: flex;
  align-items: baseline;
  gap: var(--space-4);
  padding: 3px 0;
  font-size: var(--font-size-md);
}

kbd {
  flex: none;
  min-width: 170px;
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  padding: 2px 6px;
  border: 1px solid var(--border);
  border-bottom-width: 2px;
  border-radius: var(--radius-micro);
  background: var(--sheet-bg);
  color: var(--accent-deep);
}

.what {
  color: var(--text);
}

.foot {
  display: flex;
  align-items: center;
  gap: var(--space-4);
}

.feat {
  flex: 1;
}
</style>
