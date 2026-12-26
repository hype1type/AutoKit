<!--
  「匹配」下拉：这个编号用哪个参数去对规格行。

  为什么单独一个组件：`KbField.vue` 已经贴着「组件 ≤ 600 行」的上限（AGENTS §1.2），
  而这段逻辑自带一个小状态机（读回来 → 改 → 存 → 通知父级重算），拆出来更好测。

  为什么按**编号**存：同一编号下的零件属性名一致（同一张图纸的若干件），
  按零件存等于对二十个零件点二十次；换编号才需要重新指定。
-->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import { checkMatchParam, checkSetMatchParam } from '../../api/checks'
import { toastError } from '../../ui/feedback'

const props = defineProps<{
  /** 选择存在哪个编号上（`Q32005` 这种） */
  code: string
  /** 这个零件读回来的参数（下拉里就列这些名字） */
  params: Record<string, string>
}>()

const emit = defineEmits<{
  /** 改完（并且存好了）→ 父级拿它去重算这个零件 */
  changed: [param: string]
}>()

const names = computed(() => Object.keys(props.params))
const chosen = ref('')
const busy = ref(false)

/**
 * 存着某个参数、但这个零件这次没读回来（属性改名了 / 换了模板）。
 *
 * 必须给它一条 option：el-select 找不到对应 option 时显示空白，看起来像「没指定」，
 * 用户会以为自己的设置丢了 —— 显式写成「（这次没读回来）」才说得清。
 */
const missing = computed(() => chosen.value !== '' && !names.value.includes(chosen.value))

async function load() {
  if (!props.code) {
    chosen.value = ''
    return
  }
  try {
    chosen.value = await checkMatchParam(props.code)
  } catch {
    // 读不到就当「自动」，不打扰用户：这只是个辅助选择
    chosen.value = ''
  }
}

watch(() => props.code, load, { immediate: true })

async function pick(value: string) {
  if (!props.code) return
  busy.value = true
  try {
    chosen.value = await checkSetMatchParam(props.code, value)
    emit('changed', chosen.value)
  } catch (err) {
    toastError(err, '保存匹配参数失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div v-if="names.length > 0" class="match-row">
    <span class="hint">匹配</span>
    <el-select
      size="small"
      class="match"
      :model-value="chosen"
      :loading="busy"
      title="用哪个参数去对规格行（按编号记住；「自动」= 按 D / d / da 猜）"
      @change="(value: unknown) => pick(String(value ?? ''))"
    >
      <el-option label="自动（D / d / da）" value="" />
      <el-option v-if="missing" :label="`${chosen}（这次没读回来）`" :value="chosen" disabled />
      <el-option v-for="name in names" :key="name" :label="name" :value="name" />
    </el-select>
  </div>
</template>

<style scoped>
.match-row {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 2px;
}

.hint {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.match {
  width: 150px;
}
</style>
