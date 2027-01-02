/**
 * 读图高清层：放大后按当前可见区域从矢量内容重渲染，保证不糊；
 * 统一排队、丢弃过期请求，并用 LRU 缓存复用刚看过的区域。
 */
import { computed, ref, shallowRef, type Ref } from 'vue'

import type { PdfReaderPage, PdfReaderRect } from '../api/pdf'
import type { ReaderOccurrence } from '../ui/pdfReader'
import {
  READER_DETAIL_MIN_ZOOM,
  computeDetailRectFor,
  detailCoversViewport,
  detailStyleFor,
  occurrenceBox,
  readerDetailKey,
  readerDetailTarget
} from '../ui/pdfReaderDisplay'
import type { PdfReaderViewportApi } from './usePdfReaderViewport'
import { createPdfReaderDetailCache } from './usePdfReaderDetailCache'

export function usePdfReaderDetail(
  page: Ref<PdfReaderPage | null>,
  filePath: Ref<string>,
  viewport: PdfReaderViewportApi,
  basePixelWidth: Ref<number>
) {
  const detailBitmap = shallowRef<ImageBitmap | null>(null)
  const detailView = ref<PdfReaderRect | null>(null)
  let detailViewKey = ''
  let detailDensity = 0
  let detailSeq = 0
  let detailTimer: ReturnType<typeof setTimeout> | null = null
  let detailInFlight = false
  let detailPending = false
  const cache = createPdfReaderDetailCache()
  let focusSeq = 0

  const detailStyle = computed(() =>
    detailStyleFor(page.value, detailView.value, viewport.fitScale.value, viewport.zoom.value)
  )

  const detailKey = (meta: PdfReaderPage, rect: PdfReaderRect, targetW: number) =>
    readerDetailKey(meta.index, rect, targetW)

  const detailTarget = (meta: PdfReaderPage, rect: PdfReaderRect, zoomVal: number) =>
    readerDetailTarget(meta, rect, viewport.fitScale.value, zoomVal, basePixelWidth.value, window.devicePixelRatio || 1)

  const computeDetailRect = (): PdfReaderRect | null =>
    computeDetailRectFor(page.value, viewport.zoom.value, viewport.panX.value, viewport.panY.value,
      viewport.fitScale.value, viewport.viewportW.value, viewport.viewportH.value, window.devicePixelRatio || 1)

  function revokeDetailUrl(): void {
    const old = detailBitmap.value
    detailBitmap.value = null
    detailView.value = null
    detailViewKey = ''
    detailDensity = 0
    if (old) old.close()
  }

  function cancelDetailWork(): void {
    detailSeq += 1
    focusSeq += 1
    detailPending = false
    if (detailTimer) {
      clearTimeout(detailTimer)
      detailTimer = null
    }
    revokeDetailUrl()
  }

  function decodeDetailBitmap(blob: Blob): Promise<ImageBitmap | null> {
    return createImageBitmap(blob).catch(() => null)
  }

  function detailRequestStale(seq: number, meta: PdfReaderPage, path: string): boolean {
    return (
      seq !== detailSeq ||
      page.value !== meta ||
      filePath.value !== path ||
      viewport.zoom.value < READER_DETAIL_MIN_ZOOM
    )
  }

  function adoptDetailBitmap(bitmap: ImageBitmap, rect: PdfReaderRect, key: string, targetW: number): void {
    const old = detailBitmap.value
    detailBitmap.value = bitmap
    detailView.value = rect
    detailViewKey = key
    detailDensity = rect.w > 0 ? targetW / rect.w : 0
    if (old) old.close()
  }

  function cancelPendingFocus(): void {
    focusSeq += 1
  }

  const detailCoversCurrentViewport = (meta: PdfReaderPage, zoomVal: number): boolean =>
    detailCoversViewport(meta, zoomVal, detailView.value, detailDensity, viewport.fitScale.value,
      viewport.viewportW.value, viewport.viewportH.value, viewport.panX.value, viewport.panY.value,
      window.devicePixelRatio || 1)

  async function renderDetailImage(): Promise<void> {
    // 同一时间只跑一张高清图：上一张没渲染完时先把新请求记下来，
    // 完成后只按最新视口再画一次，避免连续缩放/拖动把 CPU 堆满。
    if (detailInFlight) {
      detailPending = true
      return
    }
    const meta = page.value
    const path = filePath.value
    if (!meta || !path) {
      cancelDetailWork()
      return
    }
    // 原地小幅平移时，旧高清层还完整盖住可见区，直接用，不重新走一遍矢量渲染。
    if (viewport.zoom.value >= READER_DETAIL_MIN_ZOOM && detailCoversCurrentViewport(meta, viewport.zoom.value)) {
      return
    }
    const rect = computeDetailRect()
    if (!rect) {
      // 缩回适应窗口：高清层撤掉，保留整页概览即可
      detailSeq += 1
      revokeDetailUrl()
      return
    }
    const { targetW, useful } = detailTarget(meta, rect, viewport.zoom.value)
    // 如果渲染出来并不比整页底图在这块区域更密，就不必多发一次渲染。
    if (!useful) {
      if (detailView.value) {
        detailSeq += 1
        revokeDetailUrl()
      }
      return
    }
    const key = detailKey(meta, rect, targetW)
    if (detailViewKey === key) return
    const cached = cache.read(key)
    if (cached) {
      const seq = ++detailSeq
      const bitmap = await decodeDetailBitmap(cached)
      if (!bitmap || detailRequestStale(seq, meta, path)) {
        bitmap?.close()
        return
      }
      adoptDetailBitmap(bitmap, rect, key, targetW)
      return
    }
    const seq = ++detailSeq
    detailInFlight = true
    try {
      // 按屏幕物理像素 1:1 重绘就够清楚；再往上加只会白等
      const loaded = await cache.queueLoad(
        path,
        meta,
        rect,
        targetW,
        () =>
          seq === detailSeq &&
          page.value === meta &&
          filePath.value === path &&
          viewport.zoom.value >= READER_DETAIL_MIN_ZOOM
      )
      if (
        !loaded ||
        seq !== detailSeq ||
        page.value !== meta ||
        filePath.value !== path ||
        viewport.zoom.value < READER_DETAIL_MIN_ZOOM
      ) {
        return
      }
      const bitmap = await decodeDetailBitmap(loaded.blob)
      if (!bitmap || detailRequestStale(seq, meta, path)) {
        bitmap?.close()
        return
      }
      adoptDetailBitmap(bitmap, rect, loaded.key, targetW)
    } catch {
      // 高清层失败不打断读图：整页底图还在，界面不弹错误打断操作
    } finally {
      detailInFlight = false
      if (detailPending) {
        detailPending = false
        scheduleDetailRender(30)
      }
    }
  }

  function scheduleDetailRender(delay = 220): void {
    if (detailTimer) clearTimeout(detailTimer)
    detailTimer = setTimeout(() => {
      detailTimer = null
      void renderDetailImage()
    }, delay)
  }

  async function focusOccurrence(occurrence: ReaderOccurrence | null, zoomIn = true): Promise<void> {
    const meta = page.value
    if (!meta || !occurrence) return
    const targetZoom = zoomIn && viewport.zoom.value < 1.8 ? 1.8 : viewport.zoom.value
    const scale = viewport.fitScale.value * targetZoom
    const dispW = meta.view.w * scale
    const dispH = meta.view.h * scale
    const r = occurrenceBox(occurrence.item.rect, occurrence.item.subtype)
    const cx = (r.x + r.w / 2 - meta.view.x) * scale
    const cy = (r.y + r.h / 2 - meta.view.y) * scale
    const targetPanX = dispW / 2 - cx
    const targetPanY = dispH / 2 - cy
    const seq = ++focusSeq
    const path = filePath.value
    const rect = computeDetailRectFor(meta, targetZoom, targetPanX, targetPanY,
      viewport.fitScale.value, viewport.viewportW.value, viewport.viewportH.value, window.devicePixelRatio || 1)
    let blob: Blob | null = null
    let key = ''
    let appliedW = 0
    // 先把目标视口的高清图渲染好再跳过去：跳过去的一帧就是清晰的，
    // 不会先露出被放大的低清整页底图再闪一下变清晰。
    if (rect && path) {
      const { targetW, useful } = detailTarget(meta, rect, targetZoom)
      if (useful) {
        appliedW = targetW
        key = detailKey(meta, rect, targetW)
        const cached = cache.read(key)
        if (cached) {
          blob = cached
        } else {
          try {
            const loaded = await cache.queueLoad(
              path,
              meta,
              rect,
              targetW,
              () => seq === focusSeq && page.value === meta && filePath.value === path
            )
            if (seq !== focusSeq || page.value !== meta || filePath.value !== path) return
            if (loaded) {
              blob = loaded.blob
              key = loaded.key
            }
          } catch {
            // 预渲染失败就退回原来的立即跳转 + 后台高清重绘
          }
        }
      }
    }
    const bitmap = blob ? await decodeDetailBitmap(blob) : null
    if (seq !== focusSeq || page.value !== meta || filePath.value !== path) {
      bitmap?.close()
      return
    }
    detailSeq += 1
    detailPending = false
    if (detailTimer) {
      clearTimeout(detailTimer)
      detailTimer = null
    }
    viewport.zoom.value = targetZoom
    viewport.panX.value = targetPanX
    viewport.panY.value = targetPanY
    if (bitmap && rect && key) {
      adoptDetailBitmap(bitmap, rect, key, appliedW)
    } else {
      revokeDetailUrl()
      scheduleDetailRender(0)
    }
  }

  function clearDetailCache(): void {
    cache.clear()
  }

  function dispose(): void {
    cancelDetailWork()
    clearDetailCache()
  }

  return {
    detailBitmap,
    detailStyle,
    scheduleDetailRender,
    cancelDetailWork,
    cancelPendingFocus,
    focusOccurrence,
    clearDetailCache,
    dispose
  }
}
