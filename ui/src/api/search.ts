/**
 * 目录 + 数据页的搜索接口（对应 carre-tauri 的 commands/search.rs）。
 *
 * 接插件库与线束不在后端搜：它们的索引要读盘（导线分片），每次敲字重建一遍就是
 * 几百毫秒一次延迟。那两类由对话框取一次快照、本地过滤（`ui/crossSearch.ts`）。
 */

import { call } from './ipc'

export interface FindHit {
  /** `catalog` / `page` */
  kind: 'catalog' | 'page'
  /** 目录命中时为空；页面命中时是页面名。 */
  page: string
  /** 目录命中时是编号；页面命中时是条目 id。 */
  entry: string
  title: string
  field: string
  line: string
}

export const find = (keyword: string, limit?: number) =>
  call<FindHit[]>('find_all', { keyword, limit: limit ?? null })
