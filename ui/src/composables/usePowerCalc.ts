/**
 * 电源分配核算：保存结果读取 + 草稿预览（防抖 + 请求序号）。
 *
 * 只做「什么时候发请求、迟到响应丢掉」；计算结果本身全在 core。
 * 入参一律传 getter / ref，不复制父状态。
 */
import { computed, onBeforeUnmount, ref, watch, type Ref } from 'vue'
import {
  powerCalc,
  powerCalcPreview,
  savePowerCalcProfile,
  type BoxRow,
  type FuseRow,
  type GroundRow,
  type PowerCalcDoc
} from '../api/harness'
import { usePowerCalcBadges } from './usePowerCalcBadges'

function errText(err: unknown): string {
  if (err instanceof Error) return err.message
  return String(err ?? '未知错误')
}

export function usePowerCalc(options: {
  fuses: Ref<FuseRow[]>
  grounds: Ref<GroundRow[]>
  boxes: Ref<BoxRow[]>
  dirty: Ref<boolean>
  /** 当前是否停在「核算结果」页签：不在时编辑草稿不触发预览请求。 */
  active: () => boolean
}) {
  const doc = ref<PowerCalcDoc | null>(null)
  const loading = ref(false)
  const savingProfile = ref(false)
  const error = ref('')
  const { primeCalcDoc } = usePowerCalcBadges()
  let seq = 0
  let timer: ReturnType<typeof setTimeout> | null = null

  function cancelPreview(): void {
    if (timer) {
      clearTimeout(timer)
      timer = null
    }
  }

  async function load(): Promise<void> {
    cancelPreview()
    const mine = ++seq
    loading.value = true
    error.value = ''
    try {
      const next = await powerCalc()
      if (mine !== seq) return
      doc.value = next
      primeCalcDoc(next)
    } catch (err) {
      if (mine !== seq) return
      error.value = errText(err)
    } finally {
      if (mine === seq) loading.value = false
    }
  }

  async function preview(): Promise<void> {
    cancelPreview()
    if (!options.dirty.value) {
      await load()
      return
    }
    const mine = ++seq
    loading.value = true
    error.value = ''
    try {
      const next = await powerCalcPreview({
        fuses: options.fuses.value,
        grounds: options.grounds.value,
        boxes: options.boxes.value
      })
      if (mine !== seq) return
      doc.value = next
      primeCalcDoc(next)
    } catch (err) {
      if (mine !== seq) return
      error.value = errText(err)
    } finally {
      if (mine === seq) loading.value = false
    }
  }

  function schedulePreview(): void {
    cancelPreview()
    timer = setTimeout(() => {
      timer = null
      void preview()
    }, 220)
  }

  watch(
    [options.fuses, options.grounds, options.boxes],
    () => {
      if (!options.active() || !options.dirty.value) return
      schedulePreview()
    },
    { deep: true }
  )

  async function saveProfile(loadFactorPct: number): Promise<void> {
    if (!Number.isInteger(loadFactorPct) || loadFactorPct < 10 || loadFactorPct > 100) {
      error.value = '负载率要在 10%–100% 之间的整数'
      return
    }
    if (savingProfile.value) return
    savingProfile.value = true
    error.value = ''
    try {
      const next = await savePowerCalcProfile(loadFactorPct)
      // 有未保存草稿时用新口径重跑一次草稿预览，别把界面打回已保存数据。
      if (options.dirty.value) {
        savingProfile.value = false
        await preview()
      } else {
        doc.value = next
        primeCalcDoc(next)
      }
    } catch (err) {
      error.value = errText(err)
    } finally {
      savingProfile.value = false
    }
  }

  const issuesOk = computed(() => {
    const current = doc.value
    if (!current || error.value) return false
    if (current.unreadable.length) return false
    return current.summary.errorCount === 0 && current.summary.warningCount === 0
  })

  onBeforeUnmount(() => {
    cancelPreview()
    seq += 1
  })

  return {
    calcDoc: doc,
    calcLoading: loading,
    calcError: error,
    calcSavingProfile: savingProfile,
    calcIssuesOk: issuesOk,
    loadCalc: load,
    runPreview: preview,
    saveCalcProfile: saveProfile,
    cancelPreview
  }
}
