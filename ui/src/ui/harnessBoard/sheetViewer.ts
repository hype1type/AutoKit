/**
 * 导出 HTML 里的图纸查看器交互脚本（内联进单文件，离线可用）。
 *
 * 不碰任何外部依赖：滚轮缩放（以光标为锚点）、拖动平移、双击放大 / 适应、
 * 工具栏按钮、全屏、两栏分隔条拖动、布局切换（双栏 / 仅图纸 / 仅文档）。
 * 脚本里一律用普通字符串拼接（不用模板字面量，避免和外层 TS 模板字符串冲突）。
 */
export const SHEET_SCRIPT = `
(function () {
  var body = document.body;
  var printBtn = document.getElementById('printBtn');
  if (printBtn) printBtn.addEventListener('click', function () { window.print(); });

  var layoutBtns = document.querySelectorAll('.seg button[data-layout]');
  for (var i = 0; i < layoutBtns.length; i++) {
    layoutBtns[i].addEventListener('click', function () {
      var mode = this.getAttribute('data-layout');
      body.setAttribute('data-layout', mode);
      for (var j = 0; j < layoutBtns.length; j++) {
        layoutBtns[j].classList.toggle('on', layoutBtns[j] === this);
      }
      requestAnimationFrame(function () { if (window.__sheetFit) window.__sheetFit(); });
    });
  }

  var wrap = document.getElementById('stageWrap');
  var stage = document.getElementById('stage');
  var pane = document.getElementById('viewer');
  var svg = stage ? stage.querySelector('svg') : null;
  if (!wrap || !stage || !svg || !pane) return;

  var zoomPct = document.getElementById('zoomPct');
  var fullBtn = document.getElementById('fullBtn');
  var vb = svg.viewBox && svg.viewBox.baseVal;
  var W = (vb && vb.width) || 1000;
  var H = (vb && vb.height) || 600;
  svg.setAttribute('width', W);
  svg.setAttribute('height', H);
  svg.style.width = W + 'px';
  svg.style.height = H + 'px';
  stage.style.width = W + 'px';
  stage.style.height = H + 'px';

  var s = 1, x = 0, y = 0, fitScale = 1;
  var MIN = 0.08, MAX = 8;

  function clamp(v) { return Math.min(MAX, Math.max(MIN, v)); }
  function apply() {
    stage.style.transform = 'translate(' + x + 'px,' + y + 'px) scale(' + s + ')';
    if (zoomPct) zoomPct.textContent = Math.round(s * 100) + '%';
  }
  function fit() {
    if (pane.offsetParent === null) return;
    var r = wrap.getBoundingClientRect();
    if (r.width < 10 || r.height < 10) return;
    var pad = 28;
    fitScale = clamp(Math.min((r.width - pad * 2) / W, (r.height - pad * 2) / H));
    s = fitScale;
    x = (r.width - W * s) / 2;
    y = (r.height - H * s) / 2;
    apply();
  }
  window.__sheetFit = fit;

  function zoomAt(cx, cy, next) {
    var r = wrap.getBoundingClientRect();
    var mx = cx - r.left;
    var my = cy - r.top;
    next = clamp(next);
    var k = next / s;
    x = mx - (mx - x) * k;
    y = my - (my - y) * k;
    s = next;
    apply();
  }
  function zoomCenter(next) {
    var r = wrap.getBoundingClientRect();
    zoomAt(r.left + r.width / 2, r.top + r.height / 2, next);
  }
  function actual() {
    var r = wrap.getBoundingClientRect();
    s = 1;
    x = (r.width - W) / 2;
    y = (r.height - H) / 2;
    apply();
  }

  wrap.addEventListener('wheel', function (e) {
    e.preventDefault();
    var factor = Math.exp(-e.deltaY * 0.0015);
    zoomAt(e.clientX, e.clientY, s * factor);
  }, { passive: false });

  var dragging = false, sx = 0, sy = 0, ox = 0, oy = 0;
  wrap.addEventListener('pointerdown', function (e) {
    if (e.button !== 0) return;
    dragging = true;
    sx = e.clientX; sy = e.clientY; ox = x; oy = y;
    wrap.setPointerCapture(e.pointerId);
    wrap.classList.add('dragging');
    e.preventDefault();
  });
  wrap.addEventListener('pointermove', function (e) {
    if (!dragging) return;
    x = ox + (e.clientX - sx);
    y = oy + (e.clientY - sy);
    apply();
  });
  function endDrag(e) {
    if (!dragging) return;
    dragging = false;
    wrap.classList.remove('dragging');
    try { wrap.releasePointerCapture(e.pointerId); } catch (err) {}
  }
  wrap.addEventListener('pointerup', endDrag);
  wrap.addEventListener('pointercancel', endDrag);
  wrap.addEventListener('dblclick', function (e) {
    if (s <= fitScale * 1.08) zoomAt(e.clientX, e.clientY, Math.min(MAX, fitScale * 2.2));
    else fit();
  });

  var tools = pane.querySelectorAll('[data-act]');
  for (var k = 0; k < tools.length; k++) {
    tools[k].addEventListener('click', function () {
      var act = this.getAttribute('data-act');
      if (act === 'in') zoomCenter(s * 1.2);
      else if (act === 'out') zoomCenter(s / 1.2);
      else if (act === 'fit') fit();
      else if (act === 'actual') actual();
      else if (act === 'full') {
        pane.classList.toggle('full');
        if (fullBtn) fullBtn.textContent = pane.classList.contains('full') ? '退出全屏' : '全屏';
        requestAnimationFrame(fit);
      }
    });
  }
  document.addEventListener('keydown', function (e) {
    if (e.key === 'Escape' && pane.classList.contains('full')) {
      pane.classList.remove('full');
      if (fullBtn) fullBtn.textContent = '全屏';
      requestAnimationFrame(fit);
    }
  });

  // 拖两栏分隔条
  var split = document.getElementById('splitter');
  var ws = document.getElementById('workspace');
  if (split && ws) {
    split.addEventListener('pointerdown', function (e) {
      e.preventDefault();
      split.setPointerCapture(e.pointerId);
      split.classList.add('drag');
      function move(ev) {
        var r = ws.getBoundingClientRect();
        var pct = ((ev.clientX - r.left) / r.width) * 100;
        pct = Math.min(78, Math.max(26, pct));
        ws.style.setProperty('--left', pct + '%');
      }
      function up(ev) {
        split.classList.remove('drag');
        try { split.releasePointerCapture(ev.pointerId); } catch (err) {}
        split.removeEventListener('pointermove', move);
        split.removeEventListener('pointerup', up);
        split.removeEventListener('pointercancel', up);
        requestAnimationFrame(fit);
      }
      split.addEventListener('pointermove', move);
      split.addEventListener('pointerup', up);
      split.addEventListener('pointercancel', up);
    });
    split.addEventListener('dblclick', function () {
      ws.style.removeProperty('--left');
      requestAnimationFrame(fit);
    });
  }

  var pending = false;
  function onResize() {
    if (pending) return;
    pending = true;
    requestAnimationFrame(function () { pending = false; fit(); });
  }
  if (window.ResizeObserver) new ResizeObserver(onResize).observe(wrap);
  else window.addEventListener('resize', onResize);
  fit();
  window.setTimeout(fit, 80);
})();
`
