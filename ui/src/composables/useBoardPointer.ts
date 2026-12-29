import { computed, ref, type Ref } from 'vue'

import type { BoardNode } from '../ui/schematicBoard'
import type { BoardSelection } from '../ui/schematicBoardPick'
import type { BoardGeometry, BoardPoint, BoardPositions, RenderedBoardEdge } from '../ui/schematicBoardLayout'
import { useBoardDrag } from './useBoardDrag'
import { useBoardMarquee } from './useBoardMarquee'

/**
 * 原理图画板的指针交互：节点拖动、框选、空白平移，以及拖动期间的连线冻结。
 * 键鼠生命周期由工作台管理，这里只负责 pointer 手势到位置更新的转换。
 */
export function useBoardPointer(options: {
  stage: () => HTMLElement | null
  marqueeBox: () => HTMLElement | null
  zoom: Ref<number>
  pan: Ref<BoardPoint>
  setPan: (next: BoardPoint) => void
  geometry: () => BoardGeometry
  pageNodes: () => Set<string> | null
  visibleNodes: () => BoardNode[]
  currentPositions: () => BoardPositions
  selection: Ref<BoardSelection>
  selectedNodeKeys: Ref<string[]>
  lockedSet: () => Set<string>
  setNodeSelection: (keys: string[], primary?: string) => void
  setSuppressClick: (value: boolean) => void
  markBlankGesture: () => void
  applyDragPositions: (updates: Record<string, BoardPoint>) => void
  tracedWireIds: () => Set<string>
  tracedLogicalIds: () => Set<string>
  isNetTable: () => boolean
  startPan: (event: PointerEvent) => void
}) {
  const dragFrozenEdges = ref<Map<string, RenderedBoardEdge> | null>(null)

  function beginDragSnapshot(): void {
    dragFrozenEdges.value = new Map(options.geometry().wires.map((edge) => [edge.key, edge]))
    options.setSuppressClick(true)
  }

  function finishDrag(updates: Record<string, BoardPoint>): void {
    options.applyDragPositions(updates)
    dragFrozenEdges.value = null
    window.setTimeout(() => {
      options.setSuppressClick(false)
    }, 0)
  }

  const { draggingKeys, guides, begin: beginNodeDrag, cancel: cancelNodeDrag } = useBoardDrag({
    zoom: () => options.zoom.value,
    pan: () => options.pan.value,
    setPan: options.setPan,
    stage: options.stage,
    nodes: options.visibleNodes,
    positions: options.currentPositions,
    onBegin: () => beginDragSnapshot(),
    onPreview: (updates: Record<string, BoardPoint>) => options.applyDragPositions(updates),
    onFinish: (updates: Record<string, BoardPoint>) => finishDrag(updates)
  })
  const dragKeySet = computed(() => new Set(draggingKeys.value))
  const pageWires = computed(() => {
    const frozen = dragFrozenEdges.value
    const keys = dragKeySet.value
    const traced = options.tracedWireIds()
    const tracedLogical = options.tracedLogicalIds()
    const routed = options.geometry().wires.map((edge) => {
      // 选中线号/逻辑导线时，整条追踪通路都要实时重算：即使拖的是路径中间/旁侧的接插件，
      // 也不能用拖动快照冻结，否则线会停在旧路径上直到松手。
      const live =
        keys.has(edge.fromKey) ||
        keys.has(edge.toKey) ||
        traced.has(edge.wireId) ||
        (edge.kind === 'logical' && tracedLogical.has(edge.wireId))
      if (!frozen || keys.size === 0 || live) return edge
      return frozen.get(edge.key) ?? edge
    })
    const nodes = options.pageNodes()
    return nodes === null
      ? routed
      : routed.filter((edge) => nodes.has(edge.fromKey) && nodes.has(edge.toKey))
  })

  const { marqueeMode, start: startMarquee, cancel: cancelMarquee } = useBoardMarquee({
    stage: options.stage,
    marqueeBox: options.marqueeBox,
    zoom: () => options.zoom.value,
    pan: () => options.pan.value,
    nodes: options.visibleNodes,
    positions: options.currentPositions,
    selectedKeys: () => options.selectedNodeKeys.value,
    setSelection: (keys, primary) => options.setNodeSelection(keys, primary),
    onBlankGesture: options.markBlankGesture
  })

  // 空白拖动平移 / Shift 或框选模式下拖出选框
  function onStagePointerDown(event: PointerEvent): void {
    if (event.button === 1) {
      options.startPan(event)
      return
    }
    if (event.button !== 0) return
    if (!options.isNetTable() && (marqueeMode.value || event.shiftKey)) startMarquee(event)
    else options.startPan(event)
  }

  function startNodeDrag(event: PointerEvent, key: string): void {
    if (event.button !== 0) return
    let keys: string[]
    if (event.shiftKey) {
      keys = options.selectedNodeKeys.value.includes(key) ? [...options.selectedNodeKeys.value] : [key]
    } else if (options.selectedNodeKeys.value.includes(key)) {
      keys = [...options.selectedNodeKeys.value]
    } else if (options.selection.value?.kind === 'wire' || options.selection.value?.kind === 'logical') {
      // 选中线号/逻辑导线后拖动接插件时保留追踪：只把被拖节点记入选择，不覆盖当前选中态，
      // 这样连接线不会在 pointerdown 时被 nodes 选择顶掉，路径随节点位置实时重算。
      options.selectedNodeKeys.value = [key]
      keys = [key]
    } else {
      options.setNodeSelection([key], key)
      keys = [key]
    }
    options.setSuppressClick(false)
    const movable = keys.filter((key) => !options.lockedSet().has(key))
    if (movable.length === 0) return
    beginNodeDrag(event, movable)
  }

  return {
    draggingKeys,
    guides,
    marqueeMode,
    pageWires,
    onStagePointerDown,
    startNodeDrag,
    cancelNodeDrag,
    cancelMarquee
  }
}