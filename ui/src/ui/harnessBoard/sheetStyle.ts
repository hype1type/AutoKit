/**
 * 导出 HTML 的样式表：顶栏、左右双栏、图纸查看器、右栏明细、窄屏堆叠与打印。
 * 单独成文件，免得 sheetHtml.ts 超出纯函数 400 行上限。
 *
 * 图面语义色（纸底、图框、图例符号、导线样例）从领域颜色取，设置页改完导出跟着变；
 * 工作区界面的灰阶仍留在样式表里（那是查看器外壳，不是图纸本身）。
 */
import { wireColorHex, domainColors } from '../domainColors'
import { paletteFor } from './boardPalette'

export function sheetCss(): string {
  const pal = paletteFor(false)
  const chrome = domainColors.chrome.light
  return `
  :root {
    color-scheme: light;
    --sheet-bg: ${pal.sheet};
    --chrome-panel: ${chrome.panel};
    --chrome-border: ${chrome.border};
    --chrome-ink: ${pal.ink};
    --chrome-muted: ${pal.muted};
    --chrome-splice: ${pal.splice};
    --chrome-ground: ${chrome.ground};
    --chrome-info: ${pal.info};
    --wire-blue: ${wireColorHex('蓝')};
    --wire-red: ${wireColorHex('红')};
    --radius-micro: 4px;
    --radius-control: 6px;
    --radius-panel: 12px;
    --radius-pill: 999px;
    --shadow-sm: 0 1px 2px rgba(31, 36, 48, 0.04);
    --shadow-md: 0 2px 8px rgba(20, 22, 26, 0.08);
    --shadow-lg: 0 12px 34px rgba(31, 36, 48, 0.14), 0 2px 8px rgba(31, 36, 48, 0.06);
  }
  * { box-sizing: border-box; }
  html, body { height: 100%; }
  body {
    margin: 0; background: #eef1f5; color: #1f2430; overflow: hidden;
    font: 12px/1.55 "Microsoft YaHei", "PingFang SC", "Noto Sans CJK SC", sans-serif;
    display: flex; flex-direction: column;
  }
  button { font: inherit; color: inherit; }

  /* ===== 顶栏 ===== */
  .topbar {
    flex: 0 0 auto; display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px;
    padding: 7px 14px; background: #ffffff; border-bottom: 1px solid #d9dee5;
    box-shadow: var(--shadow-sm); position: relative; z-index: 5;
  }
  .brand { display: flex; align-items: baseline; gap: 7px; white-space: nowrap; }
  .brand b { font-size: 14px; letter-spacing: .4px; }
  .brand span { color: #8d94a1; font-size: 10.5px; }
  .top-title { display: flex; align-items: baseline; gap: 8px; min-width: 0; }
  .top-title b { font-size: 12.5px; }
  .top-title em { font-style: normal; color: #6b7280; font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .spacer { flex: 1 1 0; }
  .seg { display: inline-flex; border: 1px solid #d0d6e0; border-radius: var(--radius-control); overflow: hidden; background: #fff; }
  .seg button { height: 27px; padding: 0 11px; border: 0; background: transparent; cursor: pointer; font-size: 12px; color: #4b5563; white-space: nowrap; }
  .seg button + button { border-left: 1px solid #d0d6e0; }
  .seg button:hover { background: #f4f7fc; color: #1f2430; }
  .seg button.on { background: #eaf0fc; color: #2f4d9a; font-weight: 600; }
  .top-act { height: 27px; padding: 0 12px; border: 1px solid #d0d6e0; border-radius: var(--radius-control); background: #fff; cursor: pointer; font-size: 12px; white-space: nowrap; }
  .top-act:hover { border-color: #3b58a5; color: #2f4d9a; }
  .top-act.primary { background: #3b58a5; border-color: #3b58a5; color: #fff; }
  .top-act.primary:hover { filter: brightness(1.08); color: #fff; }

  /* ===== 双栏工作区 ===== */
  .workspace {
    --left: 58%;
    flex: 1; min-height: 0; display: grid; overflow: hidden;
    grid-template-columns: var(--left) 6px minmax(0, 1fr);
    background: #eef1f5;
  }
  body[data-layout="drawing"] .workspace { grid-template-columns: minmax(0, 1fr); }
  body[data-layout="doc"] .workspace { grid-template-columns: minmax(0, 1fr); }
  body[data-layout="drawing"] .doc-pane,
  body[data-layout="drawing"] .splitter,
  body[data-layout="doc"] .viewer-pane,
  body[data-layout="doc"] .splitter { display: none; }
  body.no-drawing .workspace { grid-template-columns: minmax(0, 1fr); }
  body.no-drawing .viewer-pane, body.no-drawing .splitter { display: none; }

  .splitter { position: relative; cursor: col-resize; background: #dde3ec; touch-action: none; }
  .splitter::after { content: ""; position: absolute; top: 50%; left: 2px; width: 2px; height: 34px; margin-top: -17px; border-radius: var(--radius-micro); background: #b8c1d0; }
  .splitter:hover, .splitter.drag { background: #c9d5ee; }
  .splitter:hover::after, .splitter.drag::after { background: #3b58a5; }

  /* ===== 左栏：图纸查看器 ===== */
  .viewer-pane { display: flex; flex-direction: column; min-width: 0; min-height: 0; background: #e9edf3; }
  .viewer-pane.full { position: fixed; inset: 0; z-index: 40; box-shadow: 0 0 0 1px #c9d0da; }
  .viewer-head {
    flex: 0 0 auto; display: flex; flex-wrap: wrap; align-items: center; gap: 6px 12px;
    padding: 6px 10px; background: #f8fafc; border-bottom: 1px solid #d9dee5;
  }
  .vtitle { display: flex; align-items: baseline; gap: 8px; min-width: 0; }
  .vtitle b { font-size: 12.5px; }
  .vtitle span { color: #6b7280; font-size: 10.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .vtools { margin-left: auto; display: inline-flex; align-items: center; gap: 4px; flex-wrap: wrap; }
  .vtools button {
    height: 26px; min-width: 28px; padding: 0 9px; border: 1px solid #d0d6e0; border-radius: var(--radius-control);
    background: #fff; cursor: pointer; font-size: 12px; color: #3a4150; white-space: nowrap;
  }
  .vtools button:hover { border-color: #3b58a5; color: #2f4d9a; }
  .zoom-pct { min-width: 44px; text-align: center; font: 600 11.5px Consolas, monospace; color: #3a4150; font-variant-numeric: tabular-nums; }
  .vsep { width: 1px; height: 16px; background: #d0d6e0; margin: 0 3px; }
  .viewer-stage {
    position: relative; flex: 1; min-height: 0; overflow: hidden; cursor: grab; touch-action: none;
    background-color: #e9edf3;
    background-image: radial-gradient(rgba(120, 132, 152, .22) 1px, transparent 1px);
    background-size: 18px 18px;
  }
  .viewer-stage.dragging { cursor: grabbing; }
  .stage {
    position: absolute; left: 0; top: 0; transform-origin: 0 0; will-change: transform;
    background: var(--sheet-bg); border-radius: var(--radius-micro);
    box-shadow: var(--shadow-lg);
  }
  .stage svg { display: block; max-width: none; }
  .viewer-hint {
    position: absolute; left: 10px; bottom: 8px; padding: 3px 8px; border-radius: var(--radius-micro);
    background: rgba(255, 255, 255, .86); border: 1px solid #d9dee5; color: #6b7280; font-size: 10.5px;
    pointer-events: none; backdrop-filter: blur(2px);
  }

  /* ===== 右栏：图纸明细 ===== */
  .doc-pane { display: flex; flex-direction: column; min-width: 0; min-height: 0; background: #eef1f5; }
  .doc-nav {
    flex: 0 0 auto; display: flex; flex-wrap: wrap; align-items: center; gap: 6px;
    padding: 6px 12px; background: #f8fafc; border-bottom: 1px solid #d9dee5;
  }
  .doc-nav a {
    display: inline-flex; align-items: center; gap: 5px; height: 24px; padding: 0 9px;
    border-radius: var(--radius-pill); background: #fff; border: 1px solid #d9dee5; color: #3a4150;
    text-decoration: none; font-size: 11.5px; white-space: nowrap;
  }
  .doc-nav a:hover { border-color: #3b58a5; color: #2f4d9a; }
  .doc-nav a b { color: #6b7280; font-weight: 500; font-size: 10.5px; font-variant-numeric: tabular-nums; }
  .doc-nav .nav-note { margin-left: auto; color: #8d94a1; font-size: 10.5px; white-space: nowrap; }
  .doc-scroll { flex: 1; min-height: 0; overflow: auto; padding: 16px 16px 26px; scroll-behavior: smooth; }
  .paper {
    max-width: 980px; margin: 0 auto; background: var(--chrome-panel); padding: 18px 20px 24px;
    border-radius: var(--radius-micro); box-shadow: var(--shadow-md);
  }

  table.titleblock { width: 100%; border-collapse: collapse; }
  table.titleblock th, table.titleblock td { border: 1px solid var(--chrome-border); padding: 5px 8px; text-align: left; vertical-align: top; }
  table.titleblock th { width: 72px; background: #f4f7fc; color: #6b7280; font-weight: 500; white-space: nowrap; }
  .paper-head { display: flex; align-items: baseline; gap: 8px; margin-bottom: 10px; }
  .paper-head b { font-size: 13px; }
  .paper-head span { color: #6b7280; font-size: 11px; }
  .tb-kind { color: #6b7280; font-style: normal; font-size: 11px; margin-left: 8px; }
  .legend, .revs { margin-top: 10px; border: 1px solid var(--chrome-border); border-radius: var(--radius-control); padding: 8px 10px; background: var(--sheet-bg); }
  .legend > b, .revs > b { display: block; margin-bottom: 6px; font-size: 11.5px; }
  .legend ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 5px 12px; }
  .legend li { display: flex; align-items: center; gap: 6px; font-size: 11px; color: #3a4150; }
  .lg { display: inline-block; width: 20px; height: 12px; flex: none; position: relative; }
  .lg-joint::before { content: ''; position: absolute; left: 2px; right: 2px; top: 5px; height: 1.5px; background: var(--chrome-ink); box-shadow: 8px -4px 0 -0.2px var(--chrome-ink); }
  .lg-joint::after { content: ''; position: absolute; left: 7px; top: 3px; width: 5px; height: 5px; border-radius: 50%; background: var(--chrome-ink); }
  .lg-cross::before { content: ''; position: absolute; left: 1px; right: 1px; top: 5px; height: 1.5px; background: var(--chrome-ink); }
  .lg-cross::after { content: ''; position: absolute; left: 6px; top: 0; width: 8px; height: 6px; border-radius: var(--radius-control) var(--radius-control) 0 0; border: 1.5px solid var(--chrome-ink); border-bottom: 0; background: var(--sheet-bg); }
  .lg-splice::before { content: ''; position: absolute; left: 4px; top: 1px; width: 10px; height: 10px; border-radius: 50%; border: 1.6px solid var(--chrome-splice); box-sizing: border-box; }
  .lg-splice::after { content: ''; position: absolute; left: 7.5px; top: 4.5px; width: 3px; height: 3px; border-radius: 50%; background: var(--chrome-splice); }
  .lg-ground::before { content: ''; position: absolute; left: 1px; top: 3px; width: 18px; height: 2px; background: var(--chrome-ground); box-shadow: 0 4px 0 -0.3px var(--chrome-ground), 0 8px 0 -0.3px var(--chrome-ground); }
  .lg-branch::before { content: ''; position: absolute; left: 4px; top: 1px; width: 10px; height: 10px; border-radius: 50%; border: 1.5px solid var(--chrome-ink); box-sizing: border-box; background: var(--sheet-bg); }
  .lg-open::before { content: ''; position: absolute; left: 1px; top: 5px; width: 17px; border-top: 1.5px dashed var(--chrome-info); transform: rotate(-22deg); }
  .lg-open::after { content: ''; position: absolute; left: 14px; top: 0; width: 5px; height: 5px; border-radius: 50%; border: 1.4px solid var(--chrome-info); background: var(--sheet-bg); box-sizing: border-box; }
  .lg-male::before, .lg-female::before { content: ''; position: absolute; left: 1px; top: 1px; width: 18px; height: 10px; border-radius: var(--radius-micro); border: 1.6px solid var(--chrome-ink); box-sizing: border-box; background: transparent; }
  .lg-male::after { content: ''; position: absolute; left: 7px; top: 10px; width: 6px; height: 3px; background: var(--chrome-ink); }
  .lg-female::after { content: ''; position: absolute; left: 7px; top: 7px; width: 6px; height: 3px; background: var(--sheet-bg); }
  .lg-blank::before { content: '×'; position: absolute; left: 3px; top: -2px; font-size: 13px; line-height: 12px; color: #9aa1ad; }
  .lg-blank::after { content: ''; position: absolute; right: 0; bottom: 0; width: 5px; height: 5px; background: var(--chrome-muted); border-radius: var(--radius-micro); }
  .lg-reserved::before { content: '1'; position: absolute; left: 4px; top: 1px; width: 10px; height: 10px; border-radius: 50%; border: 1.3px dashed var(--chrome-muted); box-sizing: border-box; font-size: 7px; line-height: 8px; text-align: center; color: var(--chrome-muted); }
  .lg-wire::before { content: ''; position: absolute; left: 1px; right: 1px; top: 3px; height: 2px; background: var(--wire-blue); }
  .lg-wire::after { content: ''; position: absolute; left: 1px; right: 1px; top: 8px; height: 2px; background: var(--wire-red); }
  .revs .grid { min-width: 0; margin-top: 2px; }

  .sec { margin-top: 20px; }
  .sec:first-of-type { margin-top: 18px; }
  .sec h2 { display: flex; align-items: center; gap: 8px; margin: 0 0 10px; font-size: 13.5px; scroll-margin-top: 8px; }
  .idx { display: inline-flex; align-items: center; justify-content: center; min-width: 24px; height: 18px; border-radius: var(--radius-micro); background: #1f2430; color: #fff; font: 600 10px Consolas, monospace; }
  .sec h2 .count { margin-left: auto; color: #8d94a1; font-size: 11px; font-weight: 400; }
  .tw { overflow-x: auto; }
  .pin-card { margin-top: 12px; border: 1px solid #d9dee5; border-radius: var(--radius-panel); overflow: hidden; break-inside: avoid; }
  .pin-card:first-of-type { margin-top: 0; }
  .pin-head { display: flex; flex-wrap: wrap; align-items: baseline; gap: 8px; padding: 7px 10px; background: #f4f7fc; border-bottom: 1px solid #d9dee5; }
  .pin-head b { font-size: 13px; }
  .pin-head .pname { font-size: 12px; }
  .pin-head .pmeta { color: #6b7280; font-size: 11px; }
  table.grid { width: 100%; border-collapse: collapse; font-size: 11.5px; }
  table.pin-grid { min-width: 760px; }
  table.bom-grid { min-width: 640px; }
  table.grid th { padding: 6px 7px; background: #f8f9fb; border-bottom: 1px solid #d9dee5; color: #6b7280; font-weight: 500; text-align: left; white-space: nowrap; }
  table.grid td { padding: 5px 7px; border-bottom: 1px solid #eef1f5; vertical-align: top; }
  table.grid tr:last-child td { border-bottom: 0; }
  .c { text-align: center; }
  .r { text-align: right; font-variant-numeric: tabular-nums; }
  .b { font-weight: 600; }
  .mono { font-family: Consolas, "Cascadia Mono", monospace; }
  .em { color: #9aa1ad; }
  .empty { padding: 18px 8px; text-align: center; color: #6b7280; }
  .empty-note { color: #6b7280; margin: 0; }
  .empty-note.pad { padding: 30px 6px; text-align: center; }
  .colors { display: inline-flex; align-items: center; gap: 3px; white-space: nowrap; }
  .sw { display: inline-block; width: 12px; height: 12px; border-radius: var(--radius-micro); border: 1px solid rgba(0,0,0,.2); vertical-align: -2px; }
  .w-no { width: 46px; }
  .w-st { width: 58px; }
  .w-color { width: 112px; }
  .w-mm { width: 68px; }
  .w-wno { width: 70px; }
  .w-kind { width: 64px; }
  .w-code { width: 150px; }
  .w-qty { width: 54px; }
  .w-unit { width: 46px; }
  .note { margin: 0 0 8px; color: #6b7280; font-size: 11.5px; }
  .gaps { margin-top: 10px; padding: 8px 12px; border: 1px solid #e6b8b3; border-radius: var(--radius-micro); background: #fdf4f3; color: #8f2b22; font-size: 11.5px; }
  .gaps ul { margin: 4px 0 0; padding-left: 18px; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 12px; }
  .card { margin: 0; border: 1px solid #d9dee5; border-radius: var(--radius-panel); overflow: hidden; break-inside: avoid; }
  .thumb { height: 128px; display: flex; align-items: center; justify-content: center; background: #fbfcfd; border-bottom: 1px solid #eef1f5; }
  .thumb img { max-width: 100%; max-height: 128px; display: block; }
  .noimg { color: #9aa1ad; font-size: 12px; }
  .card figcaption { padding: 6px 8px; display: flex; flex-direction: column; gap: 2px; }
  .card figcaption b { font: 600 11.5px Consolas, monospace; }
  .card figcaption span { font-size: 11.5px; color: #3a4150; }
  .card figcaption em { font-style: normal; font-size: 10.5px; color: #6b7280; }
  .doc-foot { margin-top: 22px; padding-top: 8px; border-top: 1px solid #d9dee5; color: #9aa1ad; font-size: 10.5px; display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; }

  /* ===== 窄屏：上下堆叠 ===== */
  @media screen and (max-width: 900px) {
    body[data-layout="both"] .workspace { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(240px, 52vh) minmax(0, 1fr); }
    body[data-layout="both"] .splitter { display: none; }
    .viewer-pane { border-bottom: 1px solid #d9dee5; }
  }

  /* ===== 打印 / 打印预览 ===== */
  @media print {
    html, body { height: auto !important; overflow: visible !important; background: #fff !important; }
    .topbar, .doc-nav, .viewer-head, .viewer-hint, .splitter { display: none !important; }
    .workspace { display: block !important; overflow: visible !important; }
    .viewer-pane, .doc-pane { display: block !important; position: static !important; height: auto !important; overflow: visible !important; background: #fff !important; box-shadow: none !important; }
    .viewer-stage { height: auto !important; overflow: visible !important; padding: 0 0 10px !important; background: #fff !important; cursor: default; }
    .stage { position: static !important; transform: none !important; width: auto !important; height: auto !important; box-shadow: none !important; border-radius: 0; background: #fff; }
    .stage svg { width: 100% !important; height: auto !important; }
    .doc-scroll { overflow: visible !important; padding: 0 !important; }
    .paper { max-width: none !important; box-shadow: none !important; padding: 0 !important; border-radius: 0; }
    .tw { overflow: visible !important; }
    table.pin-grid, table.bom-grid { min-width: 0 !important; }
    .pin-card, .card, .sec { break-inside: avoid; }
    @page { size: A4 landscape; margin: 10mm; }
  }
`
}
