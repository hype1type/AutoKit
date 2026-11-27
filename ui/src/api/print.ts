/** 条目页导出 PDF（`commands/print.rs`）。 */
import { call } from './ipc'

/**
 * 把当前窗口的内容打成 PDF，写到 `path`。
 *
 * 调用前前端必须已经切到打印视图 —— 后端点的时候页面是什么样，PDF 就是什么样
 * （它用的是 print media，`@media print` 里藏掉的东西不会上纸）。
 */
export const printPagePdf = (path: string) => call<void>('page_print_pdf', { path })
