/**
 * 原理图绘制模式接口（对应 carre-tauri 的 commands/schematic_editor.rs）。
 *
 * 图纸读写、网络校验、回写差异与事务回写都在后端；前端只编辑结构化图纸文档。
 */
import { call } from './ipc'
import { harnessProject } from './harness'

export type SchematicPaper = 'A3-landscape' | 'A3-portrait'
export type NodeRotation = 0 | 90 | 180 | 270

export interface SchematicPoint {
  x: number
  y: number
}

export interface SchematicTitleBlock {
  title: string
  number: string
  version: string
  designer: string
  checker: string
  approver: string
  date: string
}

export interface SchematicNode {
  id: string
  symbolId: string
  kind: string
  ref: string
  name: string
  model: string
  remark: string
  x: number
  y: number
  rotation: number
  mirror: boolean
  pins: string[]
  pinBindings: Record<string, string>
}

export interface WireEnd {
  nodeId: string
  pinId: string
}

export interface SchematicWire {
  id: string
  from: WireEnd
  to: WireEnd
  points: SchematicPoint[]
  net: string
  style: string
}

export interface SchematicJunction {
  id: string
  x: number
  y: number
}

export interface SchematicNetLabel {
  id: string
  wireId: string
  text: string
}

export interface SchematicAnnotation {
  id: string
  text: string
  x: number
  y: number
}

export interface SchematicBindings {
  nodes: Record<string, string>
  pins: Record<string, string>
  wires: Record<string, string>
}

export interface SchematicPage {
  id: string
  projectId: string
  harnessId: string
  name: string
  paper: SchematicPaper
  titleBlock: SchematicTitleBlock
  nodes: SchematicNode[]
  wires: SchematicWire[]
  junctions: SchematicJunction[]
  netLabels: SchematicNetLabel[]
  annotations: SchematicAnnotation[]
  bindings: SchematicBindings
  updatedAt: string
}

export interface SchematicPageSummary {
  id: string
  projectId: string
  harnessId: string
  name: string
  paper: SchematicPaper
  updatedAt: string
  nodeCount: number
  wireCount: number
  bound: boolean
}

export interface WritebackDeviceChange {
  nodeId: string
  ref: string
  name: string
  action: 'create' | 'update' | 'unchanged' | string
  deviceId: string
  detail: string
}

export interface WritebackWireChange {
  key: string
  code: string
  action: 'create' | 'update' | 'unchanged' | 'delete' | string
  logicalWireId: string
  fromDevice: string
  fromPort: string
  toDevice: string
  toPort: string
  net: string
  detail: string
}

export interface WritebackPreview {
  devices: WritebackDeviceChange[]
  wires: WritebackWireChange[]
  warnings: string[]
  errors: string[]
}

function editorCall<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const project = harnessProject()
  if (!project) {
    return Promise.reject('还没有选中项目：先在标题栏选一个项目')
  }
  return call<T>(cmd, { project, ...args })
}

export const listSchematicPages = () =>
  editorCall<SchematicPageSummary[]>('schematic_editor_list')

export const loadSchematicPage = (id: string) =>
  editorCall<SchematicPage>('schematic_editor_load', { id })

export const saveSchematicPage = (page: SchematicPage) =>
  editorCall<SchematicPage>('schematic_editor_save', { page })

export const deleteSchematicPage = (id: string) =>
  editorCall<boolean>('schematic_editor_delete', { id })

export const previewSchematicWriteback = (page: SchematicPage) =>
  editorCall<WritebackPreview>('schematic_editor_preview_writeback', { page })

export const applySchematicWriteback = (page: SchematicPage) =>
  editorCall<SchematicPage>('schematic_editor_apply_writeback', { page })