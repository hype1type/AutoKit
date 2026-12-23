/**
 * 悬浮检查器：标题栏拖动、工作区边界限制、隐藏与恢复。
 */
import { mount } from '@vue/test-utils'
import { defineComponent, nextTick, ref } from 'vue'
import { describe, expect, it } from 'vitest'

import { useFloatingInspector } from '../src/composables/useFloatingInspector'

const Host = defineComponent({
  setup() {
    const hostRef = ref<HTMLElement | null>(null)
    const panelRef = ref<HTMLElement | null>(null)
    const api = useFloatingInspector({ hostRef, panelRef })
    return { ...api, hostRef, panelRef }
  },
  template: `
    <div ref="hostRef" class="host" style="position:relative;width:800px;height:600px">
      <aside v-show="!hidden" ref="panelRef" class="panel" :style="panelStyle">
        <header class="head" @pointerdown="startDrag">
          <strong>检查器</strong>
          <button class="hide" @click="hide">隐藏</button>
        </header>
        <div class="resize-left" @pointerdown="startResize($event, 'left')"></div>
        <div class="resize-right" @pointerdown="startResize($event, 'right')"></div>
      </aside>
      <button v-if="hidden" class="restore" @click="show">检查器</button>
    </div>
  `
})

function stubSize(el: Element, key: 'clientWidth' | 'clientHeight' | 'offsetWidth', value: number): void {
  Object.defineProperty(el, key, { value, configurable: true })
}

function pointer(type: string, x = 0, y = 0): MouseEvent {
  return new MouseEvent(type, { clientX: x, clientY: y, bubbles: true, cancelable: true })
}

describe('useFloatingInspector', () => {
  it('默认贴右；按住标题栏可拖动，并限制在工作区内；隐藏后可恢复', async () => {
    const wrapper = mount(Host)
    const host = wrapper.find('.host').element
    const panel = wrapper.find('.panel')
    stubSize(host, 'clientWidth', 800)
    stubSize(host, 'clientHeight', 600)
    stubSize(panel.element, 'offsetWidth', 340)
    // 尺寸生效后手动触发 resize 重新定位
    window.dispatchEvent(new Event('resize'))
    await nextTick()

    expect((panel.element as HTMLElement).style.left).toBe('450px')
    expect((panel.element as HTMLElement).style.top).toBe('10px')

    const head = wrapper.find('.head')
    head.element.dispatchEvent(pointer('pointerdown', 500, 20))
    window.dispatchEvent(pointer('pointermove', 380, 180))
    await nextTick()
    expect((panel.element as HTMLElement).style.left).toBe('330px')
    expect((panel.element as HTMLElement).style.top).toBe('170px')

    // 拖出左上角 / 右下角都被夹回可视范围
    window.dispatchEvent(pointer('pointermove', -2000, -2000))
    await nextTick()
    expect((panel.element as HTMLElement).style.left).toBe('8px')
    expect((panel.element as HTMLElement).style.top).toBe('8px')
    window.dispatchEvent(pointer('pointermove', 5000, 5000))
    await nextTick()
    expect((panel.element as HTMLElement).style.left).toBe('452px')
    expect((panel.element as HTMLElement).style.top).toBe('550px')
    window.dispatchEvent(pointer('pointerup', 5000, 5000))

    // 标题栏上的按钮不触发拖动
    const before = (panel.element as HTMLElement).style.left
    const hide = wrapper.find('.hide')
    hide.element.dispatchEvent(pointer('pointerdown', 600, 20))
    window.dispatchEvent(pointer('pointermove', 100, 100))
    await nextTick()
    expect((panel.element as HTMLElement).style.left).toBe(before)

    await hide.trigger('click')
    await nextTick()
    expect((panel.element as HTMLElement).style.display).toBe('none')
    const restore = wrapper.find('.restore')
    expect(restore.exists()).toBe(true)

    await restore.trigger('click')
    await nextTick()
    expect((panel.element as HTMLElement).style.display).toBe('')
    expect(wrapper.find('.restore').exists()).toBe(false)
    wrapper.unmount()
  })

  it('左右边缘可拖动调宽，并受最小 / 最大宽度和工作区限制', async () => {
    const wrapper = mount(Host)
    const host = wrapper.find('.host').element
    const panel = wrapper.find('.panel')
    stubSize(host, 'clientWidth', 1200)
    stubSize(host, 'clientHeight', 600)
    stubSize(panel.element, 'offsetWidth', 340)
    window.dispatchEvent(new Event('resize'))
    await nextTick()
    expect((panel.element as HTMLElement).style.left).toBe('850px')

    // 拖左边加宽：右边界不动，x 同时左移
    wrapper.find('.resize-left').element.dispatchEvent(pointer('pointerdown', 850, 200))
    window.dispatchEvent(pointer('pointermove', 750, 200))
    await nextTick()
    expect((panel.element as HTMLElement).style.width).toBe('440px')
    expect((panel.element as HTMLElement).style.left).toBe('750px')
    window.dispatchEvent(pointer('pointerup', 750, 200))

    // 先把面板挪到左边，再拖右边加宽：左边界不动
    const head = wrapper.find('.head')
    head.element.dispatchEvent(pointer('pointerdown', 900, 20))
    window.dispatchEvent(pointer('pointermove', 600, 20))
    window.dispatchEvent(pointer('pointerup', 600, 20))
    await nextTick()
    expect((panel.element as HTMLElement).style.left).toBe('450px')
    wrapper.find('.resize-right').element.dispatchEvent(pointer('pointerdown', 890, 200))
    window.dispatchEvent(pointer('pointermove', 990, 200))
    await nextTick()
    expect((panel.element as HTMLElement).style.width).toBe('540px')
    expect((panel.element as HTMLElement).style.left).toBe('450px')
    window.dispatchEvent(pointer('pointerup', 990, 200))

    // 拖得再宽也不超过 maxWidth（默认 760）与工作区边界
    wrapper.find('.resize-left').element.dispatchEvent(pointer('pointerdown', 450, 200))
    window.dispatchEvent(pointer('pointermove', -2000, 200))
    await nextTick()
    expect((panel.element as HTMLElement).style.width).toBe('760px')
    expect((panel.element as HTMLElement).style.left).toBe('230px')
    window.dispatchEvent(pointer('pointerup', -2000, 200))
    wrapper.unmount()
  })
})