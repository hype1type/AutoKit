import { afterEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { nextTick } from 'vue'
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'

import AppSelect from '../src/components/common/AppSelect.vue'

const srcRoot = resolve(__dirname, '../src')

function vueFiles(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name)
    if (statSync(full).isDirectory()) vueFiles(full, out)
    else if (full.endsWith('.vue')) out.push(full)
  }
  return out
}

afterEach(() => {
  document.body.innerHTML = ''
})

describe('AppSelect：跨端浅色页面内下拉', () => {
  it('不渲染原生 select，点选项后回传 v-model 与 change', async () => {
    const wrapper = mount(AppSelect, {
      attachTo: document.body,
      props: { modelValue: 'a' },
      slots: {
        default: '<option value="a">甲</option><option value="b">乙</option>'
      }
    })

    expect(wrapper.find('select').exists()).toBe(false)
    const button = wrapper.find('button.app-select')
    expect(button.text()).toContain('甲')

    await button.trigger('click')
    const options = document.body.querySelectorAll<HTMLButtonElement>('.app-select-option')
    expect(options).toHaveLength(2)
    options[1].click()
    await nextTick()

    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual(['b'])
    expect((wrapper.emitted('change')?.[0]?.[0] as Event & { target: { value: string } }).target.value).toBe('b')
    expect(document.body.querySelector('.app-select-panel')).toBeNull()
    wrapper.unmount()
  })

  it('兼容 :value + @change 写法，并支持禁用态', async () => {
    const wrapper = mount(AppSelect, {
      attachTo: document.body,
      props: { value: 'x', disabled: true },
      slots: {
        default: '<option value="x">X</option><option value="y">Y</option>'
      }
    })

    const button = wrapper.find('button.app-select')
    expect(button.attributes('disabled')).toBeDefined()
    await button.trigger('click')
    expect(document.body.querySelector('.app-select-panel')).toBeNull()
    expect(wrapper.find('select').exists()).toBe(false)
    wrapper.unmount()

    const editable = mount(AppSelect, {
      props: { value: 'x' },
      slots: { default: '<option value="x">X</option><option value="y">Y</option>' }
    })
    await editable.find('button.app-select').trigger('click')
    document.body.querySelectorAll<HTMLButtonElement>('.app-select-option')[1].click()
    expect(editable.emitted('update:modelValue')?.[0]).toEqual(['y'])
    expect(
      (editable.emitted('change')?.[0]?.[0] as Event & { target: { value: string } }).target.value
    ).toBe('y')
    editable.unmount()
  })

  it('源码里不再出现原生 select / datalist，避免 Android 系统弹层回归', () => {
    const bad: string[] = []
    for (const file of vueFiles(srcRoot)) {
      const text = readFileSync(file, 'utf8')
      const template = text
        .replace(/<script\b[\s\S]*?<\/script>/gi, '')
        .replace(/<style\b[\s\S]*?<\/style>/gi, '')
        .replace(/<!--[\s\S]*?-->/g, '')
      const rel = relative(srcRoot, file).replaceAll('\\', '/')
      if (/<select(?=[\s>])/.test(template)) bad.push(`${rel}: <select>`)
      if (/<datalist(?=[\s>])/.test(template)) bad.push(`${rel}: <datalist>`)
    }
    expect(bad).toEqual([])
  })
})