/**
 * 「知识工程读取」：跑本机 Python 脚本连 CATIA，把每个 CATPart 的知识工程参数读回来。
 *
 * 脚本与解释器同目录（`read_current_admin.py`），路径在「设置 → 知识工程」里配。
 */
import { call } from './ipc'

/** 现在用的解释器 / 脚本路径与是否就位。 */
export interface KbStatus {
  pythonPath: string
  pythonExists: boolean
  scriptPath: string
  scriptExists: boolean
}

export const kbStatus = () => call<KbStatus>('kb_status')

/** 设定解释器路径（后端会先校验文件存在）。 */
export const kbSetPython = (path: string) => call<string>('kb_set_python', { path })

/** 自动检索当前目录的结果（找不到的项为 null）。 */
export interface PythonEnvScan {
  searched: string[]
  pythonPath: string | null
  scriptDir: string | null
  scriptCount: number
}

/** 扫描程序目录 / 当前目录里的 python.exe，以及数据目录下的 .py 脚本文件夹。 */
export const pythonEnvScan = () => call<PythonEnvScan>('python_env_scan')

/** 一个 CATPart 读回来的知识工程参数。 */
export interface KbPart {
  fileName: string
  fullPath: string | null
  parameterCount: number
  /** 参数名 → 值（值都是字符串，比如 `"D": "5mm"`）。 */
  parameters: Record<string, string>
}

export interface KbSkipped {
  fileName: string
  reason: string
}

export interface KbWarning {
  fileName: string
  message: string
}

export interface KbSnapshot {
  documentCount: number
  activeDocument: string | null
  parts: KbPart[]
  skipped: KbSkipped[]
  warnings: KbWarning[]
}

/** 手动读一次（连的是**当前已打开**的 CATIA）。 */
export const kbRead = () => call<KbSnapshot>('kb_read')

/** 跑「脚本目录」里的任意脚本（模板块「脚本」用），返回 stdout。 */
export const runScript = (script: string, args: string[]) =>
  call<string>('run_script', { script, args })