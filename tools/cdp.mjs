// Tiny CDP driver for smoke tests: evaluate an expression in the app's main webview.
//
// Usage: node tools/cdp.mjs "<js expression>" [--pdf] [--wait ms] [--json]
//   --pdf   pick the "PDF 取图" window instead of the main window
//
// Why: clicking by pixel coordinates in the WebView is fragile (DPI, layout shifts).
// This drives the real DOM instead, so "did the button work" is answered exactly.
const port = 9222;
const args = process.argv.slice(2);
const expression = args[0];
const wantPdf = args.includes('--pdf');
const waitMs = Number((args.find((a) => a.startsWith('--wait')) || '').split('=')[1] ?? 0);

const json = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const pages = json.filter((p) => p.type === 'page');
const page = wantPdf
  ? pages.find((p) => p.title.startsWith('PDF'))
  : pages.find((p) => !p.title.startsWith('PDF'));
if (!page) {
  console.error('no matching page; targets=' + pages.map((p) => p.title).join(' | '));
  process.exit(2);
}

const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  ws.onopen = resolve;
  ws.onerror = reject;
});

let nextId = 1;
function send(method, params) {
  const id = nextId++;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('timeout ' + method)), 30000);
    const onMessage = (event) => {
      const data = JSON.parse(event.data);
      if (data.id !== id) return;
      clearTimeout(timer);
      ws.removeEventListener('message', onMessage);
      if (data.error) reject(new Error(JSON.stringify(data.error)));
      else resolve(data.result);
    };
    ws.addEventListener('message', onMessage);
    ws.send(JSON.stringify({ id, method, params }));
  });
}

if (waitMs > 0) await new Promise((r) => setTimeout(r, waitMs));

const result = await send('Runtime.evaluate', {
  expression,
  returnByValue: true,
  awaitPromise: true
});
if (result.exceptionDetails) {
  console.error('exception: ' + JSON.stringify(result.exceptionDetails.exception || result.exceptionDetails));
  process.exit(3);
}
console.log(JSON.stringify(result.result.value ?? result.result.description ?? null));
ws.close();
