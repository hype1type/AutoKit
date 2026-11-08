<!--
  零件名旁边的「产品」按钮：点开看这个编号在标准件目录里挂的图。

  两个约定：
  * **不占空间**：`text` + 小号，和文件名同一行，不额外撑高（用户明确要求）；
  * 图按**编号归属**，不按零件：`Q11000.CATPart` 的图挂在品种 `Q110` 下，
    归一规则在后端（与校核文件同一个 `key_of`），前端不重复推导。

  为什么单独一个文件：`KbField.vue` 已贴着「组件 ≤ 600 行」的上限（AGENTS §1.2）。
-->
<script setup lang="ts">
import { ref } from 'vue'
import { Picture } from '@element-plus/icons-vue'

import { partImages } from '../../api/image'
import PreviewDialog from '../catalog/PreviewDialog.vue'
import { toast, toastError } from '../../ui/feedback'

const props = defineProps<{
  /** 零件编号（`Q11000`）；落到哪个目录由后端归一。 */
  code: string
}>()

const busy = ref(false)
const open = ref(false)
const paths = ref<string[]>([])

/** 取图 → 有就开大图；一张都没有就明说，别开了个空框让人以为坏了。 */
async function show() {
  const code = props.code.trim()
  if (!code || busy.value) return
  busy.value = true
  try {
    const bundle = await partImages(code)
    const found = bundle.slots
      .map((slot) => slot.path)
      .filter((path): path is string => Boolean(path))
    if (found.length === 0) {
      toast(`编号 ${bundle.code || code} 在标准件目录里还没挂图`, 'error')
      return
    }
    paths.value = found
    open.value = true
  } catch (err) {
    toastError(err, '读取产品图失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <el-button
    v-if="code"
    size="small"
    text
    class="product"
    :icon="Picture"
    :loading="busy"
    title="看这个编号在标准件目录里挂的图（大图）"
    @click.stop="show"
  >
    产品
  </el-button>

  <!-- 和标准件目录同一个大图框：Esc 关、左右换图、滚轮缩放都是现成的 -->
  <PreviewDialog v-model="open" :paths="paths" :title="`产品图 · ${code}`" />
</template>

<style scoped>
.product {
  flex: none;
  padding: 0 6px;
  font-size: 12px;
}
</style>
