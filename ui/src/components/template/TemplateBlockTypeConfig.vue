<script setup lang="ts">
import AppSelect from '../common/AppSelect.vue'
/**
 * 检查器里的「类型专属设置」：原来 BlockEditDialog 按类型展开的那些字段。
 *
 * 覆盖：下拉候选值、BOM 列标题/候选值、表格初始列、附件存放方式、判断/复制选块、
 * CATIA 宏 / 脚本配置，以及组合块里的子字段。
 * 选项的语义与 `ui/templateForms.ts` 的 blockFromForm 保持一致，直接改块对象并 emit changed。
 */
import { computed, ref, watch } from 'vue'
import { Plus, Refresh } from '@element-plus/icons-vue'

import type { BlockDef } from '../../api/pages'
import { addSubField, setOptionsText, settleSubKeys, SUB_KINDS } from '../../ui/blockSubForm'
import type { BlockForm } from '../../ui/templateForms'

const props = defineProps<{
  block: BlockDef
  blocks: BlockDef[]
  activeIndex: number
  readonly: boolean
  scripts: string[]
  scriptsLoading: boolean
  macros: string[]
  macrosLoading: boolean
}>()

const emit = defineEmits<{
  (e: 'changed'): void
  (e: 'reload-scripts'): void
  (e: 'reload-macros'): void
}>()

const GROUP_KINDS = ['组合块']

const isGroup = computed(() => GROUP_KINDS.includes(props.block.类型))
const candidates = computed(() =>
  props.blocks.filter((_item, index) => index !== props.activeIndex)
)

// ---------------------------------------------------------------------------
// 文本列表字段：下拉候选值 / 表格初始列 / BOM 清单
// ---------------------------------------------------------------------------
function parseList(text: string): string[] {
  const holder: { 选项?: string[] } = {}
  setOptionsText(holder, text)
  return holder.选项 ?? []
}

function onDropdownChange(event: Event) {
  if (props.readonly) return
  setOptionsText(props.block, (event.target as HTMLInputElement).value)
  emit('changed')
}

function onColumnsChange(event: Event) {
  if (props.readonly) return
  setOptionsText(props.block, (event.target as HTMLInputElement).value)
  emit('changed')
}

// BOM：选项 = [列标题, 候选值...]，候选值为空时整份清空（和旧弹窗一致）
const bomTitleDraft = ref('')
const bomOptionsDraft = ref('')

watch(
  () => [props.block, props.activeIndex, props.block.类型] as const,
  () => {
    const raw = props.block.类型 === 'BOM清单' ? (props.block.选项 ?? []) : []
    bomTitleDraft.value = raw[0] ?? ''
    bomOptionsDraft.value = raw.slice(1).join('、')
  },
  { immediate: true }
)

function syncBom() {
  if (props.readonly) return
  const options = parseList(bomOptionsDraft.value)
  props.block.选项 = options.length > 0 ? [bomTitleDraft.value.trim(), ...options] : []
}

function onBomTitleInput(event: Event) {
  bomTitleDraft.value = (event.target as HTMLInputElement).value
  syncBom()
}

function onBomOptionsInput(event: Event) {
  bomOptionsDraft.value = (event.target as HTMLInputElement).value
  syncBom()
}

// ---------------------------------------------------------------------------
// 附件 / 选块 / 脚本 / 宏
// ---------------------------------------------------------------------------
const attachMode = computed(() => (props.block.选项?.[0] === '复制' ? '复制' : '链接'))

function setAttachMode(mode: '链接' | '复制') {
  if (props.readonly) return
  props.block.选项 = [mode]
  emit('changed')
}

/** 写位置参数：脚本 / CATIA宏 / 判断必须保留空位，不能把后面的选项顶到前面。 */
function setOptionAt(index: number, value: string) {
  if (props.readonly) return
  const next = [...(props.block.选项 ?? [])]
  while (next.length <= index) next.push('')
  next[index] = value
  props.block.选项 = next
  emit('changed')
}

function setOptionFromEvent(index: number, event: Event) {
  setOptionAt(index, (event.target as HTMLSelectElement).value)
}

function setCopyTargets(values: string[]) {
  if (props.readonly) return
  props.block.选项 = values.filter(Boolean)
  emit('changed')
}

function onScriptName(value: unknown) {
  setOptionAt(0, String(value ?? ''))
}

function onMacroName(value: unknown) {
  setOptionAt(0, String(value ?? ''))
}

const scriptOptions = computed(() => {
  const current = props.block.选项?.[0] ?? ''
  if (!current || props.scripts.includes(current)) return props.scripts
  return [current, ...props.scripts]
})

const macroOptions = computed(() => {
  const current = props.block.选项?.[0] ?? ''
  if (!current || props.macros.includes(current)) return props.macros
  return [current, ...props.macros]
})

// ---------------------------------------------------------------------------
// 组合块里的子字段
// ---------------------------------------------------------------------------
function addSub() {
  if (props.readonly) return
  addSubField(props.block as BlockForm)
  emit('changed')
}

function removeSub(index: number) {
  if (props.readonly) return
  props.block.子块?.splice(index, 1)
  emit('changed')
}

function onSubName(sub: BlockDef, event: Event) {
  if (props.readonly) return
  sub.显示名 = (event.target as HTMLInputElement).value
}

function commitSubName() {
  if (props.readonly) return
  settleSubKeys(props.block as BlockForm)
  emit('changed')
}

function onSubKind(sub: BlockDef, event: Event) {
  if (props.readonly) return
  sub.类型 = (event.target as HTMLSelectElement).value
  emit('changed')
}

function onSubOptions(sub: BlockDef, event: Event) {
  if (props.readonly) return
  setOptionsText(sub, (event.target as HTMLInputElement).value)
  emit('changed')
}

function onSubUnit(sub: BlockDef, event: Event) {
  if (props.readonly) return
  sub.单位 = (event.target as HTMLInputElement).value
}
</script>

<template>
  <div class="type-config">
    <!-- 下拉 -->
    <template v-if="block.类型 === '下拉'">
      <div class="field">
        <label>候选值 <em>「、」或逗号分隔</em></label>
        <div class="inp">
          <input
            :value="(block.选项 ?? []).join('、')"
            :disabled="readonly"
            placeholder="如：合格、待检、不合格"
            @change="onDropdownChange"
          />
        </div>
      </div>
      <p class="field-hint">录入时展开下拉，只允许从这些候选中选值。</p>
    </template>

    <!-- BOM 清单 -->
    <template v-if="block.类型 === 'BOM清单'">
      <div class="field">
        <label>列标题 <em>空则用「分类」</em></label>
        <div class="inp">
          <input
            :value="bomTitleDraft"
            :disabled="readonly"
            placeholder="分类"
            @input="onBomTitleInput"
            @change="emit('changed')"
          />
        </div>
      </div>
      <div class="field">
        <label>候选值 <em>顿号分隔</em></label>
        <div class="inp">
          <input
            :value="bomOptionsDraft"
            :disabled="readonly"
            placeholder="如：自制、外购、借用"
            @input="onBomOptionsInput"
            @change="emit('changed')"
          />
        </div>
      </div>
      <p class="field-hint">填了候选值才显示这一列；留空则整列不显示。</p>
    </template>

    <!-- 表格块初始列 -->
    <template v-if="block.类型 === '表格'">
      <div class="field">
        <label>初始列 <em>顿号分隔</em></label>
        <div class="inp">
          <input
            :value="(block.选项 ?? []).join('、')"
            :disabled="readonly"
            placeholder="如：线号、起点、终点、线径"
            @change="onColumnsChange"
          />
        </div>
      </div>
      <p class="field-hint">新建条目时预填的列，条目里还能自己加删改。</p>
    </template>

    <!-- 附件 -->
    <template v-if="block.类型 === '附件'">
      <div class="field">
        <label>文件怎么管</label>
        <div class="seg">
          <button
            type="button"
            :class="{ on: attachMode === '链接' }"
            :disabled="readonly"
            @click="setAttachMode('链接')"
          >
            只记路径
          </button>
          <button
            type="button"
            :class="{ on: attachMode === '复制' }"
            :disabled="readonly"
            @click="setAttachMode('复制')"
          >
            复制一份
          </button>
        </div>
      </div>
      <p class="field-hint">
        <template v-if="attachMode === '复制'">
          文件拷进 <code>data/pages/media/&lt;页名&gt;/</code>，块里只存相对路径：数据能跟着数据目录走，代价是占空间。
        </template>
        <template v-else>
          文件留在原处，块里只存绝对路径：省空间，但文件挪走或换台机器就断。
        </template>
      </p>
    </template>

    <!-- 判断 -->
    <template v-if="block.类型 === '判断'">
      <div class="field">
        <label>比较哪两个块</label>
        <div class="pair-row">
          <div class="inp">
            <AppSelect :value="block.选项?.[0] ?? ''" :disabled="readonly" @change="setOptionFromEvent(0, $event)">
              <option value="">块 A</option>
              <option v-for="other in candidates" :key="other.键" :value="other.键">
                {{ other.显示名 || other.键 }}
              </option>
            </AppSelect>
          </div>
          <span class="vs">vs</span>
          <div class="inp">
            <AppSelect :value="block.选项?.[1] ?? ''" :disabled="readonly" @change="setOptionFromEvent(1, $event)">
              <option value="">块 B</option>
              <option v-for="other in candidates" :key="other.键" :value="other.键">
                {{ other.显示名 || other.键 }}
              </option>
            </AppSelect>
          </div>
        </div>
      </div>
    </template>

    <!-- 复制 -->
    <div v-if="block.类型 === '复制'" class="field">
      <label>复制哪些块</label>
      <el-select
        :model-value="block.选项 ?? []"
        multiple
        collapse-tags
        collapse-tags-tooltip
        size="small"
        placeholder="选要复制的块"
        :disabled="readonly"
        @update:model-value="setCopyTargets"
      >
        <el-option
          v-for="other in candidates"
          :key="other.键"
          :label="`${other.显示名 || other.键}（${other.键}）`"
          :value="other.键"
        />
      </el-select>
    </div>

    <!-- CATIA 宏 -->
    <template v-if="block.类型 === 'CATIA宏'">
      <div class="field">
        <label>宏</label>
        <div class="row-fill">
          <el-select
            :model-value="block.选项?.[0] ?? ''"
            filterable
            allow-create
            size="small"
            placeholder="宏目录里的 .catvbs / .CATScript"
            :disabled="readonly"
            @update:model-value="onMacroName"
          >
            <el-option v-for="name in macroOptions" :key="name" :label="name" :value="name" />
          </el-select>
          <button
            type="button"
            class="reload-btn"
            :class="{ spinning: macrosLoading }"
            :disabled="macrosLoading || readonly"
            title="重新读取宏目录"
            @click="emit('reload-macros')"
          >
            <Refresh />
          </button>
        </div>
      </div>
      <div class="field">
        <label>目标值取哪个块</label>
        <div class="inp">
          <AppSelect :value="block.选项?.[1] ?? ''" :disabled="readonly" @change="setOptionFromEvent(1, $event)">
            <option value="">（零件号 / 实例名所在的块）</option>
            <option v-for="other in candidates" :key="other.键" :value="other.键">
              {{ other.显示名 || other.键 }}（{{ other.键 }}）
            </option>
          </AppSelect>
        </div>
      </div>
      <div class="field">
        <label>状态写回哪个块</label>
        <div class="inp">
          <AppSelect :value="block.选项?.[2] ?? ''" :disabled="readonly" @change="setOptionFromEvent(2, $event)">
            <option value="">（不写回，只在块里显示）</option>
            <option v-for="other in candidates" :key="other.键" :value="other.键">
              {{ other.显示名 || other.键 }}（{{ other.键 }}）
            </option>
          </AppSelect>
        </div>
      </div>
      <p class="field-hint">
        宏里写 <code>' @param 名字 说明</code> 可带参数，<code>' @out 键 说明</code> 声明输出；
        参数里填 <code>@块键</code> 取那个块的值。没写 @param 的老宏只认上面的目标值。
      </p>
    </template>

    <!-- 脚本 -->
    <template v-if="block.类型 === '脚本'">
      <div class="field">
        <label>脚本</label>
        <div class="row-fill">
          <el-select
            :model-value="block.选项?.[0] ?? ''"
            filterable
            allow-create
            size="small"
            placeholder="脚本目录里的 .py"
            :disabled="readonly"
            @update:model-value="onScriptName"
          >
            <el-option v-for="name in scriptOptions" :key="name" :label="name" :value="name" />
          </el-select>
          <button
            type="button"
            class="reload-btn"
            :class="{ spinning: scriptsLoading }"
            :disabled="scriptsLoading || readonly"
            title="重新读取脚本目录（新拷进去的 .py 会出现在下拉里）"
            @click="emit('reload-scripts')"
          >
            <Refresh />
          </button>
        </div>
      </div>
      <div class="field">
        <label>参数取哪个块</label>
        <div class="inp">
          <AppSelect :value="block.选项?.[1] ?? ''" :disabled="readonly" @change="setOptionFromEvent(1, $event)">
            <option value="">（不传参）</option>
            <option v-for="other in candidates" :key="other.键" :value="other.键">
              {{ other.显示名 || other.键 }}（{{ other.键 }}）
            </option>
          </AppSelect>
        </div>
      </div>
      <div class="field">
        <label>结果写回哪个块</label>
        <div class="inp">
          <AppSelect :value="block.选项?.[2] ?? ''" :disabled="readonly" @change="setOptionFromEvent(2, $event)">
            <option value="">（只在本块显示）</option>
            <option v-for="other in candidates" :key="other.键" :value="other.键">
              {{ other.显示名 || other.键 }}（{{ other.键 }}）
            </option>
          </AppSelect>
        </div>
      </div>
    </template>

    <!-- 组合块子字段 -->
    <div v-if="isGroup" class="subs">
      <div v-if="(block.子块 ?? []).length === 0" class="empty-note">
        还没有子字段，点下面按钮加一个。
      </div>
      <div v-for="(sub, index) in block.子块 ?? []" :key="index" class="sub-card">
        <div class="sub-index">{{ index + 1 }}</div>
        <div class="sub-fields">
          <div class="sub-row">
            <div class="inp sub-name">
              <input
                :value="sub.显示名"
                :disabled="readonly"
                placeholder="字段名"
                @input="onSubName(sub, $event)"
                @change="commitSubName"
              />
            </div>
            <button
              type="button"
              class="sub-del"
              :disabled="readonly"
              title="删掉这个子字段"
              @click="removeSub(index)"
            >
              ×
            </button>
          </div>
          <div class="sub-row">
            <div class="inp sub-kind">
              <AppSelect :value="sub.类型" :disabled="readonly" @change="onSubKind(sub, $event)">
                <option v-for="item in SUB_KINDS" :key="item" :value="item">{{ item }}</option>
              </AppSelect>
            </div>
            <div class="inp sub-param">
              <input
                v-if="sub.类型 === '下拉'"
                :value="(sub.选项 ?? []).join('、')"
                :disabled="readonly"
                placeholder="候选值，顿号分隔"
                @change="onSubOptions(sub, $event)"
              />
              <input
                v-else
                :value="sub.单位"
                :disabled="readonly"
                placeholder="单位（可空）"
                @input="onSubUnit(sub, $event)"
                @change="emit('changed')"
              />
            </div>
          </div>
        </div>
      </div>
      <button type="button" class="wide-btn add-sub-btn" :disabled="readonly" @click="addSub">
        <Plus class="bi" />
        <span>添加子字段</span>
      </button>
      <p class="field-hint">这些字段只按组内重名查重，和外面的块键不冲突；导出时按当前顺序排。</p>
    </div>
  </div>
</template>

<style scoped src="./TemplateInspector.css"></style>