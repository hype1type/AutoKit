<script setup lang="ts">
/**
 * 分支点断面卡：点主干上的环后出现在右下角，展示这一点的断面账。
 * 只展示 + emit；勾「已核对」和关闭由 BoardCanvas 决定。
 */
import type { BoardBranch } from '../../ui/harnessBoard/boardModel'

defineProps<{
  picked: BoardBranch
  checked: boolean
}>()

const emit = defineEmits<{
  close: []
  toggle: []
}>()
</script>

<template>
  <div class="spot">
    <div class="spot-head">
      <b>{{ picked.name }}</b>
      <span class="chip" :class="picked.level">
        {{ picked.level === 'warn' ? '断面不对' : picked.level === 'info' ? '可合并' : '断面闭合' }}
      </span>
      <button type="button" class="x" title="关闭" @click="emit('close')">×</button>
    </div>
    <dl class="spot-body">
      <div><dt>距根</dt><dd>{{ picked.mm }} mm</dd></div>
      <div v-if="picked.diaMm !== null">
        <dt>束径</dt>
        <dd>{{ picked.diaMm.toFixed(1) }} mm <span class="em">截面算</span></dd>
      </div>
      <div><dt>进入</dt><dd>{{ picked.pass }} 根</dd></div>
      <div>
        <dt>分出</dt>
        <dd>{{ picked.own }} 根 <span class="em">{{ picked.devices.join(' / ') || '没挂设备' }}</span></dd>
      </div>
      <div><dt>继续</dt><dd>{{ picked.along }} 根</dd></div>
      <div v-if="picked.signals.length > 0">
        <dt>信号</dt>
        <dd class="em">{{ picked.signals.join(' / ') }}</dd>
      </div>
    </dl>
    <p v-if="picked.note !== ''" class="spot-note">{{ picked.note }}</p>
    <div class="spot-foot">
      <button type="button" class="btn" @click="emit('toggle')">
        {{ checked ? '取消核对' : '标为已核对' }}
      </button>
    </div>
  </div>
</template>

<style scoped src="./board-spot.css"></style>