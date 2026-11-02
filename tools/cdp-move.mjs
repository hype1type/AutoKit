// Move the mouse inside a Tauri webview via CDP (smoke tests only).
// usage: node tools/cdp-move.mjs x y [--pdf] [--click]
const port = 9222;
const args = process.argv.slice(2);
const [x, y] = args.slice(0, 2).map(Number);
const wantPdf = args.includes('--pdf');
const click = args.includes('--click');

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
await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'none' });
await sleep(150);
if (click) {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1, buttons: 1 });
  await sleep(80);
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1, buttons: 0 });
  await sleep(200);
}
console.log(click ? 'clicked' : 'moved', x, y);
ws.close();
