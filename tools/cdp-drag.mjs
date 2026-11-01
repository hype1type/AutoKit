// Drag inside a Tauri webview via CDP Input events (smoke tests only).
// usage: node tools/cdp-drag.mjs x1 y1 x2 y2 [--pdf]
const port = 9222;
const args = process.argv.slice(2);
const [x1, y1, x2, y2] = args.slice(0, 4).map(Number);
const wantPdf = args.includes('--pdf');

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
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: x1, y: y1, button: 'none' });
await sleep(60);
await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: x1, y: y1, button: 'left', clickCount: 1, buttons: 1 });
await sleep(80);
for (let i = 1; i <= 8; i++) {
  await send('Input.dispatchMouseEvent', {
    type: 'mouseMoved',
    x: x1 + ((x2 - x1) * i) / 8,
    y: y1 + ((y2 - y1) * i) / 8,
    button: 'left',
    buttons: 1
  });
  await sleep(40);
}
await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: x2, y: y2, button: 'left', clickCount: 1, buttons: 0 });
await sleep(200);
console.log('dragged', x1, y1, '->', x2, y2);
ws.close();
