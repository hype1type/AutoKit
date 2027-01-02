/**
 * 把系统文件选择器返回的路径交给 PDF 后端前，先处理 Android 的 content:// URI。
 *
 * Android 的 ACTION_GET_CONTENT 只给 content://，std::fs 与 PDF 渲染库都打不开；
 * 由 Kotlin 侧 ContentResolver 复制到应用私有目录，返回真实路径。桌面路径与
 * 已经是真实路径的历史记录保持原样。
 */
export async function resolvePdfSource(
  path: string,
  stageContentUri: (uri: string) => Promise<string>
): Promise<string> {
  return path.startsWith('content://') ? await stageContentUri(path) : path
}
