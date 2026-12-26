<script setup lang="ts">
/**
 * 线束头：一行装下「身份 + 指标 + 操作」。
 *
 * 以前这里是两行卡片（编号一行、图号一行），单它自己就占七十多像素；而这一页
 * 真正要读的是下面的表。现在压成一条**页头带**：左侧等宽字体的编号 + 名称 +
 * 图号 chip，中间四个指标（接插件 / 孔 / 导线 / 米数），右侧保存状态与按钮。
 *
 * **改都走弹窗（`HarnessDialog`）**：这几个字段天天要读、很少要改，就地编辑会让
 * 每个字段都长着输入框边框，读的时候一直在提示「你能改我」。标题本身也能点开
 * 弹窗，给「不知道点编辑」的人留一条路。
 *
 * 指标由父算好传进来：孔数是 `draft.pins` 的行数之和，米数来自物料清单
 * （**不在这里再算一遍** —— 前端算一套就会和导出、和批量导入算出不同结果）。
 */
import { ref } from 'vue'
import { Clock, Edit } from '@element-plus/icons-vue'

import type { HarnessDoc } from '../../api/harness'
import HarnessDialog from './HarnessDialog.vue'

const props = defineProps<{
  /** 打开着的线束草稿（弹窗确定后直接写进它）。 */
  doc: HarnessDoc
  /** 有未保存的改动。 */
  dirty: boolean
  /** 正在存盘。 */
  busy?: boolean
  /** 页头带上的四个指标（父算好；`meters` 空串就不显示）。 */
  stats?: { connectors: number; pins: number; wires: number; meters: string }
}>()

const emit = defineEmits<{
  save: []
  remove: []
  history: []
}>()

const showInfo = ref(false)

/** 弹窗确定：四个字段一起写回草稿（图号是整份替换，不是逐条改）。 */
function applyInfo(info: {
  code: string
  name: string
  drawings: string[]
  remark: string
}): void {
  props.doc.code = info.code
  props.doc.name = info.name
  props.doc.drawings = info.drawings
  props.doc.remark = info.remark
}
</script>

<template>
  <header class="headbelt">
    <div class="hb-id">
      <span class="code hb-code mono" title="点一下改线束信息" @click="showInfo = true">
        {{ doc.code || '新手线束' }}
      </span>
      <span
        class="name hb-name"
        :class="{ blank: !doc.name }"
        title="点一下改线束信息"
        @click="showInfo = true"
      >
        {{ doc.name || '未命名线束' }}
      </span>
      <span v-for="(sheet, index) in doc.drawings" :key="index" class="chip mono">{{ sheet }}</span>
      <span v-if="!doc.drawings.length" class="chip ghost">还没有图号</span>
    </div>

    <div v-if="stats" class="hb-stats">
      <span><b>{{ stats.connectors }}</b> 接插件</span>
      <span><b>{{ stats.pins }}</b> 孔</span>
      <span><b>{{ stats.wires }}</b> 导线</span>
      <span v-if="stats.meters"><b>{{ stats.meters }}</b> m</span>
    </div>

    <div class="hb-ops">
      <span class="savemark" :class="{ dirty }" :title="dirty ? '改动还在这一屏，没落盘' : '与磁盘一致'">
        <i />{{ dirty ? '有未保存的改动' : '已保存' }}
      </span>
      <el-button size="small" text :icon="Clock" title="整束历史版本、对比与恢复" @click="emit('history')">
        版本历史
      </el-button>
      <el-button size="small" text :icon="Edit" @click="showInfo = true">编辑</el-button>
      <el-button size="small" type="primary" :loading="busy" @click="emit('save')">保存</el-button>
      <el-button size="small" text title="整条线束进回收站（不是真删）" @click="emit('remove')">
        删除
      </el-button>
    </div>

    <HarnessDialog v-model="showInfo" :doc="doc" @save="applyInfo" />
  </header>
</template>

<style scoped>
/* 一条带子：原来这里是两行卡片，占七十多像素，而这一页要读的是表 */
.headbelt {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 9px 14px 8px;
  border-bottom: 1px solid var(--border);
}

.hb-id {
  display: flex;
  align-items: baseline;
  gap: 6px;
  min-width: 0;
}

.code {
  font-size: 15px;
  font-weight: var(--font-weight-bold);
  letter-spacing: 0.2px;
  cursor: pointer;
  white-space: nowrap;
}

.name {
  max-width: 320px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-md);
  color: var(--muted);
  cursor: pointer;
}

.name.blank {
  color: var(--hint-text);
}

/* 图号只是标注，不是控件：描边 chip，比一排实底标签安静 */
.chip {
  padding: 0 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-micro);
  background: var(--toolbar-bg);
  font-size: var(--font-size-xs);
  line-height: 17px;
  color: var(--muted);
  white-space: nowrap;
}

.chip.ghost {
  color: var(--hint-text);
  border-style: dashed;
}

.hb-stats {
  display: flex;
  gap: 14px;
  margin-left: 6px;
  padding-left: 14px;
  border-left: 1px solid var(--border);
  white-space: nowrap;
}

.hb-stats span {
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.hb-stats b {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--text);
  font-variant-numeric: tabular-nums;
}

.hb-ops {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 6px;
}

.savemark {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: var(--font-size-sm);
  color: var(--muted);
  white-space: nowrap;
}

.savemark i {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--sep-text);
  display: inline-block;
}

.savemark.dirty {
  color: var(--card-title-warn);
}

.savemark.dirty i {
  background: var(--card-warn);
}

/* Android 平板：标题、统计和操作分两行排，避免窄屏互相覆盖。 */
html.is-android .headbelt {
  flex-wrap: wrap;
  gap: 6px 10px;
  padding: 8px 10px;
}

html.is-android .hb-id {
  flex: 1 1 auto;
  max-width: 100%;
}

html.is-android .name {
  max-width: 46vw;
}

html.is-android .hb-stats {
  order: 3;
  width: 100%;
  margin-left: 0;
  padding-left: 0;
  border-left: 0;
  gap: 12px;
}

html.is-android .hb-ops {
  flex-wrap: wrap;
  gap: 4px;
}
</style>
