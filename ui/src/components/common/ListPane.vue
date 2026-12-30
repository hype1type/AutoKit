<script setup lang="ts">
/**
 * 工具页左侧那块「目录」（线束清单 / 接插件物料 / 图纸）：可收起的一条栏。
 *
 * 三个页面的结构本来就一样 —— `section.pane > header.pane-head + 列表`，只差标题、
 * 条数和列表内容。所以抽成一处，视图把列表当默认插槽塞进来，折叠与快捷键都在这里。
 *
 * 收起后留 **26px 窄条**，不是完全消失：窄条上竖着写标题和条数，点一下回来，
 * 和 `components/pages/EntryList.vue` 的收起态是同一套办法（同一条 `Ctrl+B`），
 * 用户在数据页学过的动作在这里能直接用。
 *
 * 状态归 `stores/app.ts` 的 `paneFolded`（按 `toolId` 分开记），落 `ui_extra`：
 * 「查线束时收起」不代表「查接插件物料时也想收起」，所以不是全局一个 bool。
 *
 * 宽度：展开宽度仍由各视图的 `.list-pane` 决定（260 / 380 / grid 300），
 * 这里只在收起时用 inline style 压到 26px —— scoped 样式里父级那套特异性不好压。
 * 反查页是 grid 布局，列宽还得它在 `.panes` 上加 class 改（组件管不到父级 grid）。
 */
import { computed } from 'vue'
import { DArrowLeft, DArrowRight } from '@element-plus/icons-vue'

import { useAppStore } from '../../stores/app'
import { useHotkeys } from '../../ui/hotkeys'
import { isAndroidClient } from '../../ui/platform'

const props = withDefaults(
  defineProps<{
    /** 主键：`harness` / `connector_library` / `index`。各页各记各的折叠状态。 */
    toolId: string
    /** 标题（展开时在标题行，收起时竖排在窄条上）。 */
    title: string
    /** 条数；`undefined` 时不显示（还没加载出来就别写 0）。 */
    count?: number
    /** 标题行的补充说明（例如「6 个 · 7 个关联接插件」）；给了就替代单独的数字。 */
    note?: string
    /** 收起后的宽度。默认 26px，够放一个箭头 + 一列竖字。 */
    foldWidth?: number
    /**
     * 是否接管 `Ctrl+B`。同一页放两个目录时（线束清单 + 接插件目录），只能有一个占
     * 这条键 —— 两个都收 `Ctrl+B` 会连着把两块都收掉，看着像界面崩了。
     */
    hotkey?: boolean
    /**
     * 嵌进浮层（抽屉 / 管理面板）时用：不画目录头、不显示收起按钮，也不读
     * `paneFolded` —— 抽屉里必须是完整列表，不能因为主界面曾经收起就只剩一条窄轨。
     */
    embedded?: boolean
  }>(),
  { count: undefined, note: undefined, foldWidth: 26, hotkey: true, embedded: false }
)

const app = useAppStore()
const android = isAndroidClient()

const folded = computed(() => !props.embedded && app.paneFolded[props.toolId] === true)
/** 平板竖条要能一指按住，26px 太细，Android 至少留 44px。 */
const foldedWidth = computed(() => (android ? Math.max(props.foldWidth, 44) : props.foldWidth))
const style = computed(() =>
  folded.value ? { width: `${foldedWidth.value}px`, padding: '0', gap: '0' } : undefined
)

function toggle() {
  void app.setPaneFolded(props.toolId, !folded.value)
}

// 和数据页条目栏同一条键：Ctrl+B 收 / 展「当前页的左侧目录」
useHotkeys(() => (props.hotkey && !props.embedded ? [{ key: 'b', ctrl: true, inEditable: true, handler: toggle }] : []))
</script>

<template>
  <section class="pane list-pane" :class="{ folded, embedded }" :style="style">
    <!-- 收起态：竖排的标题 + 条数，点哪儿都能展开 -->
    <button
      v-if="folded"
      type="button"
      class="rail"
      :title="`展开${title}（Ctrl+B）`"
      @click="toggle"
    >
      <el-icon class="rail-arrow"><DArrowRight /></el-icon>
      <span class="rail-title">{{ title }}</span>
      <span v-if="count !== undefined" class="rail-count">{{ count }}</span>
    </button>

    <template v-else>
      <header v-if="!embedded" class="pane-head">
        <span class="pane-title">{{ title }}</span>
        <span v-if="note" class="note">{{ note }}</span>
        <span v-else-if="count !== undefined" class="count">{{ count }}</span>
        <span class="fill" />
        <!-- 各页自己的小按钮（刷新之类）。不传就什么都没有 -->
        <slot name="actions" />
        <button type="button" class="fold" :title="`收起${title}（Ctrl+B）`" @click="toggle">
          <el-icon><DArrowLeft /></el-icon>
        </button>
      </header>
      <slot />
    </template>
  </section>
</template>

<style scoped>
.pane-head {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-4);
  border-bottom: 1px solid var(--border);
  min-height: 32px;
}

.pane-title {
  font-weight: var(--font-weight-semibold);
  font-size: var(--font-size-md);
}

.count {
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.note {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint, var(--muted));
}

.fill {
  flex: 1;
}

.fold {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  padding: 0;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}

.fold:hover {
  background: var(--color-surface-hover);
  color: var(--text);
}

/* 收起态：一条窄边，竖排标题 */
.rail {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-3) 0;
  border: none;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}

.rail:hover {
  background: var(--color-surface-hover);
  color: var(--text);
}

.rail-arrow {
  font-size: var(--font-size-sm);
}

/* 竖着写：横排会把这个宽度占成两行 */
.rail-title {
  writing-mode: vertical-rl;
  font-size: var(--font-size-sm);
  letter-spacing: 2px;
}

.rail-count {
  writing-mode: vertical-rl;
  font-size: var(--font-size-xs);
  color: var(--hint-text, var(--muted));
}

/* ── Android 平板：展开/收起都是 44px 触控目标 ─────────────────────────── */
html.is-android .pane-head {
  min-height: 48px;
  padding: 4px 8px 4px 12px;
}

html.is-android .fold {
  width: 40px;
  height: 40px;
  font-size: var(--font-size-lg);
  background: var(--color-surface-subtle);
  color: var(--muted);
}

html.is-android .fold:active {
  background: var(--color-surface-hover);
}

html.is-android .rail {
  padding: 12px 0;
  gap: 10px;
}

html.is-android .rail-arrow {
  font-size: var(--font-size-lg);
}

html.is-android .rail-title {
  font-size: var(--font-size-md);
  letter-spacing: 3px;
}
</style>
