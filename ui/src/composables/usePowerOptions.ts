/**
 * 孔位表要的两个下拉：保险丝与接地点。
 *
 * 单独一个 composable 只为一件事：`HarnessView.vue` 已经贴着 900 行的线，
 * 而这两样「全局小表」在别的页（导线表？以后的校核）也会要 —— 放视图里迟早
 * 复制一遍。
 *
 * **取不到不当错误**：保险丝读不出来只是下拉里没有选项，孔位表本身照常能开。
 * 为了一个下拉把整张孔位表打不开，是把小问题放大成大问题。
 */
import { onMounted, ref } from 'vue'

import { harnessPower, type FuseRow, type GroundRow } from '../api/harness'

export function usePowerOptions() {
  const fuses = ref<FuseRow[]>([])
  const grounds = ref<GroundRow[]>([])

  async function load(): Promise<void> {
    try {
      const doc = await harnessPower()
      // 只要编号与额定：孔位表那一格是选择题，选的是「哪一条」，不是「哪一串属性」
      fuses.value = doc.fuses.map((item) => ({ ...item.fuse }))
      grounds.value = doc.grounds.map((item) => ({ ...item.ground }))
    } catch {
      // 汇总要读全部线束，任何一条坏了都可能失败 —— 静默降级成「没有选项」
      fuses.value = []
      grounds.value = []
    }
  }

  onMounted(load)

  return { fuses, grounds, reload: load }
}
