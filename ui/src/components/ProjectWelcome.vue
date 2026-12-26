<script setup lang="ts">
/**
 * 电气模块的空态：**还没有项目**。
 *
 * 为什么要有这一屏，而不是进去看一张空表格：电气数据是按项目分目录存的，
 * 「没有项目」意味着**还没有任何一套数据**，不是「这套数据是空的」。
 * 前者该引导去建项目，后者才是空表格 —— 两个混在一个界面里，人会以为数据丢了。
 *
 * 这一屏只做一件事：建第一个项目。已经有的项目从标题栏切（左上角那个框），
 * 这里不再列一遍 —— 空态之所以出现，本来就是「一个都没有」。
 */
import { computed, ref } from 'vue'

import { useAppStore } from '../stores/app'
import { toastError, toastOk } from '../ui/feedback'
import { joinDisplayPath, pathSepOf } from '../ui/platform'

const app = useAppStore()

const code = ref('P01')
const name = ref('')
const busy = ref(false)

/** 数据目录（让人知道东西会落到哪），后端给的是绝对路径。 */
const dataDir = computed(() => app.info?.dataDir ?? '')
/** 按当前平台的分隔符拼项目示例路径，避免 Android 上出现 `...\harness\...`。 */
const projectPath = computed(
  () => joinDisplayPath(dataDir.value, 'harness', 'p-0001') + pathSepOf(dataDir.value)
)

async function submit() {
  if (busy.value) return
  if (!code.value.trim() || !name.value.trim()) {
    toastError('代号和名称都要填：几天后认项目靠的就是这两个', '还不能建')
    return
  }
  busy.value = true
  try {
    const created = await app.createProject(code.value, name.value)
    if (created) toastOk(`已建立 ${created.code} · 现在可以建线束了`)
  } catch (err) {
    toastError(err, '新建项目失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="welcome">
    <div class="card">
      <div class="pico">项</div>
      <h2>电气模块按项目隔离，先建一个项目</h2>
      <p class="lead">
        线束、器件、电源分配都存在项目目录里：换了项目就是换了整套数据，
        两个项目的接插件、保险丝不会互相看见。所以没有项目时，这几页都进不去。
      </p>

      <div class="form">
        <label>
          <span>代号</span>
          <el-input v-model="code" size="small" placeholder="P01" />
        </label>
        <label>
          <span>名称</span>
          <el-input
            v-model="name"
            size="small"
            placeholder="XX 车型 · 门线束"
            @keyup.enter="submit"
          />
        </label>
        <button class="primary" :disabled="busy" @click="submit">建立项目并开始</button>
      </div>

      <div class="tips">
        <div><b>代号</b>是图纸和文件里认的那个（<code>P01</code>），<b>名称</b>写给几个月后的自己看。</div>
        <div v-if="dataDir">
          数据会落在 <code>{{ projectPath }}</code> —— 一个项目一棵子树。
        </div>
        <div>已经建过项目？左上角「选择项目」里切过来即可。</div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.welcome {
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--space-8);
  overflow: auto;
}

.card {
  width: 520px;
  max-width: 100%;
  padding: 22px 24px 18px;
  background: var(--card-bg);
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  box-shadow: var(--el-box-shadow-light);
}

.pico {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  border-radius: var(--radius-control);
  background: var(--accent-soft);
  color: var(--accent-deep);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
}

h2 {
  margin: var(--space-4) 0 var(--space-2);
  font-size: 15px;
  font-weight: var(--font-weight-semibold);
  color: var(--text);
}

.lead {
  margin: 0 0 var(--space-6);
  color: var(--muted);
  font-size: var(--font-size-md);
  line-height: 1.75;
}

.form {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-5);
  background: var(--toolbar-bg);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.form label {
  display: grid;
  grid-template-columns: 40px 1fr;
  align-items: center;
  gap: var(--space-3);
  color: var(--hint-text);
  font-size: var(--font-size-sm);
}

.primary {
  align-self: flex-end;
  height: 28px;
  padding: 0 var(--space-6);
  border: none;
  border-radius: var(--radius-sm);
  background: var(--accent);
  color: var(--color-text-on-accent);
  font-size: var(--font-size-md);
  cursor: pointer;
}

.primary:disabled {
  opacity: 0.6;
  cursor: default;
}

.tips {
  margin-top: var(--space-5);
  color: var(--hint-text);
  font-size: var(--font-size-sm);
  line-height: 1.7;
}

.tips code {
  padding: 0 3px;
  border-radius: var(--radius-micro);
  background: var(--accent-soft);
  color: var(--accent-deep);
}
</style>
