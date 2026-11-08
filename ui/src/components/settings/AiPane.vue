<script setup lang="ts">
/**
 * 设置 · AI 识别。
 *
 * 一块「供应商」+ 一块「调用参数」。供应商是列表而不是固定几栏，因为**程序不绑厂商**：
 * 只要服务端说 OpenAI 兼容协议（`/chat/completions`），地址和模型名填进来就能用，
 * 内网网关也一样。`config/ai.json` 含密钥，所以它**不进整库备份**（备份常被拷给别人）。
 *
 * 这里只做编辑与展示；「能不能用」由后端 `AiConfig::active_provider` 判，前端拿 `ready`
 * 和 `message`（`ui/aiConfig.ts` 把那句话摆到界面上）。
 */
import { computed, onMounted, ref } from 'vue'
import { Check, Plus, Refresh } from '@element-plus/icons-vue'

import {
  checkAiApplyConfig,
  checkAiConfig,
  checkAiTest,
  type AiConfigView
} from '../../api/checksAi'
import { useAppStore } from '../../stores/app'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import {
  activeAfterRemove,
  activeProvider,
  blankProvider,
  configBadge
} from '../../ui/aiConfig'
import AiProviderCard from './AiProviderCard.vue'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'

const app = useAppStore()

/**
 * 空配置：读回来之前先用它顶着。
 *
 * 不用 `ref<AiConfigView | null>(null)` —— 模板里 `v-if` 不给 TS 收窄，
 * 每个 `config.max_tokens` 都要加 `!`。宁可先给一份默认值，用 `loaded` 控制显示。
 */
function emptyConfig(): AiConfigView {
  return {
    active: '',
    providers: [],
    max_tokens: 16000,
    timeout_sec: 120,
    max_px: 1600000,
    tile_overlap: 120,
    temperature: 0,
    system_as_user: false,
    use_max_completion_tokens: false,
    json_mode: true,
    ready: false,
    message: ''
  }
}

const config = ref<AiConfigView>(emptyConfig())
const loaded = ref(false)
const busy = ref(false)
const testing = ref(false)

async function reload() {
  try {
    config.value = await checkAiConfig()
    loaded.value = true
  } catch (err) {
    toastError(err, '读 AI 配置失败')
  }
}

onMounted(reload)

const tag = () => configBadge(loaded.value ? config.value : null)

/** 供应商列表单独取出来：模板里直接 `v-for` 一个 ref 的属性，vue-tsc 认不出循环变量 */
const providers = computed(() => config.value.providers)

function addProvider() {
  const provider = blankProvider(config.value.providers)
  config.value.providers.push(provider)
  // 第一条自动设为当前 —— 加完就能直接填地址，不用再点一下「用这个」
  if (!config.value.active) config.value.active = provider.id
}

async function removeProvider(id: string, name: string) {
  const ok = await confirmAction(`删掉供应商「${name || id}」？填好的密钥也会一起删。`, {
    title: '删除供应商',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  config.value = activeAfterRemove(config.value, id)
  await save()
}

async function save() {
  busy.value = true
  try {
    config.value = await checkAiApplyConfig(config.value)
    const current = activeProvider(config.value)
    app.setStatus(
      config.value.ready
        ? `AI 配置已保存，当前用「${current?.name || current?.model}」`
        : 'AI 配置已保存（还没填齐，暂时不能识别）',
      'ok'
    )
    toastOk('AI 配置已保存')
  } catch (err) {
    toastError(err, '保存 AI 配置失败')
  } finally {
    busy.value = false
  }
}

/** 测试连接：不带图，只确认地址 / 密钥 / 模型名能通（发的是一句「你好」）。 */
async function testConnection() {
  testing.value = true
  try {
    const text = await checkAiTest()
    toastOk(text)
  } catch (err) {
    toastError(err, '测试连接失败')
  } finally {
    testing.value = false
  }
}
</script>

<template>
  <div v-if="!loaded" class="loading">读取中…</div>
  <div v-else class="pane">
    <SettingGroup
      title="供应商"
      desc="填 OpenAI 兼容协议的地址与模型名（任何支持 /chat/completions 的服务都行，含内网网关）。密钥只存在本机 config/ai.json，不进整库备份。"
    >
      <template #actions>
        <el-tag :type="tag().type" size="small" effect="plain">{{ tag().text }}</el-tag>
      </template>

      <AiProviderCard
        v-for="(item, index) in providers"
        :key="item.id"
        :provider="item"
        :active="config.active === item.id"
        @activate="config.active = item.id"
        @remove="removeProvider(item.id, item.name)"
        @patch="(patch) => Object.assign(config.providers[index], patch)"
      />

      <el-empty
        v-if="config.providers.length === 0"
        description="还没有供应商：点下面「添加供应商」，填地址 / 模型 / 密钥就能用"
        :image-size="60"
      />

      <template #foot>
        密钥只显示后 3 位；留空保存表示「不修改」。换供应商不用重启，下次识别就直接用新的。
      </template>
    </SettingGroup>

    <div class="bar">
      <el-button size="small" :icon="Plus" @click="addProvider">添加供应商</el-button>
      <el-button size="small" :icon="Check" :loading="testing" :disabled="!config.ready" @click="testConnection">
        测试连接
      </el-button>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" @click="reload">重新读取</el-button>
      <el-button size="small" type="primary" :loading="busy" @click="save">保存</el-button>
    </div>

    <SettingGroup title="调用参数" desc="一般不用改。识别不准或超时再动这里。">
      <SettingRow label="最大输出长度" desc="一次识别最多返回多少 token（列多的表要更大）">
        <el-input-number v-model="config.max_tokens" :min="1000" :max="32000" :step="1000" size="small" controls-position="right" />
      </SettingRow>
      <SettingRow label="超时（秒）" desc="长图切片多时请求会很久；超时会直接报错，不会静默重试">
        <el-input-number v-model="config.timeout_sec" :min="30" :max="600" :step="10" size="small" controls-position="right" />
      </SettingRow>
      <SettingRow
        label="单张最大像素"
        desc="宽×高超过就按高度切片（相邻片重叠一段）。常见 1200×1300 的图不用切；模型报「图片过大」就调到 1200000"
      >
        <el-input-number v-model="config.max_px" :min="400000" :max="8000000" :step="100000" size="small" controls-position="right" />
      </SettingRow>
      <SettingRow label="切片重叠（像素）" desc="防止表格行正好被切在边界上">
        <el-input-number v-model="config.tile_overlap" :min="0" :max="400" :step="20" size="small" controls-position="right" />
      </SettingRow>
      <SettingRow label="temperature" desc="要的是稳定复现，不是创意 —— 保持 0">
        <el-input-number v-model="config.temperature" :min="0" :max="1" :step="0.1" size="small" controls-position="right" />
      </SettingRow>
      <SettingRow label="system 当 user 发" desc="个别兼容网关不认 system 角色，打开后把约束塞进 user 消息">
        <el-switch v-model="config.system_as_user" size="small" />
      </SettingRow>
      <SettingRow label="用 max_completion_tokens" desc="新一点的 OpenAI 模型只认这个字段名，老网关用 max_tokens">
        <el-switch v-model="config.use_max_completion_tokens" size="small" />
      </SettingRow>
      <SettingRow
        label="要求 JSON 输出"
        desc="发 response_format=json_object。推理模型不带这一项会把预算全烧在思考上、正文是空的（「解析失败」就是这个）；服务端不认会自动去掉重发"
      >
        <el-switch v-model="config.json_mode" size="small" />
      </SettingRow>
    </SettingGroup>

    <p class="privacy">
      点「识别」时，<strong>选中的那张图会发往上面填的接口地址</strong>。
      规格图属于内部资料，请确认地址可信；用内网网关时不会有图出网。
    </p>
  </div>
</template>

<style scoped>
.pane {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.loading {
  padding: 24px;
  font-size: 12px;
  color: var(--hint-text);
}

.hint {
  font-size: 11.5px;
  color: var(--hint-text);
}

.fill {
  flex: 1;
}

.bar {
  display: flex;
  align-items: center;
  gap: 8px;
}

.privacy {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.7;
  color: var(--hint-text);
}
</style>
