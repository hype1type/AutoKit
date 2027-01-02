/**
 * 电源核算结果的轻量共享缓存：给孔位表 / 器件 / 导线等只读页面挂核算徽标。
 *
 * 不复制真源：结果仍由 core 的 `harness_power_calc` 计算，这里只按「当前项目」缓存
 * 一次异步结果，避免每个组件各扫一遍全部线束。切项目自动失效。
 */
import { ref } from 'vue'
import { harnessProject, powerCalc, type PowerCalcDoc } from '../api/harness'

const doc = ref<PowerCalcDoc | null>(null)
const loading = ref(false)
let key = ''
let version = 0
let pending: Promise<void> | null = null

function syncProject(): void {
  const now = harnessProject()
  if (now === key) return
  key = now
  version += 1
  doc.value = null
  pending = null
}

export function usePowerCalcBadges() {
  async function refresh(force = false): Promise<void> {
    syncProject()
    if (!key) return
    if (pending) return pending
    if (doc.value && !force) return
    const mine = key
    const mineVer = ++version
    loading.value = true
    pending = powerCalc()
      .then((next) => {
        if (mineVer === version && mine === harnessProject()) doc.value = next
      })
      .catch(() => {
        // 徽标只是辅助信息，拿不到核算结果时静默降级，不打断主页面。
      })
      .finally(() => {
        if (mineVer === version) {
          loading.value = false
          pending = null
        }
      })
    return pending
  }

  /** 核算页刚算出新结果时直接写入缓存，避免其他页面读到旧口径。 */
  function primeCalcDoc(next: PowerCalcDoc | null): void {
    syncProject()
    version += 1
    doc.value = next
    pending = null
    loading.value = false
  }

  function ensure(): void {
    void refresh(false)
  }

  return { calcDoc: doc, calcLoading: loading, ensureCalcDoc: ensure, refreshCalcDoc: refresh, primeCalcDoc }
}
