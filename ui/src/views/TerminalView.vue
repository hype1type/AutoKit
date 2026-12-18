<script setup lang="ts">
/**
 * 端子查询：按公司（代号表）查一个端子代号是什么意思。
 *
 * 为什么单独一页：画图时最常问的两句话是「`15a` 是什么」和「常电是几号」——
 * 这两句都要在**不打开任何线束**的时候查得到。放进线束详情就得先有项目、
 * 先选一条线束，查一个代号走五步，人就不查了。
 *
 * 三条取舍：
 *
 * 1. **这里选公司不改全局**：下面那个下拉只是「我在查哪一家」，孔位表用哪一册
 *    由设置页决定。否则「随手查一下别的公司」会把正在录的孔位表整套换掉。
 *    想换正用的那册，按右边那颗「设为当前」。
 * 2. **检索走 `searchEntries`**（代号 / 别名 / 名称三种命中），归一规则和孔位表
 *    同一份（`normSignal`）：`KL30` 能查到 `30`，`can-h` 能查到 `CAN_H`，
 *    否则「查得到的和填得上的不是一套」。
 * 3. **查不到就明说**：给一句「这一册里没有」，并提示可以换一册 / 去设置里加 ——
 *    比给一张空表有用。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { CopyDocument, Search } from '@element-plus/icons-vue'

import * as api from '../api/terminal'
import type { TerminalBook, TerminalEntry } from '../api/terminal'
import { copyText } from '../api/clipboard'
import { useTerminalBooks } from '../composables/useTerminalBooks'
import { searchEntries, type EntryHit } from '../ui/terminalBook'
import { toastError, toastOk } from '../ui/feedback'

const { summaries, currentId, reload, switchTo } = useTerminalBooks()

/** 在查哪一册（默认跟着当前那册走，改了只影响这一页）。 */
const bookId = ref('')
const book = ref<TerminalBook | null>(null)
const query = ref('')
const activeCode = ref('')
const loading = ref(false)
const switching = ref(false)

const hits = computed<EntryHit[]>(() => searchEntries(book.value, query.value))

/** 选中的那一条：跟着检索结果走，筛掉了就回到第一条。 */
const active = computed<TerminalEntry | null>(() => {
  const list = hits.value
  if (!list.length) return null
  return (list.find((hit) => hit.entry.code === activeCode.value) ?? list[0]).entry
})

/** 命中方式的一句话（别名命中时提醒一下「你写的是别名，正名是这个」）。 */
const hitNote = computed(() => {
  const hit = hits.value.find((item) => item.entry.code === active.value?.code)
  if (!hit) return ''
  if (hit.how === 'alias') return `「${hit.hit}」是别名，正名是 ${hit.entry.code}`
  if (hit.how === 'name') return `按功能名找到的：${hit.entry.name ?? ''}`
  return ''
})

const total = computed(() => book.value?.entries.length ?? 0)

async function loadBook(id: string) {
  if (!id) return
  loading.value = true
  try {
    book.value = await api.book(id)
    activeCode.value = ''
  } catch (err) {
    toastError(err, '读代号表失败')
    book.value = null
  } finally {
    loading.value = false
  }
}

/** 把这一册设成正用的那册（孔位表的认法立刻跟着变）。 */
async function useThisBook() {
  if (!bookId.value || switching.value) return
  switching.value = true
  try {
    await switchTo(bookId.value)
    toastOk('已设为当前代号表：孔位表按这一册认')
  } catch (err) {
    toastError(err, '切换失败')
  } finally {
    switching.value = false
  }
}

async function copyCode(entry: TerminalEntry | null) {
  if (!entry) return
  await copyText(entry.code)
  toastOk(`已复制 ${entry.code}`)
}

watch(bookId, (id) => {
  if (id && id !== book.value?.id) void loadBook(id)
})

onMounted(async () => {
  await reload()
  bookId.value = currentId.value || summaries.value[0]?.id || ''
  if (bookId.value) await loadBook(bookId.value)
})
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <b class="title">端子查询</b>
      <span class="hint">按公司 / 代号表查一个端子代号的含义</span>
      <span class="fill" />
      <el-select v-model="bookId" size="small" class="book" placeholder="选代号表">
        <el-option
          v-for="item in summaries"
          :key="item.id"
          :value="item.id"
          :label="`${item.name}（${item.count} 条）`"
        />
      </el-select>
      <el-button v-if="bookId && bookId !== currentId" size="small" :loading="switching" @click="useThisBook">
        设为当前
      </el-button>
    </div>

    <div class="body">
      <section class="pane list-pane">
        <div class="pane-head">
          <el-input
            v-model="query"
            size="small"
            clearable
            :prefix-icon="Search"
            placeholder="代号 / 别名 / 功能名，如 30、KL30、常电"
          />
          <span class="count">{{ hits.length }}<span class="of"> / {{ total }}</span></span>
        </div>

        <div v-loading="loading" class="scroll">
          <button
            v-for="hit in hits"
            :key="hit.entry.code"
            type="button"
            class="row"
            :class="{ active: hit.entry.code === active?.code }"
            @click="activeCode = hit.entry.code"
          >
            <span class="code mono">{{ hit.entry.code }}</span>
            <span class="name">{{ hit.entry.name || '（没写名称）' }}</span>
            <span v-if="hit.how === 'alias'" class="badge">别名 {{ hit.hit }}</span>
            <span class="grp">{{ hit.entry.group || '—' }}</span>
          </button>
          <div v-if="!loading && !hits.length" class="empty">
            <b>这一册里查不到「{{ query }}」</b>
            <p>
              换个写法试试（<code>KL30</code> = <code>30</code>，<code>CAN-H</code> = <code>CAN_H</code>），
              或者换一册；确实没有就进「设置 → 端子代号」补一条。
            </p>
          </div>
        </div>
      </section>

      <section class="pane detail-pane">
        <template v-if="active">
          <div class="detail-head">
            <span class="big mono">{{ active.code }}</span>
            <span class="fill" />
            <el-button size="small" :icon="CopyDocument" @click="copyCode(active)">复制代号</el-button>
          </div>
          <div class="detail-name">{{ active.name || '（没写名称）' }}</div>
          <div v-if="hitNote" class="hit-note">{{ hitNote }}</div>

          <dl class="kv">
            <dt>别名</dt>
            <dd>
              <template v-if="active.aliases?.length">
                <span v-for="alias in active.aliases" :key="alias" class="chip">{{ alias }}</span>
              </template>
              <span v-else class="muted">—</span>
            </dd>
            <dt>分组</dt>
            <dd>{{ active.group || '—' }}</dd>
            <dt>类型</dt>
            <dd>{{ active.kind || '—' }}</dd>
            <dt>方向</dt>
            <dd>{{ active.dir || '—' }}</dd>
            <dt>建议线径</dt>
            <dd>{{ typeof active.wire === 'number' ? `${active.wire} mm²` : '—' }}</dd>
            <dt>备注</dt>
            <dd class="note">{{ active.note || '—' }}</dd>
          </dl>

          <div class="foot-tip">
            这一条来自「{{ book?.name || bookId }}」。代号表在
            <code>carre/data/terminal-codes/{{ bookId }}.json</code>，可直接用记事本改。
          </div>
        </template>
        <div v-else class="empty detail-empty">
          <b>左边没有选中条目</b>
          <p>搜一个代号，或者直接点列表里的一行。</p>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.title {
  font-size: 13px;
  color: var(--text);
}

.hint {
  font-size: 12px;
  color: var(--muted);
}

.book {
  width: 220px;
}

.fill {
  flex: 1;
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 8px;
  padding: 8px;
}

.pane {
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: 6px;
  overflow: hidden;
}

.list-pane {
  flex: 1;
  min-width: 0;
}

.detail-pane {
  width: 320px;
  flex: none;
  padding: 12px 14px;
  overflow: auto;
}

.pane-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.count {
  flex: none;
  font-size: 11.5px;
  color: var(--text);
  font-variant-numeric: tabular-nums;
}

.count .of {
  color: var(--muted);
}

.scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 4px;
}

/* 一行一条：代号 / 名称 / 别名提示 / 分组。点一下改右边的详情 */
.row {
  display: flex;
  align-items: baseline;
  gap: 10px;
  width: 100%;
  padding: 5px 8px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  text-align: left;
  cursor: pointer;
  font-size: 12px;
  color: var(--text);
}

.row:hover {
  background: var(--hover-bg, rgba(127, 127, 127, 0.08));
}

.row.active {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.code {
  flex: none;
  min-width: 58px;
  font-size: 12.5px;
  font-weight: 600;
}

.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text);
}

.badge {
  flex: none;
  padding: 0 5px;
  border-radius: 7px;
  background: var(--accent-soft);
  color: var(--accent-deep);
  font-size: 10px;
  line-height: 15px;
}

.grp {
  flex: none;
  max-width: 110px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  color: var(--muted);
}

.detail-head {
  display: flex;
  align-items: center;
  gap: 8px;
}

.big {
  font-size: 22px;
  font-weight: 700;
  letter-spacing: 0.02em;
  color: var(--text);
}

.detail-name {
  margin-top: 4px;
  font-size: 13px;
  line-height: 1.6;
  color: var(--text);
}

.hit-note {
  margin-top: 6px;
  padding: 5px 8px;
  border-radius: 6px;
  background: var(--accent-soft);
  color: var(--accent-deep);
  font-size: 11.5px;
  line-height: 1.6;
}

.kv {
  display: grid;
  grid-template-columns: 64px 1fr;
  gap: 6px 10px;
  margin: 12px 0 0;
  font-size: 12px;
  line-height: 1.6;
}

.kv dt {
  color: var(--muted);
}

.kv dd {
  margin: 0;
  color: var(--text);
  word-break: break-word;
}

.kv dd.note {
  color: var(--text-secondary, var(--text));
}

.chip {
  display: inline-block;
  margin: 0 4px 4px 0;
  padding: 0 6px;
  border: 1px solid var(--border);
  border-radius: 9px;
  font-size: 11px;
  line-height: 17px;
  font-family: var(--font-mono);
}

.muted {
  color: var(--muted);
}

.foot-tip {
  margin-top: 14px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
  font-size: 11px;
  line-height: 1.7;
  color: var(--muted);
  word-break: break-all;
}

.empty {
  padding: 26px 18px;
  text-align: center;
  color: var(--muted);
  font-size: 12px;
  line-height: 1.8;
}

.empty b {
  display: block;
  margin-bottom: 6px;
  color: var(--text);
  font-size: 12.5px;
}

.empty p {
  margin: 0;
}

.detail-empty {
  margin: auto 0;
}

.mono {
  font-family: var(--font-mono);
}
</style>