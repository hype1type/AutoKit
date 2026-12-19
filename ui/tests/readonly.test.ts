import { describe, expect, test } from 'vitest'

import {
  READONLY_ALLOW_ATTR,
  blockedFloatingValueOf,
  blockedInputAffixOf,
  blockedValueControlOf,
  controlLabel,
  inReadonlyAllowArea,
  isAllowedNativeControl,
  isBlockedEditable,
  isReadonlyButtonBlocked,
  isSearchLikeInput
} from '../src/ui/readonly'

function html(markup: string): HTMLElement {
  const host = document.createElement('div')
  host.innerHTML = markup
  document.body.appendChild(host)
  return host
}

describe('只读模式：搜索框判定', () => {
  test('按 placeholder / aria-label / title 识别搜索筛选框', () => {
    expect(isSearchLikeInput({ type: 'search' })).toBe(true)
    expect(isSearchLikeInput({ placeholder: '搜索编号' })).toBe(true)
    expect(isSearchLikeInput({ ariaLabel: '筛选分类' })).toBe(true)
    expect(isSearchLikeInput({ title: 'Filter rows' })).toBe(true)
    expect(isSearchLikeInput({ placeholder: '零件名称' })).toBe(false)
    expect(isSearchLikeInput({})).toBe(false)
  })
})

describe('只读模式：按钮文案判定', () => {
  test('写操作按钮 / 菜单项一律拦下', () => {
    for (const label of [
      '保存',
      '＋ 新增器件',
      '删除这一页…',
      '编辑条目',
      '导入 JSON…',
      '清空',
      '设为当前',
      '切换当前',
      '绑定端口',
      '取消绑定',
      '移出选型夹',
      '并成一组',
      '各自拆成单条',
      '组内去重…',
      '上移一位',
      '新建分组…',
      '重命名分组…'
    ]) {
      expect(isReadonlyButtonBlocked(label), label).toBe(true)
    }
  })

  test('查看 / 搜索 / 导出 / 取消 这些安全动作放行', () => {
    for (const label of [
      '设置',
      '去设置',
      '取消',
      '关闭',
      '刷新',
      '查看',
      '预览',
      '搜索',
      '查询',
      '筛选',
      '导出 JSON…',
      '复制编号',
      '全部展开',
      '上一页',
      '折叠',
      '清空筛选',
      '重置筛选'
    ]) {
      expect(isReadonlyButtonBlocked(label), label).toBe(false)
    }
  })

  test('设置页的「保存注册码」是例外', () => {
    expect(isReadonlyButtonBlocked('保存注册码')).toBe(false)
    expect(isReadonlyButtonBlocked(' 保 存 注 册 码 ')).toBe(false)
    expect(isReadonlyButtonBlocked('保存')).toBe(true)
  })

  test('空文案不拦', () => {
    expect(isReadonlyButtonBlocked('')).toBe(false)
    expect(isReadonlyButtonBlocked('   ')).toBe(false)
  })
})

describe('只读模式：DOM 控件判定', () => {
  test('放行区域内的输入框和按钮都可以操作', () => {
    const host = html(
      `<div ${READONLY_ALLOW_ATTR}><input id="code" placeholder="注册码" /><button id="save">保存注册码</button></div>`
    )
    const input = host.querySelector<HTMLInputElement>('#code')!
    const button = host.querySelector<HTMLButtonElement>('#save')!
    expect(inReadonlyAllowArea(input)).toBe(true)
    expect(isAllowedNativeControl(input)).toBe(true)
    expect(isBlockedEditable(input)).toBe(false)
    expect(inReadonlyAllowArea(button)).toBe(true)
    host.remove()
  })

  test('搜索框可以输入，普通输入框和 checkbox 锁住', () => {
    const host = html(
      `
        <input id="search" placeholder="搜索编号" />
        <input id="plain" placeholder="零件名称" />
        <input id="check" type="checkbox" />
        <input id="file" type="file" />
        <textarea id="memo"></textarea>
      `
    )
    const search = host.querySelector<HTMLInputElement>('#search')!
    const plain = host.querySelector<HTMLInputElement>('#plain')!
    const check = host.querySelector<HTMLInputElement>('#check')!
    const file = host.querySelector<HTMLInputElement>('#file')!
    const memo = host.querySelector<HTMLTextAreaElement>('#memo')!
    expect(isAllowedNativeControl(search)).toBe(true)
    expect(isBlockedEditable(search)).toBe(false)
    expect(isBlockedEditable(plain)).toBe(true)
    expect(isAllowedNativeControl(check)).toBe(false)
    expect(isBlockedEditable(check)).toBe(true)
    expect(isBlockedEditable(file)).toBe(true)
    expect(isBlockedEditable(memo)).toBe(true)
    host.remove()
  })

  test('Element Plus 控件（含 radio-button）整块拦住', () => {
    const host = html(
      `
        <div id="select" class="el-select"><div class="el-select__wrapper"><input /></div></div>
        <label id="radio" class="el-radio-button"><input type="radio" /></label>
        <div id="plain" class="card"></div>
      `
    )
    expect(blockedValueControlOf(host.querySelector('#select'))).not.toBeNull()
    expect(blockedValueControlOf(host.querySelector('#radio'))).not.toBeNull()
    expect(blockedValueControlOf(host.querySelector('#plain'))).toBeNull()
    host.remove()
  })

  test('下拉选项弹层拦住', () => {
    const host = html(`<ul><li id="opt" class="el-select-dropdown__item">插件 A</li></ul>`)
    expect(blockedFloatingValueOf(host.querySelector('#opt'))).not.toBeNull()
    host.remove()
  })

  test('普通输入框的清除按钮要拦，搜索框的清除按钮放行', () => {
    const host = html(
      `
        <div class="el-input">
          <input id="plain" placeholder="名称" />
          <span id="clear-plain" class="el-input__suffix"><i>×</i></span>
        </div>
        <div class="el-input">
          <input id="search" placeholder="搜索" />
          <span id="clear-search" class="el-input__suffix"><i>×</i></span>
        </div>
      `
    )
    expect(blockedInputAffixOf(host.querySelector('#clear-plain'))).not.toBeNull()
    expect(blockedInputAffixOf(host.querySelector('#clear-search'))).toBeNull()
    host.remove()
  })

  test('按钮文案会合并正文、title 和 aria-label', () => {
    const host = html(`<button id="b" title="删除联动" aria-label="移除这一条">×</button>`)
    const button = host.querySelector('#b')!
    const label = controlLabel(button)
    expect(label).toContain('删除联动')
    expect(label).toContain('移除这一条')
    expect(isReadonlyButtonBlocked(label)).toBe(true)
    host.remove()
  })
})