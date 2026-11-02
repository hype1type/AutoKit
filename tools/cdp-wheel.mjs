// Dispatch a wheel event inside a Tauri webview via CDP (smoke tests only).
// usage: node tools/cdp-wheel.mjs x y deltaY [--pdf] [--ctrl]
const port = 9222;
const args = process.argv.slice(2);
const [x, y, deltaY] = args.slice(0, 3).map(Number);
const wantPdf = args.includes('--pdf');
const ctrl = args.includes('--ctrl');

const json = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const pages = json.filter((p) => p.type === 'page');
const page = wantPdf
  ? pages.find((p) => p.title.startsWith('PDF'))
  : pages.find((p) => !p.title.startsWith('PDF'));
if (!page) {
  console.error('no matching page');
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
    const timer = setTimeout(() => reject(new Error('timeout ' + method)), 20000);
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
await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'none' });
await new Promise((r) => setTimeout(r, 60));
await send('Input.dispatchMouseEvent', {
  type: 'mouseWheel',
  x,
  y,
  deltaX: 0,
  deltaY,
  modifiers: ctrl ? 2 : 0
});
console.log('wheel', deltaY, ctrl ? '(ctrl)' : '');
ws.close();
