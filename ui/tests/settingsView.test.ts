/**
 * 设置页的组装冒烟。
 *
 * 这一页没有业务规则（备份 / 清理 / 注册全在 command 里），但**分组和接线**是它的全部：
 * 用户抱怨的就是「东西全挤在一页」。所以这里钉三件事 ——
 *
 * 1. 默认停在哪一页、每页有哪些项；
 * 2. 开关 / 滑杆拨了会真的去存（`saveUi` 收到哪个字段）；
 * 3. 「恢复默认界面」只在外观页出现（它是整页重置，不该跟着别的页跑）。
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'

const mocks = vi.hoisted(() => ({
  settingsView: vi.fn(),
  saveUi: vi.fn(),
  resetUi: vi.fn(),
  pathsView: vi.fn(),
  licenseStatus: vi.fn(),
  listBackups: vi.fn(),
  makeBackup: vi.fn(),
  restoreBackup: vi.fn(),
  deleteBackup: vi.fn(),
  scanOrphans: vi.fn(),
  trashOrphan: vi.fn(),
  trashAllOrphans: vi.fn(),
  saveLicense: vi.fn(),
  openDir: vi.fn(),
  recentLogs: vi.fn(),
  kbStatus: vi.fn(),
  kbSetPython: vi.fn(),
  kbRead: vi.fn(),
  pythonEnvScan: vi.fn(),
  scriptDirGet: vi.fn(),
  scriptDirSet: vi.fn(),
  uiExtraGet: vi.fn(),
  uiExtraSet: vi.fn(),
  catiaMacroDirGet: vi.fn(),
  catiaMacroDirSet: vi.fn(),
  copyText: vi.fn(),
  confirmAction: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn(),
  applyTheme: vi.fn(),
  applyColorScheme: vi.fn(),
  toggleTopmost: vi.fn(),
  setDefaultFontSize: vi.fn(),
  setPageFontSize: vi.fn(),
  resetFontSizes: vi.fn(),
  dataRootView: vi.fn(),
  dataRootSet: vi.fn()
}))

vi.mock('../src/api/settings', () => ({
  settingsView: mocks.settingsView,
  saveUi: mocks.saveUi,
  resetUi: mocks.resetUi
}))
vi.mock('../src/api/maintenance', () => ({
  pathsView: mocks.pathsView,
  licenseStatus: mocks.licenseStatus,
  listBackups: mocks.listBackups,
  makeBackup: mocks.makeBackup,
  restoreBackup: mocks.restoreBackup,
  deleteBackup: mocks.deleteBackup,
  scanOrphans: mocks.scanOrphans,
  trashOrphan: mocks.trashOrphan,
  trashAllOrphans: mocks.trashAllOrphans,
  saveLicense: mocks.saveLicense,
  openDir: mocks.openDir,
  recentLogs: mocks.recentLogs
}))
vi.mock('../src/api/kb', () => ({
  kbStatus: mocks.kbStatus,
  kbSetPython: mocks.kbSetPython,
  kbRead: mocks.kbRead,
  pythonEnvScan: mocks.pythonEnvScan
}))
vi.mock('../src/api/uiExtra', () => ({
  scriptDirGet: mocks.scriptDirGet,
  scriptDirSet: mocks.scriptDirSet,
  uiExtraGet: mocks.uiExtraGet,
  uiExtraSet: mocks.uiExtraSet
}))
vi.mock('../src/api/catia', () => ({
  catiaMacroDirGet: mocks.catiaMacroDirGet,
  catiaMacroDirSet: mocks.catiaMacroDirSet
}))
vi.mock('../src/api/clipboard', () => ({ copyText: mocks.copyText }))
vi.mock('../src/api/system', () => ({
  dataRootView: mocks.dataRootView,
  dataRootSet: mocks.dataRootSet
}))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))
// store 里有 boot / ping 这类副作用，这里只留页面用到的那几个方法
vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({
    info: { version: '1.30.51' },
    dark: false,
    topmost: false,
    followCursor: false,
    applyTheme: mocks.applyTheme,
    applyColorScheme: mocks.applyColorScheme,
    toggleTopmost: mocks.toggleTopmost,
    fontSettings: { default: 13, pages: {} },
    setDefaultFontSize: mocks.setDefaultFontSize,
    setPageFontSize: mocks.setPageFontSize,
    resetFontSizes: mocks.resetFontSizes,
    toggleFollowCursor: vi.fn(),
    setStatus: vi.fn(),
    boot: vi.fn(),
    loadPageTools: vi.fn()
  })
}))

import SettingsView from '../src/views/SettingsView.vue'
import LookPane from '../src/components/settings/LookPane.vue'
import { RELEASES } from '../src/ui/releaseNotes'

const UI = {
  inputPaneVisible: true,
  windowTopmost: false,
  floatingBall: false,
  geometry: '',
  activeTool: 'parser',
  catalogSplit: 0.34,
  pickRatio: 0.3,
  parserInputWidth: 420,
  clipboardWatch: false,
  themeDark: false,
  colorScheme: 'blue',
  followCursor: false
}

function mountView() {
  return mount(SettingsView, { global: { plugins: [ElementPlus] } })
}

async function switchTab(wrapper: ReturnType<typeof mountView>, value: string) {
  await wrapper.find(`.nav-item[data-tab="${value}"]`).trigger('click')
  await nextTick()
  await flushPromises()
}

// vitest.config.ts 开了 `restoreMocks`：每个用例前会把实现一并还原，
// 所以默认返回值只能放在 beforeEach 里，写在模块顶层会被清空。
beforeEach(() => {
  mocks.settingsView.mockResolvedValue({
    ui: UI,
    order: [],
    checked: {},
    selected: [],
    enableDupCheck: true,
    autoAddHistory: false,
    limits: {
      splitMin: 0.15,
      splitMax: 0.85,
      pickMin: 0.1,
      pickMax: 0.6,
      inputMin: 240,
      inputMax: 900
    },
    configPath: 'C:/c/config.json',
    dataDir: 'C:/c/data'
  })
  mocks.pathsView.mockResolvedValue({
    baseDir: 'C:/c',
    configDir: 'C:/c/config',
    dataDir: 'C:/c/data',
    logsDir: 'C:/c/logs',
    backupsDir: 'C:/c/backups'
  })
  mocks.licenseStatus.mockResolvedValue({ machine: 'MACHINE-1', code: '', ok: true, hint: '已注册' })
  mocks.listBackups.mockResolvedValue([])
  mocks.kbStatus.mockResolvedValue({
    pythonPath: 'D:\\py\\python.exe',
    pythonExists: true,
    scriptPath: 'D:\\py\\read_current_admin.py',
    scriptExists: false
  })
  mocks.scriptDirGet.mockResolvedValue('D:\\py')
  mocks.uiExtraGet.mockResolvedValue(null)
  mocks.uiExtraSet.mockResolvedValue(undefined)
  mocks.catiaMacroDirGet.mockResolvedValue('')
  mocks.dataRootView.mockResolvedValue({
    currentRoot: 'C:/c',
    configuredRoot: null,
    bootstrapFile: 'C:/config/bootstrap.json',
    restartRequired: false,
    customizable: true,
    platform: 'windows'
  })
})

describe('设置页的分组', () => {
  it('默认停在外观与布局，看不到外部程序的项', async () => {
    const wrapper = mountView()
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain('深色主题')
    expect(text).toContain('布局比例')
    expect(text).toContain('字体大小')
    expect(text).toContain('默认字号')
    expect(text).toContain('数据工具台')
    expect(text).not.toContain('Python 解释器')
  })

  it('外部程序那一页把三条路径放在一起，并显示就位状态', async () => {
    const wrapper = mountView()
    await flushPromises()
    await switchTab(wrapper, 'paths')
    const text = wrapper.text()
    expect(text).toContain('Python 解释器')
    expect(text).toContain('脚本文件夹')
    expect(text).toContain('宏文件夹')
    // 解释器在、脚本不在 —— 两条各按自己的 exists 算，且标签带主语（不然会被读成在说文件夹）
    expect(text).toContain('解释器已就位')
    expect(text).toContain('脚本找不到')
    // 宏目录留空时要把回退值说出来
    expect(text).toContain('（跟脚本文件夹）')
  })

  it('外部程序：自动检索会把找到的 Python 与脚本文件夹填好并保存', async () => {
    mocks.pythonEnvScan.mockResolvedValue({
      searched: ['D:\\CarRe'],
      pythonPath: 'D:\\CarRe\\python-3.10.2\\python.exe',
      scriptDir: 'D:\\CarRe\\python-3.10.2',
      scriptCount: 3
    })
    mocks.kbSetPython.mockResolvedValue('D:\\CarRe\\python-3.10.2\\python.exe')
    mocks.scriptDirSet.mockResolvedValue('D:\\CarRe\\python-3.10.2')
    const wrapper = mountView()
    await flushPromises()
    await switchTab(wrapper, 'paths')
    const scanButton = wrapper.findAll('button').find((button) => button.text().includes('自动检索'))
    expect(scanButton).toBeTruthy()
    await scanButton!.trigger('click')
    await flushPromises()

    expect(mocks.kbSetPython).toHaveBeenCalledWith('D:\\CarRe\\python-3.10.2\\python.exe')
    expect(mocks.scriptDirSet).toHaveBeenCalledWith('D:\\CarRe\\python-3.10.2')
    expect(mocks.toastOk).toHaveBeenCalledWith(expect.stringContaining('脚本文件夹（3 个 .py）'))
  })

  it('外部程序：检索不到时给出明确提示，不改现有路径', async () => {
    mocks.pythonEnvScan.mockResolvedValue({
      searched: ['D:\\CarRe'],
      pythonPath: null,
      scriptDir: null,
      scriptCount: 0
    })
    const wrapper = mountView()
    await flushPromises()
    await switchTab(wrapper, 'paths')
    await wrapper
      .findAll('button')
      .find((button) => button.text().includes('自动检索'))!
      .trigger('click')
    await flushPromises()

    expect(mocks.kbSetPython).not.toHaveBeenCalled()
    expect(mocks.scriptDirSet).not.toHaveBeenCalled()
    expect(mocks.toastError).toHaveBeenCalledWith(expect.stringContaining('没在'), '自动检索')
  })

  it('宏目录的说明由纯逻辑拼，不在模板里拼字符串', async () => {
    mocks.catiaMacroDirGet.mockResolvedValueOnce('E:\\macros')
    const wrapper = mountView()
    await flushPromises()
    await switchTab(wrapper, 'paths')
    expect(wrapper.text()).toContain('E:\\macros')
    expect(wrapper.text()).not.toContain('（跟脚本文件夹）')
  })

  it('「恢复默认界面」只在外观页出现', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.find('.settings-top').text()).toContain('恢复默认界面')
    await switchTab(wrapper, 'data')
    expect(wrapper.find('.settings-top').text()).not.toContain('恢复默认界面')
  })

  it('线束颜色页能切到导线 / 线束图纸 / 图框 / 回路图四组', async () => {
    const wrapper = mountView()
    await flushPromises()
    await switchTab(wrapper, 'harness-colors')
    expect(wrapper.text()).toContain('导线颜色')
    expect(wrapper.text()).toContain('恢复本组默认')
    expect(wrapper.find('[data-color-tab="board"]').exists()).toBe(true)
    expect(wrapper.find('[data-color-tab="chrome"]').exists()).toBe(true)
    expect(wrapper.find('[data-color-tab="schematic"]').exists()).toBe(true)
    await wrapper.find('[data-color-tab="board"]').trigger('click')
    expect(wrapper.text()).toContain('浅色纸')
    expect(wrapper.text()).toContain('深色纸')
    expect(wrapper.text()).toContain('纸面')
  })

  it('更新说明页按双栏版本库展示版本列表与详情', async () => {
    const total = RELEASES.length
    const latest = RELEASES[0]!
    const wrapper = mountView()
    await flushPromises()
    await switchTab(wrapper, 'updates')
    expect(wrapper.text()).toContain('更新说明')
    expect(wrapper.find('.settings-top').classes()).toContain('updates-only')
    expect(wrapper.find('.settings-top .soft-pill').text()).toContain(String(total))
    expect(wrapper.find('.settings-top .ver-pill').text()).toContain(`当前版本 v${latest.version}`)
    expect(wrapper.find('.settings-top .search-box').exists()).toBe(false)
    expect(wrapper.find('.updates-pane .search-box').exists()).toBe(true)
    expect(wrapper.findAll('.version-item').length).toBe(total)
    expect(wrapper.find('.version-item.active .item-ver').text()).toBe(`v${latest.version}`)
    expect(wrapper.find('.release-detail .detail-ver').text()).toBe(`v${latest.version}`)
    expect(wrapper.find('.release-detail').text()).toContain(latest.title)

    const target = wrapper.findAll('.version-item').find((item) => item.text().includes('v1.30.47'))
    expect(target).toBeTruthy()
    await target!.trigger('click')
    expect(wrapper.find('.release-detail .detail-ver').text()).toBe('v1.30.47')
    expect(wrapper.find('.updates-pane').classes()).toContain('show-detail')

    await wrapper.find('.release-detail .back-btn').trigger('click')
    expect(wrapper.find('.updates-pane').classes()).not.toContain('show-detail')

    const fixChip = wrapper.findAll('.updates-pane .chip').find((chip) => chip.text().includes('修复'))
    expect(fixChip).toBeTruthy()
    await fixChip!.trigger('click')
    expect(wrapper.findAll('.version-item').length).toBeLessThan(total)

    // 筛选「修复」后从详情底部导航到不含修复的 v1.30.46：应自动清空筛选并留在详情页
    const fixVersion = wrapper.findAll('.version-item').find((item) => item.text().includes('v1.30.47'))
    expect(fixVersion).toBeTruthy()
    await fixVersion!.trigger('click')
    expect(wrapper.find('.updates-pane').classes()).toContain('show-detail')
    const older = wrapper.findAll('.release-detail .nav-btn')[1]!
    expect(older.text()).toContain('v1.30.46')
    await older.trigger('click')
    await nextTick()
    expect(wrapper.find('.release-detail .detail-ver').text()).toBe('v1.30.46')
    expect(wrapper.find('.updates-pane').classes()).toContain('show-detail')
    expect(wrapper.find('.updates-pane .chip.active').text()).toContain('全部')
    expect(wrapper.findAll('.version-item').length).toBe(total)
  })
})

describe('控件接线', () => {
  it('拨深色主题：saveUi 收到 themeDark，并把主题应用上去', async () => {
    mocks.saveUi.mockResolvedValue({ ...UI, themeDark: true })
    const wrapper = mountView()
    await flushPromises()
    wrapper.findAllComponents({ name: 'ElSwitch' })[0].vm.$emit('change', true)
    await flushPromises()
    expect(mocks.saveUi).toHaveBeenCalledWith({ themeDark: true })
    expect(mocks.applyTheme).toHaveBeenCalledWith(true)
  })

  it('点配色卡片：saveUi 收到 colorScheme，并把配色应用上去', async () => {
    mocks.saveUi.mockResolvedValue({ ...UI, colorScheme: 'teal' })
    const wrapper = mountView()
    await flushPromises()
    await wrapper.find('.scheme-card[aria-label="松石青"]').trigger('click')
    await flushPromises()
    expect(mocks.saveUi).toHaveBeenCalledWith({ colorScheme: 'teal' })
    expect(mocks.applyColorScheme).toHaveBeenCalledWith('teal')
  })

  it('深色主题开关跟随 store 的 dark（侧栏切换后设置页同步）', async () => {
    const look = mount(LookPane, {
      props: { dark: true, topmost: false, followCursor: false },
      global: { plugins: [ElementPlus] }
    })
    expect(look.findAllComponents({ name: 'ElSwitch' })[0].props('modelValue')).toBe(true)
    const view = readFileSync(join(process.cwd(), 'src/views/SettingsView.vue'), 'utf8')
    expect(view).toContain(':dark="app.dark"')
  })

  it('窗口置顶走 store 的 toggleTopmost（它才真的调 set_always_on_top）', async () => {
    const wrapper = mountView()
    await flushPromises()
    wrapper.findAllComponents({ name: 'ElSwitch' })[1].vm.$emit('change', true)
    await flushPromises()
    expect(mocks.toggleTopmost).toHaveBeenCalledTimes(1)
    expect(mocks.saveUi).not.toHaveBeenCalled()
  })

  it('滑杆显示当前值，松手才存', async () => {
    mocks.saveUi.mockResolvedValue({ ...UI, catalogSplit: 0.5 })
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.text()).toContain('34%')
    // 解析页改成 C 方案后输入栏固定 286px，宽度滑杆不再可调（只剩一句说明）
    expect(wrapper.text()).toContain('固定 286px')
    wrapper.findAllComponents({ name: 'ElSlider' })[0].vm.$emit('change', 0.5)
    await flushPromises()
    expect(mocks.saveUi).toHaveBeenCalledWith({ catalogSplit: 0.5 })
  })
})
