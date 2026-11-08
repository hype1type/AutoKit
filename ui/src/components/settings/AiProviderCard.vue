<script setup lang="ts">
/**
 * 一条 AI 供应商（设置 → AI 识别里的一张卡）。
 *
 * 拆出来不是为了行数，是为了**不让父级在 `v-for` 里同时维护五个 `v-model`**：
 * 卡片只认一个 `provider` 对象，改动一律 `emit('patch', { 字段 })` 交回父级改，
 * 这样「哪一条被改了」永远由父级的列表位置决定，不会出现两条卡片抢同一个字段。
 */
import { Delete } from '@element-plus/icons-vue'

import type { AiProviderView } from '../../api/checksAi'
import { keyPlaceholder, providerTag } from '../../ui/aiConfig'

const props = defineProps<{
  provider: AiProviderView
  /** 是不是当前生效的那条 */
  active: boolean
}>()

const emit = defineEmits<{
  (e: 'activate'): void
  (e: 'remove'): void
  (e: 'patch', patch: Partial<AiProviderView>): void
}>()

const tag = () => providerTag(props.provider)
</script>

<template>
  <div class="provider">
    <div class="line">
      <el-radio :model-value="active" :value="true" size="small" @change="emit('activate')">
        用这个
      </el-radio>
      <el-input
        :model-value="provider.name"
        size="small"
        placeholder="名称（随便起）"
        class="name"
        @update:model-value="(value: string) => emit('patch', { name: value })"
      />
      <el-tag :type="tag().type" size="small" effect="plain">{{ tag().text }}</el-tag>
      <span class="fill" />
      <el-button size="small" text type="danger" :icon="Delete" @click="emit('remove')">
        删除
      </el-button>
    </div>

    <div class="line">
      <el-input
        :model-value="provider.base_url"
        size="small"
        placeholder="接口地址：https://api.example.com/v1"
        @update:model-value="(value: string) => emit('patch', { base_url: value })"
      >
        <template #prepend>地址</template>
      </el-input>
      <el-input
        :model-value="provider.model"
        size="small"
        placeholder="模型名：qwen-vl-max"
        class="model"
        @update:model-value="(value: string) => emit('patch', { model: value })"
      >
        <template #prepend>模型</template>
      </el-input>
    </div>

    <div class="line">
      <el-input
        :model-value="provider.api_key"
        size="small"
        type="password"
        show-password
        :placeholder="keyPlaceholder(provider)"
        @update:model-value="(value: string) => emit('patch', { api_key: value })"
      >
        <template #prepend>密钥</template>
      </el-input>
      <el-input
        :model-value="provider.note"
        size="small"
        placeholder="备注（可选）"
        class="model"
        @update:model-value="(value: string) => emit('patch', { note: value })"
      />
    </div>
  </div>
</template>

<style scoped>
.provider {
  padding: 10px 0;
}

.provider + .provider {
  border-top: 1px solid var(--border);
}

.line {
  display: flex;
  align-items: center;
  gap: 8px;
}

.line + .line {
  margin-top: 6px;
}

.name {
  width: 180px;
}

.model {
  max-width: 320px;
}

.fill {
  flex: 1;
}
</style>
