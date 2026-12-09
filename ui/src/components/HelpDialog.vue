<script setup lang="ts">
/** F1 快捷键帮助（旧版 help_open 面板）。 */
import { computed } from 'vue'

import { useAppStore } from '../stores/app'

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

const GROUPS: { title: string; rows: Row[] }[] = [
  {
    title: '外壳（任何页面都有效）',
    rows: [
      { keys: 'Ctrl + T', what: '窗口置顶 / 取消置顶' },
      { keys: 'Ctrl + ,', what: '打开设置面板' },
      { keys: 'Ctrl + Shift + F', what: '跨库搜索（标准件 / 电器库 / 线束 / 数据页）' },
      { keys: 'Ctrl + \\', what: '侧栏三档：展开 → 图标 → 全隐藏（隐藏后鼠标压左边缘可叫回来）' },
      { keys: 'Ctrl + B', what: '收起 / 展开当前页左侧的目录（线束 / 电器件 / 图纸）' },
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
        <span class="hint">这些键位与旧版 gpui 一致；你正在用的页面：{{ app.activeTool }}</span>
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
  margin: 0 0 6px;
  font-size: 12px;
  color: var(--muted);
  border-bottom: 1px solid var(--border);
  padding-bottom: 4px;
}

.row {
  display: flex;
  align-items: baseline;
  gap: 10px;
  padding: 3px 0;
  font-size: 12.5px;
}

kbd {
  flex: none;
  min-width: 170px;
  font-family: var(--font-mono);
  font-size: 11.5px;
  padding: 2px 6px;
  border: 1px solid var(--border);
  border-bottom-width: 2px;
  border-radius: 4px;
  background: var(--sheet-bg);
  color: var(--accent-deep);
}

.what {
  color: var(--text);
}

.foot {
  display: flex;
  align-items: center;
  gap: 10px;
}

.feat {
  flex: 1;
}
</style>
