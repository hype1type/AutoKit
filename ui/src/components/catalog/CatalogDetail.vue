<script setup lang="ts">
/**
 * 目录右栏的检查器（方案 B，268px，整列可滚动）：
 *
 *   编号名头 + 页次 / 分组标签
 *   属性竖排：采用标准 / 备注 / 挂图状态（每槽一行）/ 规格核对
 *   核对说明 / 借用来源
 *   同组成员跳转（整组用本编号）
 *   选型：加入 / 移出选型夹
 *   操作：框选裁剪 / PDF 取图 / 交换槽位 / 打开文件夹 / 刷新 / 编辑条目
 *
 * 纯展示：所有动作都 emit 给 `CatalogView`（选型夹在 `useCatalogPick`，图片动作转给
 * `SlotPanel` 暴露的方法，换选中在视图里）。
 */
import { computed } from 'vue'
import { Crop, Edit, FolderOpened, Picture, Refresh, Switch } from '@element-plus/icons-vue'

import type { CatalogDetail, CatalogRow } from '../../api/catalog'
import type { GroupContext } from '../../api/catalogGroup'

const props = withDefaults(defineProps<{
  detail: CatalogDetail | null
  /** 当前编号的同组上下文（成员跳转 / 「整组用本编号」）。 */
  group: GroupContext | null
  active: string
  slotNames: string[]
  loading: boolean
  /** 当前编号在不在选型夹里。 */
  picked: boolean
  /** Android 没有独立窗口：false 时隐藏「PDF 取图」。 */
  canPdf?: boolean
  /** Android 隐藏「框选裁剪」入口：false 时不显示裁剪按钮。 */
  canCrop?: boolean
  /** Android 没有资源管理器定位：false 时隐藏「打开文件夹」。 */
  canRevealFolder?: boolean
}>(), { canPdf: true, canCrop: true, canRevealFolder: true })

const emit = defineEmits<{
  (e: 'edit', row: CatalogRow): void
  (e: 'share'): void
  (e: 'jump', code: string): void
  (e: 'toggle-pick'): void
  (e: 'crop'): void
  (e: 'pdf'): void
  (e: 'swap'): void
  (e: 'folder'): void
  (e: 'refresh'): void
}>()

/**
 * 同组成员里「提供了数据」的那些编号（图 / 表是借的，标一下免得找错人）。
 *
 * 口径跟旧版 `catalog_group_bar` 一致：**三个槽位 + 表**各自的来源编号（含自己，
 * 因为自己也可能就是全组的数据来源），再加上组共用里显式指到的编号。
 */
const dataSources = computed(() => {
  const codes = new Set<string>()
  for (const value of Object.values(props.detail?.sources ?? {})) {
    if (value) codes.add(value)
  }
  if (props.detail?.tableSource) codes.add(props.detail.tableSource)
  for (const value of props.detail?.borrowed ?? []) codes.add(value)
  for (const value of Object.values(props.group?.shares ?? {})) {
    if (value) codes.add(value)
  }
  return codes
})

const members = computed(() => props.group?.members ?? [])
</script>

<template>
  <div class="ins-scroll">
    <div v-if="loading" class="hint pad">读取中…</div>
    <el-empty v-else-if="!detail" description="从左边的目录里挑一个编号" :image-size="70" />
    <template v-else>
      <div class="ins-h">
        <div class="ins-code-row">
          <span class="code mono">{{ detail.row.code }}</span>
          <span class="name">{{ detail.row.name }}</span>
        </div>
        <div class="tag-row">
          <span v-if="detail.row.page > 0" class="tag">页次 {{ detail.row.page }}</span>
          <!-- 分组就是「同一页」：显示页次，手动并组再单独标一个「手动分组」 -->
          <span class="tag">分组 {{ detail.row.page > 0 ? `P${detail.row.page}` : '无页次' }}</span>
          <span v-if="group?.manual" class="tag warn">手动分组</span>
        </div>
      </div>

      <div class="dl">
        <span class="k">采用标准</span>
        <span class="v selectable">{{ detail.row.standard || '—' }}</span>
        <span class="k">备注</span>
        <span class="v selectable">{{ detail.row.remark || '—' }}</span>
        <span class="k">挂图状态</span>
        <span class="v col">
          <span v-for="(slot, i) in slotNames" :key="slot" class="st-row">
            <i class="dot" :class="{ on: detail.hasFile[i] }" />{{ slot
            }}<em :class="detail.hasFile[i] ? 'ok' : 'miss'">{{
              detail.hasFile[i] ? '已挂' : '缺图'
            }}</em>
          </span>
        </span>
        <span class="k">规格核对</span>
        <span class="v">
          <span
            v-if="detail.spec"
            class="chk"
            :class="detail.spec.checkStatus === '符合' ? 'ok' : 'warn'"
            :title="detail.spec.summary || detail.spec.partKey"
          >
            {{ detail.spec.checkStatus || '—' }}
          </span>
          <span v-else class="chk muted">—</span>
        </span>
      </div>

      <div v-if="detail.spec?.checkText" class="note-line">
        规格核对说明：{{ detail.spec.checkText }}
      </div>
      <!-- 旧版信息区那行「借用来源：表/图借自 X、Y」 -->
      <div v-if="detail.borrowed.length" class="note-line">
        借用来源：表/图借自 {{ detail.borrowed.join('、') }}
      </div>

      <!-- 同组零件：只显示代号，点了跳过去（旧版 catalog_group_bar 的等价物） -->
      <div v-if="members.length > 1" class="ins-sec">
        <div class="sec-head">
          <label>同组 {{ members.length }} 个 · 点代号跳转</label>
          <span class="fill" />
          <el-button
            size="small"
            text
            title="这一组三个槽位都改用本编号的图（真借用）"
            @click="emit('share')"
          >
            整组用本编号
          </el-button>
        </div>
        <div class="chips-line">
          <button
            v-for="member in members"
            :key="member"
            type="button"
            class="member-btn mono"
            :class="{ current: member === active, data: dataSources.has(member) }"
            :title="
              member === active
                ? '当前编号'
                : `跳到 ${member}${dataSources.has(member) ? '（这一组的数据来自它）' : ''}`
            "
            @click="emit('jump', member)"
          >
            {{ member }}
          </button>
        </div>
      </div>

      <div class="ins-sec">
        <label>选型</label>
        <el-button class="pick-toggle" :class="{ picked }" :type="picked ? 'default' : 'primary'" @click="emit('toggle-pick')">
          {{ picked ? '✓ 已加入选型 · 点击移出' : '＋ 加入选型夹' }}
        </el-button>
      </div>

      <div class="ins-sec">
        <label>操作</label>
        <div class="act-grid">
          <el-button v-if="canCrop !== false" size="small" :icon="Crop" @click="emit('crop')">框选裁剪</el-button>
          <el-button v-if="canPdf !== false" size="small" :icon="Picture" @click="emit('pdf')">PDF 取图</el-button>
          <el-button size="small" :icon="Switch" @click="emit('swap')">交换槽位</el-button>
          <el-button
            v-if="canRevealFolder !== false"
            size="small"
            :icon="FolderOpened"
            @click="emit('folder')"
          >
            打开文件夹
          </el-button>
          <el-button size="small" :icon="Refresh" @click="emit('refresh')">刷新</el-button>
          <el-button size="small" :icon="Edit" @click="emit('edit', detail.row)">编辑条目</el-button>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.ins-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 12px 13px 10px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  background: var(--color-surface);
}

.pad {
  padding: 4px 0;
}

.ins-h {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.ins-code-row {
  display: flex;
  align-items: baseline;
  gap: 7px;
  flex-wrap: wrap;
  min-width: 0;
}

.ins-code-row .code {
  margin: 0;
  font-size: var(--font-size-xl);
  font-weight: var(--font-weight-bold);
  letter-spacing: 0.3px;
  color: var(--color-accent-deep);
  line-height: 1.15;
}

.ins-code-row .name {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  min-width: 0;
  word-break: break-all;
}

.tag-row {
  display: flex;
  gap: 5px;
  flex-wrap: wrap;
}

.tag {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 7px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.tag.warn {
  color: var(--color-warning);
  background: var(--color-warning-soft);
  border-color: var(--color-warning);
}

/* 属性竖排：左列标签 54px，右列值 */
.dl {
  display: grid;
  grid-template-columns: 54px minmax(0, 1fr);
  gap: 7px 8px;
  align-items: start;
  font-size: var(--font-size-sm);
}

.dl .k {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  padding-top: 1px;
  white-space: nowrap;
}

.dl .v {
  min-width: 0;
  color: var(--color-text-secondary);
  word-break: break-all;
  line-height: 1.5;
}

.dl .v.col {
  display: flex;
  flex-direction: column;
  gap: 4px;
  align-items: flex-start;
}

.selectable {
  user-select: text;
}

.st-row {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  white-space: nowrap;
}

.st-row em {
  font-style: normal;
  font-size: var(--font-size-xs);
}

.st-row em.ok {
  color: var(--color-success);
}

.st-row em.miss {
  color: var(--color-warning);
}

.dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--color-border);
  display: inline-block;
  flex: none;
}

.dot.on {
  background: var(--color-success);
}

.chk {
  font-weight: var(--font-weight-semibold);
  font-size: var(--font-size-sm);
  white-space: nowrap;
}

.chk.ok {
  color: var(--color-success);
}

.chk.warn {
  color: var(--color-warning);
}

.chk.muted {
  color: var(--color-text-faint);
  font-weight: var(--font-weight-normal);
}

.note-line {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  line-height: 1.5;
}

.ins-sec {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding-top: 10px;
  border-top: 1px solid var(--color-border-subtle);
}

.ins-sec > label,
.sec-head label {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.sec-head {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.chips-line {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

/* 同组编号按钮 */
.member-btn {
  padding: 0 7px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-sm);
  background: var(--color-surface);
  color: var(--color-text);
  font-size: var(--font-size-sm);
  line-height: 19px;
  cursor: pointer;
}

.member-btn:hover {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
}

.member-btn.current {
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
  color: var(--color-accent-deep);
  font-weight: var(--font-weight-bold);
  cursor: default;
}

/* 这一组的数据来自它：底边压一道强调色，不用再写「（数据）」那三个小字 */
.member-btn.data {
  box-shadow: inset 0 -2px 0 var(--color-spec-attention);
}

.pick-toggle {
  width: 100%;
}

.pick-toggle.picked {
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
  color: var(--color-accent-deep);
  font-weight: var(--font-weight-semibold);
}

.act-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 6px;
}

.act-grid :deep(.el-button) {
  width: 100%;
  margin: 0;
  padding: 0 6px;
  font-size: var(--font-size-sm);
}

.fill {
  flex: 1;
}
</style>