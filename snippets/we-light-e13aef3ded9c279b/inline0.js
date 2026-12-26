
export function install_reaper() {
  if (!globalThis.GPUDevice || GPUDevice.prototype.__weReaper) return;
  if (globalThis.location && new URLSearchParams(location.search).get('reaper') === '0') return;
  GPUDevice.prototype.__weReaper = true;
  const R = globalThis.__weReaper = { frame: 0, reaped: 0, reapedMb: 0 };
  const meta = new Map();          // GPUTexture -> { bytes, last, lastFrame }
  const viewTex = new WeakMap();   // GPUTextureView -> GPUTexture
  const bgTex = new WeakMap();     // GPUBindGroup -> [GPUTexture]
  const now = () => performance.now();
  const touch = t => { const m = t && meta.get(t); if (m) { m.last = now(); m.lastFrame = R.frame; } };
  const touchView = v => v && touch(viewTex.get(v));
  const bpp = f => /rgba32/.test(f) ? 16 : /rgba16|rg32|depth32float-stencil8/.test(f) ? 8 : /^(r8|stencil8)/.test(f) ? 1 : /^(rg8|r16|depth16)/.test(f) ? 2 : 4;
  const D = GPUDevice.prototype;
  const ct = D.createTexture;
  D.createTexture = function (d) { const t = ct.call(this, d);
    // only labeled targets can ever be reaped (see `superseded`); tracking others would only pin them in this Map
    if (d && d.label && (d.usage & GPUTextureUsage.RENDER_ATTACHMENT)) { const s = d.size, w = s.width ?? s[0], h = s.height ?? s[1] ?? 1, l = s.depthOrArrayLayers ?? s[2] ?? 1;
      meta.set(t, { bytes: w * h * l * bpp(String(d.format)) * (d.sampleCount || 1), last: now(), lastFrame: R.frame, label: d.label || '', w, h, born: now(), desc: (d.label || '') + ' ' + w + 'x' + h + ' ' + d.format + ' s' + (d.sampleCount || 1) + ' u' + d.usage }); }
    return t; };
  const cv = GPUTexture.prototype.createView;
  GPUTexture.prototype.createView = function (d) { const v = cv.call(this, d); viewTex.set(v, this); return v; };
  const cbg = D.createBindGroup;
  D.createBindGroup = function (d) { const g = cbg.call(this, d); const ts = [];
    for (const e of (d.entries || [])) { const t = e.resource && viewTex.get(e.resource); if (t && meta.has(t)) ts.push(t); }
    if (ts.length) bgTex.set(g, ts); return g; };
  for (const P of [globalThis.GPURenderPassEncoder, globalThis.GPUComputePassEncoder, globalThis.GPURenderBundleEncoder]) if (P) {
    const o = P.prototype.setBindGroup; P.prototype.setBindGroup = function (i, g, ...r) { const ts = g && bgTex.get(g); if (ts) ts.forEach(touch); return o.call(this, i, g, ...r); }; }
  const E = GPUCommandEncoder.prototype;
  const brp = E.beginRenderPass;
  E.beginRenderPass = function (d) { for (const c of (d.colorAttachments || [])) if (c) { touchView(c.view); touchView(c.resolveTarget); }
    if (d.depthStencilAttachment) touchView(d.depthStencilAttachment.view); return brp.call(this, d); };
  for (const k of ['copyTextureToTexture', 'copyTextureToBuffer', 'copyBufferToTexture']) { const o = E[k];
    E[k] = function (a, b, ...r) { touch(a && a.texture); touch(b && b.texture); return o.call(this, a, b, ...r); }; }
  const wt = GPUQueue.prototype.writeTexture;
  GPUQueue.prototype.writeTexture = function (d, ...r) { touch(d && d.texture); return wt.call(this, d, ...r); };
  // Buffers: only unlabeled STORAGE buffers without UNIFORM/VERTEX/INDEX/MAP usage (Bevy's per-frame GPU-clustering
  // scratch: the private parts of ViewGpuClusteringBuffers). Uniform buffers (materials) are never touched.
  const bmeta = new Map(); const bgBuf = new WeakMap();
  const U = GPUBufferUsage, BAD = U.UNIFORM | U.VERTEX | U.INDEX | U.MAP_READ | U.MAP_WRITE | U.QUERY_RESOLVE;
  // A buffer used in a later frame is not scratch: stop tracking it (the Map would otherwise keep it from the GC).
  const btouch = b => { const m = b && bmeta.get(b); if (m) { if (R.frame > m.born + 1) { bmeta.delete(b); return; } m.last = now(); m.lastFrame = R.frame; } };
  const cb = D.createBuffer;
  D.createBuffer = function (d) { const b = cb.call(this, d);
    if (d && !d.label && (d.usage & U.STORAGE) && !(d.usage & BAD)) bmeta.set(b, { bytes: d.size || 0, last: now(), lastFrame: R.frame, born: R.frame, desc: d.size + ' u' + d.usage });
    return b; };
  const cbg2 = D.createBindGroup;
  D.createBindGroup = function (d) { const g = cbg2.call(this, d); const bs = [];
    for (const e of (d.entries || [])) { const b = e.resource && (e.resource.buffer || (e.resource instanceof GPUBuffer ? e.resource : null)); const m = b && bmeta.get(b);
      if (m) { if (R.frame > m.born + 1) bmeta.delete(b); else bs.push(b); } }
    if (bs.length) bgBuf.set(g, bs); return g; };
  for (const P of [globalThis.GPURenderPassEncoder, globalThis.GPUComputePassEncoder, globalThis.GPURenderBundleEncoder]) if (P) {
    const o = P.prototype.setBindGroup; P.prototype.setBindGroup = function (i, g, ...r) { const bs = g && bgBuf.get(g); if (bs) bs.forEach(btouch); return o.call(this, i, g, ...r); };
    for (const k of ['drawIndirect', 'drawIndexedIndirect', 'dispatchWorkgroupsIndirect']) if (P.prototype[k]) { const o2 = P.prototype[k]; P.prototype[k] = function (b, ...r) { btouch(b); return o2.call(this, b, ...r); }; } }
  { const o = E.copyBufferToBuffer; E.copyBufferToBuffer = function (a, ...r) { btouch(a); if (r[1] instanceof GPUBuffer) btouch(r[1]); else if (r[0] instanceof GPUBuffer) btouch(r[0]); return o.call(this, a, ...r); }; }
  { const o = E.copyBufferToTexture; E.copyBufferToTexture = function (a, ...r) { btouch(a && a.buffer); return o.call(this, a, ...r); }; }
  { const o = E.copyTextureToBuffer; E.copyTextureToBuffer = function (a, b, ...r) { btouch(b && b.buffer); return o.call(this, a, b, ...r); }; }
  { const o = GPUQueue.prototype.writeBuffer; GPUQueue.prototype.writeBuffer = function (b, ...r) { btouch(b); return o.call(this, b, ...r); }; }
  { const o = E.clearBuffer; if (o) E.clearBuffer = function (b, ...r) { btouch(b); return o.call(this, b, ...r); }; }
  { const o = E.resolveQuerySet; if (o) E.resolveQuerySet = function (q, f, c, b, ...r) { btouch(b); return o.call(this, q, f, c, b, ...r); }; }
  const raf = globalThis.requestAnimationFrame && globalThis.requestAnimationFrame.bind(globalThis);
  if (raf) { const tick = () => { R.frame++; raf(tick); }; raf(tick); }
  setInterval(() => { const t = now(); let n = 0, b = 0;
    // A texture is reaped only when it is a *superseded* render target: labeled, not the size of the canvas,
    // and a newer texture with the same label but another size is in use (a resize leftover). Bevy keeps other
    // idle targets in its TextureCache and may start using them again (e.g. main_texture_b when a post-process
    // turns on): destroying those made every later frame fail with `Invalid CommandEncoder` on iPhone.
    const cv = globalThis.document && (document.getElementById('we') || document.querySelector('canvas'));
    const cw = cv ? cv.width : -1, ch = cv ? cv.height : -1;
    const superseded = m => { if (!m.label || (m.w === cw && m.h === ch)) return false;
      for (const [, o] of meta) if (o !== m && o.label === m.label && o.born > m.born && (o.w !== m.w || o.h !== m.h) && t - o.last < 2000) return true;
      return false; };
    for (const [tex, m] of meta) if (t - m.last > 2000 && R.frame - m.lastFrame > 30 && superseded(m)) { meta.delete(tex); n++; b += m.bytes; const L = (R.log = R.log || []); if (L.length < 400) L.push('T ' + m.desc + ' @' + Math.round(t)); tex.destroy(); }
    let nb = 0, bb = 0;
    // Buffers: only per-frame scratch is reaped — used in the frame it was created (or the next) and never bound into
    // a later bind group. A buffer used across frames (cached bind groups, e.g. planar water's views) may sit idle and
    // be used again: reaping one gave `[Buffer (unlabeled)] used in submit while destroyed` (WE-0006, Chrome, 2/75).
    for (const [buf, m] of bmeta) if (t - m.last > 2000 && R.frame - m.lastFrame > 30) { bmeta.delete(buf); nb++; bb += m.bytes; if ((R.log = R.log || []).length < 400) R.log.push('B ' + m.desc + ' @' + Math.round(t)); buf.destroy(); }
    if (n) { R.reaped += n; R.reapedMb += Math.round(b / 1048576); }
    if (nb) { R.reapedBuffers = (R.reapedBuffers || 0) + nb; R.reapedBufferMb = (R.reapedBufferMb || 0) + bb / 1048576; } }, 1000);
}
export function reaper_stats() { const R = globalThis.__weReaper; return R ? [R.reaped, R.reapedMb] : [0, 0]; }
