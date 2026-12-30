/**
 * 接插件弹窗要的两份清单：器件（全局）与全部接插件的配对候选（跨线束）。
 *
 * 为什么单独一个 composable：
 *
 * 1. `HarnessView.vue` 已经贴着 900 行的线（851），多一段取数就该出去 —— 和
 *    `usePowerOptions` 同一个理由。
 * 2. `harness_catalog` 会经 `MateCatalog::of` 把**全部线束的孔位和导线从盘上读一遍**，
 *    不能在「每次打开弹窗」时读。它挂在 `reloadKey` 上：线束存过一次（接插件可能被
 *    改了）才重读一次。
 *
 * **取不到不当错误**：读失败降级成空候选 —— 当前值靠 `harnessPick` 的兜底项保住，
 * 弹窗照常能开。为一个下拉把整个弹窗打不开，是把小问题放大成大问题。
 */
import { onMounted, ref, watch } from 'vue'

import {
  harnessCatalog,
  listDevices,
  saveDevice,
  type DeviceRow,
  type MateRow
} from '../api/harness'
import { toastError, toastOk } from '../ui/feedback'

export function useHarnessPickers(reloadKey: () => number) {
  const devices = ref<DeviceRow[]>([])
  const mates = ref<MateRow[]>([])

  async function loadDevices(): Promise<void> {
    try {
      devices.value = await listDevices()
    } catch {
      devices.value = []
    }
  }

  async function loadMates(): Promise<void> {
    try {
      mates.value = await harnessCatalog()
    } catch {
      mates.value = []
    }
  }

  /**
   * 新建一台器件（弹窗里「录到一半不想跳走」那个入口）。
   *
   * **立即落盘、不进草稿**：器件是全局实体，不属于某条线束的保存单位 ——
   * 所以弹窗点「取消」撤不回它。界面上必须写清「立即生效」，不能让那个按钮
   * 看起来和表单字段一样可以取消。
   *
   * 位号必填（后端也拦）：`A1` / `K3` / `M12` 是图纸上认的那个东西。
   */
  async function createDevice(tag: string, name: string): Promise<DeviceRow | null> {
    const row: DeviceRow = {
      id: '',
      tag: tag.trim(),
      name: name.trim(),
      category: '',
      systemTag: '',
      location: '',
      coord: '',
      remark: ''
    }
    if (!row.tag) {
      toastError('位号不能空：图纸上认的是 A1 / K3 / M12 这种位号', '新建器件')
      return null
    }
    try {
      const saved = await saveDevice(row)
      devices.value = [...devices.value, saved]
      toastOk(`已新建器件 ${saved.tag}`)
      return saved
    } catch (err) {
      toastError(err, '新建器件')
      return null
    }
  }

  onMounted(async () => {
    await Promise.all([loadDevices(), loadMates()])
  })

  // 存过一次线束：接插件可能被改 / 被删，配对候选里的状态与编号都旧了
  watch(reloadKey, () => void loadMates())

  async function reload(): Promise<void> {
    await Promise.all([loadDevices(), loadMates()])
  }

  return { devices, mates, createDevice, reload }
}
