import { computed, ref, type Ref } from 'vue'

import type { BoardModel, BoardNode } from '../ui/schematicBoard'
import { traceLogicalChain, traceWireChain } from '../ui/schematicBoardNets'
import type { BoardSelection } from '../ui/schematicBoardPick'

/**
 * 原理图画板的选中状态与走线追踪：
 * 节点 / 孔位 / 导线 / 网络聚焦都在这里维护，视图只负责接手势与排版。
 */
export function useBoardSelection(options: {
  model: () => BoardModel
  exporting: () => boolean
  visibleNodes: () => BoardNode[]
}) {
  const selection: Ref<BoardSelection> = ref(null)
  const selectedNodeKeys = ref<string[]>([])
  const focusNet = ref('')
  let suppressClick = false
  let suppressBlankClick = false

  const activeNet = computed(() => options.model().nets.find((net) => net.id === focusNet.value) ?? null)
  const focusWireIds = computed(() => new Set(activeNet.value?.wires ?? []))
  const focusNodeIds = computed(() => new Set(activeNet.value?.nodes ?? []))
  const selectedWireId = computed(() =>
    !options.exporting() && selection.value?.kind === 'wire' ? selection.value.id : ''
  )
  const selectedLogicalId = computed(() =>
    !options.exporting() && selection.value?.kind === 'logical' ? selection.value.id : ''
  )
  /** 选中线号后沿并接点追踪到最终孔位；导出时忽略临时选中，避免把高亮态带进纸面。 */
  const tracedChain = computed(() => {
    if (!selectedWireId.value) return null
    return traceWireChain(options.model().wires, selectedWireId.value)
  })
  const tracedWireIds = computed(() => new Set(tracedChain.value?.wireIds ?? []))
  const tracedSpliceKeys = computed(() => new Set(tracedChain.value?.spliceKeys ?? []))
  /** 选中逻辑导线后沿相同落点追踪整条显式逻辑链（仅逻辑导线之间）。 */
  const tracedLogicalIds = computed(
    () => new Set(selectedLogicalId.value ? traceLogicalChain(options.model().links, selectedLogicalId.value) : [])
  )

  function setSuppressClick(value: boolean): void {
    suppressClick = value
  }

  function markBlankGesture(): void {
    suppressBlankClick = true
    window.setTimeout(() => {
      suppressBlankClick = false
    }, 0)
  }

  function setNodeSelection(keys: string[], primary?: string): void {
    const unique = [...new Set(keys)]
    selectedNodeKeys.value = unique
    if (unique.length === 0) {
      if (selection.value?.kind === 'node') selection.value = null
      return
    }
    const key = primary && unique.includes(primary) ? primary : unique[unique.length - 1]
    selection.value = { kind: 'node', key }
  }

  function selectNode(key: string, event?: MouseEvent): void {
    if (suppressClick) {
      suppressClick = false
      return
    }
    if (event?.shiftKey) {
      const next = selectedNodeKeys.value.includes(key)
        ? selectedNodeKeys.value.filter((item) => item !== key)
        : [...selectedNodeKeys.value, key]
      setNodeSelection(next, key)
      return
    }
    setNodeSelection([key], key)
  }

  function selectWire(id: string): void {
    if (selection.value?.kind === 'wire' && selection.value.id === id) {
      selection.value = null
      return
    }
    focusNet.value = ''
    selectedNodeKeys.value = []
    selection.value = { kind: 'wire', id }
  }

  function selectLogical(id: string): void {
    if (selection.value?.kind === 'logical' && selection.value.id === id) {
      selection.value = null
      return
    }
    focusNet.value = ''
    selectedNodeKeys.value = []
    selection.value = { kind: 'logical', id }
  }

  function selectPin(key: string, pin: string): void {
    selectedNodeKeys.value = []
    selection.value = { kind: 'pin', key, pin }
  }

  function clearNodeSelection(): void {
    selection.value = null
    selectedNodeKeys.value = []
  }

  function clearSelectionOnBlank(): void {
    if (suppressBlankClick) {
      suppressBlankClick = false
      return
    }
    selection.value = null
    selectedNodeKeys.value = []
    focusNet.value = ''
  }

  function onPick(sel: BoardSelection): void {
    selection.value = sel
    if (sel?.kind === 'node') selectedNodeKeys.value = [sel.key]
    else selectedNodeKeys.value = []
  }

  function onSidePickNode(key: string): void {
    setNodeSelection([key], key)
  }

  function selectAll(): void {
    const keys = options.visibleNodes().map((node) => node.key)
    setNodeSelection(keys, keys[keys.length - 1])
  }

  function selectByKind(kind: string): void {
    if (!kind) return
    const keys = options.visibleNodes().filter((node) => node.kind === kind).map((node) => node.key)
    setNodeSelection(keys, keys[keys.length - 1])
  }

  function clearSelection(): void {
    selection.value = null
    selectedNodeKeys.value = []
    focusNet.value = ''
  }

  return {
    selection,
    selectedNodeKeys,
    focusNet,
    activeNet,
    focusWireIds,
    focusNodeIds,
    selectedWireId,
    selectedLogicalId,
    tracedChain,
    tracedWireIds,
    tracedSpliceKeys,
    tracedLogicalIds,
    setSuppressClick,
    markBlankGesture,
    setNodeSelection,
    selectNode,
    selectWire,
    selectLogical,
    selectPin,
    clearNodeSelection,
    clearSelectionOnBlank,
    onPick,
    onSidePickNode,
    selectAll,
    selectByKind,
    clearSelection
  }
}