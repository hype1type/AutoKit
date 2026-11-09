<script setup lang="ts">
/**
 * 工具栏上的「模板 X」标签。
 *
 * 点一下跳到「数据模板」并选中这一份 —— 在数据页看到字段名不对时，
 * 最想做的就是去看模板（而不是自己去菜单里找）。
 *
 * 传的是**文件名主干**（`page.模板`）不是显示名：模板页的清单、分组都按主干对，
 * 显示名和主干手工改成不一样时，按显示名找不到。后端加载页面时已按 ID
 * 把主干刷成最新的，所以模板改名后这里也不会指到旧名字。
 */
import { useAppStore } from '../../stores/app'

const props = defineProps<{
  /** 显示名（`template.名称`）。 */
  name: string
  /** 文件名主干（`page.模板`）。 */
  stem: string
}>()

const app = useAppStore()

function open() {
  if (!props.stem) return
  void app.requestNav({ tool: 'template', template: props.stem })
}
</script>

<template>
  <el-tag
    size="small"
    effect="plain"
    type="info"
    class="tpl-tag"
    title="点一下去「数据模板」看这个模板的字段"
    @click="open"
  >
    模板 {{ name }}
  </el-tag>
</template>

<style scoped>
/* 能点的标签要给手型，否则看不出可点 */
.tpl-tag {
  cursor: pointer;
}
</style>
