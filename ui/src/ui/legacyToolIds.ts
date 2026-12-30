/**
 * 旧版工具 id / 界面配置键的兼容迁移。
 *
 * 接插件库曾用 `electric` 作为工具 id 和字号 / 目录折叠配置键；用户升级后
 * 本地仍存着旧键，启动时统一折算到新 id `connector_library`，不需要重新设置。
 */

const LEGACY_TOOL_IDS: Record<string, string> = {
  electric: 'connector_library'
}

/** 把旧工具 id 折算成当前工具 id；其它 id 原样返回。 */
export function normalizeToolId(id: string): string {
  return LEGACY_TOOL_IDS[id] ?? id
}

/** 迁移 `ui_extra.paneFolded` 里的旧工具键；新键已存在时优先新键。 */
export function migratePaneFolded(raw: Record<string, boolean>): Record<string, boolean> {
  const next: Record<string, boolean> = { ...raw }
  for (const [oldId, newId] of Object.entries(LEGACY_TOOL_IDS)) {
    if (!(oldId in next)) continue
    if (!(newId in next)) next[newId] = next[oldId]
    delete next[oldId]
  }
  return next
}
