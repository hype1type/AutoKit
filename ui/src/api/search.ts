/** 全库搜索接口（对应 carre-tauri 的 commands/search.rs）。 */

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
