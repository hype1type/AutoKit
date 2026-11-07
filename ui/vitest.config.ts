/**
 * 前端单测配置（vitest）。
 *
 * 与 `vite.config.ts` 分开是有意的：那份是**打包**配置（base、chunk 上限、
 * chrome105 目标），测试不需要也不该受这些约束；这里只关心「怎么把 TS/Vue 跑起来」。
 *
 * 环境用 jsdom：被测的几块逻辑要么碰 `URL.createObjectURL`（blobUrl），
 * 要么碰 `document.activeElement`（hotkeys），纯 node 环境跑不了。
 */
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [vue()],
  test: {
    environment: 'jsdom',
    include: ['tests/**/*.test.ts'],
    // 每个用例都从干净的 mock 开始，避免上一个用例的 spy 漏到下一个
    restoreMocks: true
  }
})
