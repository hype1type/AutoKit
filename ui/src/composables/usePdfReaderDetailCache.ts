/**
 * 读图高清层的渲染缓存与单通道队列：同时只跑一张，按 LRU 复用刚看过的区域。
 */
import { pdfReaderRender, type PdfReaderPage, type PdfReaderRect } from '../api/pdf'
import { READER_DETAIL_CACHE_MAX, readerDetailKey } from '../ui/pdfReaderDisplay'

export function createPdfReaderDetailCache() {
  const cache = new Map<string, Blob>()
  let queue: Promise<void> = Promise.resolve()

  function read(key: string): Blob | null {
    const blob = cache.get(key)
    if (!blob) return null
    // 命中的挪到末尾，淘汰时先丢最久没用的
    cache.delete(key)
    cache.set(key, blob)
    return blob
  }

  function write(key: string, blob: Blob): void {
    cache.set(key, blob)
    while (cache.size > READER_DETAIL_CACHE_MAX) {
      const first = cache.keys().next().value
      if (first === undefined) break
      cache.delete(first)
    }
  }

  async function load(
    path: string,
    meta: PdfReaderPage,
    rect: PdfReaderRect,
    targetW: number
  ): Promise<{ blob: Blob; key: string }> {
    const key = readerDetailKey(meta.index, rect, targetW)
    const cached = read(key)
    if (cached) return { blob: cached, key }
    const buf = await pdfReaderRender(path, meta.index, rect, targetW)
    const blob = new Blob([buf], { type: 'image/png' })
    write(key, blob)
    return { blob, key }
  }

  /**
   * 高清渲染统一排队：一次只跑一张，避免连续点条目 / 拖动时并发堆满 CPU。
   * `shouldRun` 在真正开始渲染前再查一次，过期的排队请求直接丢弃。
   */
  function queueLoad(
    path: string,
    meta: PdfReaderPage,
    rect: PdfReaderRect,
    targetW: number,
    shouldRun: () => boolean
  ): Promise<{ blob: Blob; key: string } | null> {
    const run = queue.then(async () => {
      if (!shouldRun()) return null
      return await load(path, meta, rect, targetW)
    })
    queue = run.then(
      () => undefined,
      () => undefined
    )
    return run
  }

  function clear(): void {
    cache.clear()
  }

  return { read, write, load, queueLoad, clear }
}
