/**
 * 走向图文字避让的对外入口。
 *
 * 几何规则（折线、文字度量、碰撞）在 `routeGeometry.ts`，落位算法在
 * `routePlacement.ts`；这里只做聚合导出，调用方不用关心内部怎么拆。
 */
export * from './routeGeometry'
export * from './routePlacement'
