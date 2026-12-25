import { nextTick, type Ref } from 'vue'

import type { BoardModel, BoardNode } from '../ui/schematicBoard'
import type { BoardSearchHit } from '../ui/boardSearch'
import type { BoardSelection } from '../ui/schematicBoardPick'
import { edgeCenterPoint, nodeCenterPoint } from '../ui/boardGeometry'
import { panToCenter } from '../ui/boardMinimap'
import type { BoardGeometry, BoardPoint, BoardPositions } from '../ui/schematicBoardLayout'
import type { NetTableLayout } from '../ui/schematicBoardNetTable'
import type { LanesMode } from './useSchematicBoardLayout'

/**
 * 原理图画板的“定位”动作：搜索命中、网络聚焦、小地图 / 右键居中。
 * 只处理视图滚动与选中落点，不参与版面数据本身的计算。
 */
export function useBoardNavigation(options: {
  model: () => BoardModel
  isNetTable: () => boolean
  lanesMode: Ref<LanesMode>
  activePage: Ref<string>
  pageNodes: () => Set<string> | null
  selection: Ref<BoardSelection>
  selectedNodeKeys: Ref<string[]>
  focusNet: Ref<string>
  setNodeSelection: (keys: string[], primary?: string) => void
  geometry: () => BoardGeometry
  netLayout: () => NetTableLayout
  activeBounds: () => { width: number; height: number }
  zoom: Ref<number>
  pan: Ref<BoardPoint>
  stageSize: Ref<{ w: number; h: number }>
  measureStage: () => void
  nodeMap: () => Map<string, BoardNode>
  currentPositions: () => BoardPositions
}) {
  function centerOnPoint(point: BoardPoint): void {
    if (options.isNetTable()) return
    options.measureStage()
    options.pan.value = panToCenter(point, options.zoom.value, options.stageSize.value)
  }

  function nodeCenter(key: string): BoardPoint | null {
    return nodeCenterPoint(options.nodeMap().get(key), options.currentPositions()[key])
  }

  function centerNetRow(id: string): void {
    if (!options.isNetTable()) return
    const row = options.netLayout().rows.find((item) => item.net.id === id)
    if (!row) return
    options.measureStage()
    const { w, h } = options.stageSize.value
    const z = options.zoom.value
    const box = options.activeBounds()
    const rowH = row.height * z
    const y = rowH < h - 44 ? (h - rowH) / 2 - row.y * z : 14 - row.y * z
    options.pan.value = { x: (w - box.width * z) / 2, y }
  }

  function pickNet(id: string): void {
    options.focusNet.value = options.focusNet.value === id ? '' : id
    if (options.focusNet.value) {
      options.selection.value = null
      options.selectedNodeKeys.value = []
      if (options.isNetTable()) void nextTick(() => centerNetRow(options.focusNet.value))
    }
  }

  async function locateSearchHit(hit: BoardSearchHit): Promise<void> {
    if (options.isNetTable()) {
      options.lanesMode.value = 'lanes'
      await nextTick()
    }
    options.focusNet.value = ''
    if (hit.kind === 'node' || hit.kind === 'pin') {
      if (options.activePage.value && options.pageNodes() && !options.pageNodes()!.has(hit.id)) {
        options.activePage.value = ''
      }
      if (hit.kind === 'pin') {
        options.selectedNodeKeys.value = []
        options.selection.value = { kind: 'pin', key: hit.id, pin: hit.pin ?? '' }
      } else {
        options.setNodeSelection([hit.id], hit.id)
      }
      await nextTick()
      const center = nodeCenter(hit.id)
      if (center) centerOnPoint(center)
      return
    }
    if (hit.kind === 'wire') {
      const edge = options.geometry().wires.find((item) => item.kind === 'wire' && item.wireId === hit.id)
      if (edge && options.activePage.value && options.pageNodes()) {
        const nodes = options.pageNodes()!
        if (!nodes.has(edge.fromKey) || !nodes.has(edge.toKey)) options.activePage.value = ''
      }
      options.selectedNodeKeys.value = []
      options.selection.value = { kind: 'wire', id: hit.id }
      await nextTick()
      const routed = options.geometry().wires.find((item) => item.kind === 'wire' && item.wireId === hit.id) ?? edge
      if (routed) centerOnPoint(edgeCenterPoint(routed))
      return
    }
    const net = options.model().nets.find((item) => item.id === hit.id)
    if (!net) return
    if (options.isNetTable()) {
      options.selection.value = null
      options.selectedNodeKeys.value = []
      options.focusNet.value = hit.id
      await nextTick()
      centerNetRow(hit.id)
      return
    }
    if (options.activePage.value && options.pageNodes() && net.nodes.some((key) => !options.pageNodes()!.has(key))) {
      options.activePage.value = ''
    }
    options.selection.value = null
    options.selectedNodeKeys.value = []
    options.focusNet.value = hit.id
    await nextTick()
    const points = net.nodes.map(nodeCenter).filter((point): point is BoardPoint => point !== null)
    if (points.length > 0) {
      const xs = points.map((point) => point.x)
      const ys = points.map((point) => point.y)
      centerOnPoint({
        x: (Math.min(...xs) + Math.max(...xs)) / 2,
        y: (Math.min(...ys) + Math.max(...ys)) / 2
      })
    }
  }

  return { centerOnPoint, nodeCenter, centerNetRow, pickNet, locateSearchHit }
}