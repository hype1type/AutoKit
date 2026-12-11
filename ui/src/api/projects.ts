/**
 * 项目接口（对应 carre-tauri 的 commands/harness/project.rs）。
 *
 * 项目是电气数据的隔离单位：线束、器件、电源分配都挂在某个项目下，
 * 项目之间不共用任何文件。所以**这一层是电气模块的入口** ——
 * 没有项目时，线束清单 / 反查 / 回路图 / 电源接地都不该打开。
 *
 * 业务规则（代号唯一、派生换 id、删项目进回收站）全在
 * `carre_core::harness::project` 里，这里只做序列化边界。
 */

import { call } from './ipc'

/** 一个项目 + 它的数据规模（条数是后端现算的）。 */
export interface ProjectRow {
  /** 内部 id（`p-0001`），永不改 —— 目录名就是它。 */
  id: string
  /** 代号（`P01`），显示用，可改。 */
  code: string
  name: string
  note: string
  /** 建立日期。 */
  created: string
  /** 本项目有几条线束。 */
  harnesses: number
  /** 本项目有几个器件。 */
  devices: number
}

/** 项目下拉要的全部。 */
export interface ProjectsDoc {
  projects: ProjectRow[]
  /** 启动检查出来的问题（线束 id 跨项目重复）。空 = 没事。 */
  problems: string[]
}

/** 列项目（后端顺手做一次旧布局迁移，幂等）。 */
export const listProjects = () => call<ProjectsDoc>('harness_projects')

/**
 * 建项目。`from` 非空 = 从那个项目**派生**（复制 + 换 id）。
 *
 * 派生不是「共享」：复制过去以后两个项目各改各的。允许共享的话，
 * B 项目改一处 A 项目跟着变 —— 那是比缺项目更严重的污染。
 */
export const createProject = (code: string, name: string, note = '', from = '') =>
  call<ProjectsDoc>('harness_project_create', { code, name, note, from })

/** 改代号 / 名称 / 备注（id 不可改）。 */
export const saveProject = (row: ProjectRow) => call<ProjectsDoc>('harness_project_save', { row })

/** 删项目：整个目录进 `harness/.trash/`，不真删。 */
export const deleteProject = (id: string) => call<ProjectsDoc>('harness_project_delete', { id })
