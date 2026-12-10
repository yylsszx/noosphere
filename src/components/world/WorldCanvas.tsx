'use client';

/**
 * The fullscreen world renderer.
 *
 * Canvas2D, layered like The Human Box's pixel map:
 *   terrain (offscreen, one px per tile) → territory tint → agents →
 *   settlements → trade routes → war pulses → day/night → vignette
 * Reads wasm buffers zero-copy every frame; nothing goes through React.
 */

import { useEffect, useRef } from 'react';
import { host, type Selection } from '@/lib/engine/host';
import { A, S, SETTLEMENT_STRIDE } from '@/lib/engine/wasm';
import { buildTerrainCanvas, civColor, UI } from '@/lib/engine/colors';

export class Camera {
  x = 128;
  y = 128;
  scale = 4; // px per tile
  vx = 0;
  vy = 0;
  target: { x: number; y: number } | null = null; // follow target
  minScale = 0.8;
  maxScale = 28;

  constructor(public worldSize: number, public w: number, public h: number) {
    this.fit();
  }

  fit() {
    this.scale = Math.min(this.w, this.h) / this.worldSize;
    this.x = this.worldSize / 2;
    this.y = this.worldSize / 2;
  }

  worldToScreen(wx: number, wy: number): [number, number] {
    return [(wx - this.x) * this.scale + this.w / 2, (wy - this.y) * this.scale + this.h / 2];
  }

  screenToWorld(sx: number, sy: number): [number, number] {
    return [(sx - this.w / 2) / this.scale + this.x, (sy - this.h / 2) / this.scale + this.y];
  }

  update(dt: number) {
    // inertia + follow easing
    const f = this.target;
    if (f) {
      this.x += (f.x - this.x) * Math.min(1, dt * 3.5);
      this.y += (f.y - this.y) * Math.min(1, dt * 3.5);
    } else {
      this.x += this.vx * dt;
      this.y += this.vy * dt;
      this.vx *= Math.pow(0.02, dt);
      this.vy *= Math.pow(0.02, dt);
    }
    const m = this.worldSize * 0.35;
    this.x = Math.max(-m, Math.min(this.worldSize + m, this.x));
    this.y = Math.max(-m, Math.min(this.worldSize + m, this.y));
  }

  zoomAt(sx: number, sy: number, factor: number) {
    const [wx, wy] = this.screenToWorld(sx, sy);
    const ns = Math.max(this.minScale, Math.min(this.maxScale, this.scale * factor));
    const k = ns / this.scale;
    // keep the point under the cursor stable
    this.x = wx - (wx - this.x) / k;
    this.y = wy - (wy - this.y) / k;
    this.scale = ns;
  }
}

export default function WorldCanvas() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const camRef = useRef<Camera | null>(null);
  const stateRef = useRef({
    dragging: false,
    lastX: 0,
    lastY: 0,
    moved: 0,
    hover: null as Selection,
    directorUntil: 0,
    directorAnchor: null as { x: number; y: number } | null,
  });

  useEffect(() => {
    const canvas = canvasRef.current!;
    const ctx = canvas.getContext('2d', { alpha: false })!;
    let terrain: HTMLCanvasElement | null = null;
    let terrCanvas: HTMLCanvasElement | null = null;
    let ownerRev = -1;
    let last = performance.now();
    let running = true;
    let unsubscribeFrames: (() => void) | null = null;

    const resize = () => {
      const dpr = Math.min(2, window.devicePixelRatio || 1);
      const w = window.innerWidth;
      const h = window.innerHeight;
      canvas.width = Math.floor(w * dpr);
      canvas.height = Math.floor(h * dpr);
      canvas.style.width = `${w}px`;
      canvas.style.height = `${h}px`;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      if (!camRef.current) {
        camRef.current = new Camera(host.engine?.worldSize ?? 256, w, h);
      } else {
        camRef.current.w = w;
        camRef.current.h = h;
      }
    };
    resize();
    window.addEventListener('resize', resize);

    const cam = () => camRef.current!;

    const buildTerritoryCanvas = () => {
      const eng = host.engine;
      if (!eng) return;
      const size = eng.worldSize;
      const c = document.createElement('canvas');
      c.width = size;
      c.height = size;
      const tc = c.getContext('2d')!;
      const img = tc.createImageData(size, size);
      const owners = eng.owners;
      const civs = host.getSnapshot()?.civs ?? [];
      const colorMap = new Map<number, [number, number, number]>();
      for (const cv of civs) {
        const hex = civColor(cv.color);
        const n = parseInt(hex.slice(1), 16);
        colorMap.set(cv.id, [(n >> 16) & 255, (n >> 8) & 255, n & 255]);
      }
      for (let i = 0; i < size * size; i++) {
        const o = owners[i];
        const off = i * 4;
        if (o >= 0 && colorMap.has(o)) {
          const [r, g, b] = colorMap.get(o)!;
          img.data[off] = r;
          img.data[off + 1] = g;
          img.data[off + 2] = b;
          img.data[off + 3] = 110;
        } else {
          img.data[off + 3] = 0;
        }
      }
      tc.putImageData(img, 0, 0);
      terrCanvas = c;
    };

    // ---------- pointer interaction ----------
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      cam().zoomAt(e.clientX, e.clientY, e.deltaY < 0 ? 1.15 : 1 / 1.15);
    };
    const onDown = (e: PointerEvent) => {
      stateRef.current.dragging = true;
      stateRef.current.moved = 0;
      stateRef.current.lastX = e.clientX;
      stateRef.current.lastY = e.clientY;
      canvas.setPointerCapture(e.pointerId);
    };
    const onMove = (e: PointerEvent) => {
      const st = stateRef.current;
      if (st.dragging) {
        const dx = e.clientX - st.lastX;
        const dy = e.clientY - st.lastY;
        st.moved += Math.abs(dx) + Math.abs(dy);
        const c = cam();
        c.x -= dx / c.scale;
        c.y -= dy / c.scale;
        c.vx = -dx / c.scale * 12;
        c.vy = -dy / c.scale * 12;
        c.target = null;
        st.lastX = e.clientX;
        st.lastY = e.clientY;
      }
    };
    const onUp = (e: PointerEvent) => {
      const st = stateRef.current;
      st.dragging = false;
      if (st.moved < 6) {
        // click → pick: settlement first, then agent
        const [wx, wy] = cam().screenToWorld(e.clientX, e.clientY);
        pickAt(wx, wy);
      }
    };
    const pickAt = (wx: number, wy: number) => {
      const eng = host.engine;
      if (!eng) return;
      let best: Selection = null;
      let bestD = Infinity;
      const sets = eng.settlements;
      const n = sets.length / SETTLEMENT_STRIDE;
      for (let i = 0; i < n; i++) {
        const o = i * SETTLEMENT_STRIDE;
        const d = Math.hypot(sets[o + S.X] - wx, sets[o + S.Y] - wy);
        if (d < bestD && d < 4) {
          bestD = d;
          best = { type: 'settlement', id: i };
        }
      }
      if (!best) {
        const ag = eng.agents;
        const m = ag.length / 16;
        for (let i = 0; i < m; i++) {
          const o = i * 16;
          const d = Math.hypot(ag[o + A.X] - wx, ag[o + A.Y] - wy);
          if (d < bestD && d < 3) {
            bestD = d;
            best = { type: 'agent', id: Math.round(ag[o + A.AGE]) >= 0 ? i : i };
          }
        }
      }
      host.select(best);
    };

    canvas.addEventListener('wheel', onWheel, { passive: false });
    canvas.addEventListener('pointerdown', onDown);
    canvas.addEventListener('pointermove', onMove);
    canvas.addEventListener('pointerup', onUp);

    // keyboard: follow selected
    const onKey = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
      const c = cam();
      if (e.key === 'f' && host.selection) {
        const eng = host.engine!;
        if (host.selection.type === 'agent') {
          const ag = eng.agents;
          const i = host.selection.id * 16;
          if (i < ag.length) c.target = { x: ag[i + A.X], y: ag[i + A.Y] };
        } else if (host.selection.type === 'settlement') {
          const st = eng.settlements;
          const i = host.selection.id * SETTLEMENT_STRIDE;
          if (i < st.length) c.target = { x: st[i + S.X], y: st[i + S.Y] };
        }
      }
      if (e.key === 'd') host.toggleDirector();
      if (e.key === 'Escape') cam().target = null;
    };
    window.addEventListener('keydown', onKey);

    // ---------- render ----------
    const render = () => {
      const eng = host.engine;
      const now = performance.now();
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;

      const w = window.innerWidth;
      const h = window.innerHeight;
      const c = cam();

      // director mode: chase interesting events
      if (host.director) {
        const snap = host.getSnapshot();
        const interesting = snap?.events.find(
          (e) =>
            (e.kind === 6 || e.kind === 7 || e.kind === 1 || e.kind === 13 || e.kind === 5) &&
            e.x > 0,
        );
        if (interesting) {
          stateRef.current.directorAnchor = { x: interesting.x, y: interesting.y };
          stateRef.current.directorUntil = now + 6000;
        }
        const anchor =
          stateRef.current.directorUntil > now ? stateRef.current.directorAnchor : null;
        c.target = anchor;
        c.scale += (((w / h > 1 ? 14 : 9) as number) - c.scale) * dt * 1.5;
      } else {
        // consume external camera commands (from copilot/panels)
        const cmd = host.takeCameraCommand();
        if (cmd) {
          c.target = { x: cmd.x, y: cmd.y };
          if (cmd.zoom) c.scale = cmd.zoom;
        }
      }

      c.update(dt);

      // background
      ctx.fillStyle = '#141a16';
      ctx.fillRect(0, 0, w, h);

      if (!eng) {
        ctx.fillStyle = UI.inkDim;
        ctx.font = '14px system-ui';
        ctx.textAlign = 'center';
        ctx.fillText('正在创生世界…', w / 2, h / 2);
        return;
      }

      if (!terrain) terrain = buildTerrainCanvas(eng);

      // territory overlay rebuild
      if (eng.ownerRevision !== ownerRev) {
        ownerRev = eng.ownerRevision;
        buildTerritoryCanvas();
      }

      // ---- terrain ----
      const [sx0, sy0] = c.worldToScreen(0, 0);
      const drawSize = c.worldSize * c.scale;
      ctx.imageSmoothingEnabled = c.scale < 3;
      ctx.drawImage(terrain, sx0, sy0, drawSize, drawSize);
      if (terrCanvas) ctx.drawImage(terrCanvas, sx0, sy0, drawSize, drawSize);

      // world border
      ctx.strokeStyle = 'rgba(240,234,216,0.18)';
      ctx.lineWidth = 1.5;
      ctx.strokeRect(sx0, sy0, drawSize, drawSize);

      // ---- agents ----
      const ag = eng.agents;
      const m = ag.length / 16;
      const snapCivs = host.getSnapshot()?.civs ?? [];
      const colorByCiv = new Map<number, string>();
      for (const cv of snapCivs) colorByCiv.set(cv.id, civColor(cv.color));

      const px = Math.max(1.2, Math.min(5, c.scale * 0.42));
      if (c.scale < 2.2) {
        // zoomed far out: batch by civ, plain squares
        for (const [civId, color] of colorByCiv) {
          ctx.fillStyle = color;
          ctx.beginPath();
          for (let i = 0; i < m; i++) {
            const o = i * 16;
            if (ag[o + A.CIV] !== civId) continue;
            const [sx, sy] = c.worldToScreen(ag[o + A.X], ag[o + A.Y]);
            ctx.rect(sx - px / 2, sy - px / 2, px, px);
          }
          ctx.fill();
        }
      } else {
        // zoomed in: rounded people with subtle motion direction
        for (let i = 0; i < m; i++) {
          const o = i * 16;
          const [sx, sy] = c.worldToScreen(ag[o + A.X], ag[o + A.Y]);
          if (sx < -8 || sy < -8 || sx > w + 8 || sy > h + 8) continue;
          const color = colorByCiv.get(ag[o + A.CIV]) ?? '#aaa';
          ctx.fillStyle = color;
          ctx.beginPath();
          ctx.arc(sx, sy, px * 0.75, 0, Math.PI * 2);
          ctx.fill();
          // action accent for soldiers
          if (ag[o + A.ROLE] === 5) {
            ctx.strokeStyle = 'rgba(217,100,89,0.9)';
            ctx.lineWidth = 1;
            ctx.stroke();
          }
        }
      }

      // ---- settlements ----
      const sets = eng.settlements;
      const ns = sets.length / SETTLEMENT_STRIDE;
      ctx.textAlign = 'center';
      for (let i = 0; i < ns; i++) {
        const o = i * SETTLEMENT_STRIDE;
        const pop = sets[o + S.POP];
        const capital = sets[o + S.CAPITAL] > 0.5;
        const color = colorByCiv.get(sets[o + S.CIV]) ?? '#ccc';
        const size = Math.max(3, Math.min(16, 2.4 + Math.sqrt(pop) * 0.34)) * (c.scale / 6);
        const [sx, sy] = c.worldToScreen(sets[o + S.X], sets[o + S.Y]);
        if (sx < -40 || sy < -40 || sx > w + 40 || sy > h + 40) continue;

        // danger halo
        if (sets[o + S.DANGER] > 0.25) {
          const g = ctx.createRadialGradient(sx, sy, 0, sx, sy, size * 3);
          g.addColorStop(0, `rgba(217,100,89,${0.25 * sets[o + S.DANGER]})`);
          g.addColorStop(1, 'rgba(217,100,89,0)');
          ctx.fillStyle = g;
          ctx.beginPath();
          ctx.arc(sx, sy, size * 3, 0, Math.PI * 2);
          ctx.fill();
        }

        // building block cluster
        ctx.fillStyle = color;
        if (capital) {
          ctx.beginPath();
          const r = size * 0.78;
          for (let k = 0; k < 4; k++) {
            const a = (Math.PI / 2) * k + Math.PI / 4;
            ctx.rect(sx + Math.cos(a) * r - size / 2.6, sy + Math.sin(a) * r - size / 2.6, size / 1.3, size / 1.3);
          }
          ctx.fill();
          ctx.strokeStyle = 'rgba(240,234,216,0.85)';
          ctx.lineWidth = 1.4;
          ctx.strokeRect(sx - size / 2.6, sy - size / 2.6, size / 1.3, size / 1.3);
        } else {
          ctx.beginPath();
          ctx.rect(sx - size * 0.5, sy - size * 0.5, size, size);
          ctx.fill();
          // roof line
          ctx.fillStyle = 'rgba(240,234,216,0.5)';
          ctx.fillRect(sx - size * 0.5, sy - size * 0.5, size, Math.max(1, size * 0.18));
        }

        // name label when zoomed enough
        if (c.scale > 5) {
          ctx.font = `${capital ? '600 ' : ''}${Math.max(10, Math.min(13, c.scale))}px system-ui`;
          ctx.fillStyle = 'rgba(240,234,216,0.78)';
          ctx.fillText(
            (capital ? '★ ' : '') + host.settlementName(i),
            sx,
            sy - size * 1.1 - 2,
          );
        }
      }

      // ---- trade routes (between high-trade settlements of different civs) ----
      const snap = host.getSnapshot();
      if (snap && c.scale > 2) {
        ctx.strokeStyle = 'rgba(224,179,84,0.16)';
        ctx.lineWidth = 1;
        for (const a of snap.relations.matrix) {
          if (a.state >= 3) {
            // allied/friendly: draw faint links between capitals via snapshot names
            const ca = snap.civs.find((cv) => cv.id === a.a);
            const cb = snap.civs.find((cv) => cv.id === a.b);
            if (!ca || !cb) continue;
            const pa = host.civCapitalPos(a.a);
            const pb = host.civCapitalPos(a.b);
            if (!pa || !pb) continue;
            const [ax, ay] = c.worldToScreen(pa[0], pa[1]);
            const [bx, by] = c.worldToScreen(pb[0], pb[1]);
            ctx.beginPath();
            ctx.moveTo(ax, ay);
            ctx.quadraticCurveTo((ax + bx) / 2 + (ay - by) * 0.12, (ay + by) / 2 + (bx - ax) * 0.12, bx, by);
            ctx.stroke();
          }
        }
      }

      // ---- selection marker ----
      const sel = host.selection;
      if (sel && (sel.type === 'agent' || sel.type === 'settlement')) {
        let pos: [number, number] | null = null;
        if (sel.type === 'agent' && eng) {
          const ag2 = eng.agents;
          const o = sel.id * 16;
          if (o + 1 < ag2.length) pos = [ag2[o + A.X], ag2[o + A.Y]];
        } else if (eng) {
          const st = eng.settlements;
          const o = sel.id * SETTLEMENT_STRIDE;
          if (o + 1 < st.length) pos = [st[o + S.X], st[o + S.Y]];
        }
        if (pos) {
          const [sx, sy] = c.worldToScreen(pos[0], pos[1]);
          const t = (now / 400) % (Math.PI * 2);
          const r = 9 + Math.sin(t) * 2;
          ctx.strokeStyle = UI.accent;
          ctx.lineWidth = 1.6;
          ctx.beginPath();
          ctx.arc(sx, sy, r, 0, Math.PI * 2);
          ctx.stroke();
        }
      }

      // ---- day/night cycle (visual time) ----
      const tick = eng.tick;
      const dayPhase = (tick % 2400) / 2400;
      const nightAmt = Math.max(0, Math.sin(dayPhase * Math.PI * 2) * -0.5 + 0.5) * 0.34;
      if (nightAmt > 0.02) {
        ctx.fillStyle = `rgba(8,12,24,${nightAmt})`;
        ctx.fillRect(0, 0, w, h);
      }

      // vignette
      const vg = ctx.createRadialGradient(w / 2, h / 2, Math.min(w, h) * 0.42, w / 2, h / 2, Math.max(w, h) * 0.75);
      vg.addColorStop(0, 'rgba(0,0,0,0)');
      vg.addColorStop(1, 'rgba(6,8,6,0.4)');
      ctx.fillStyle = vg;
      ctx.fillRect(0, 0, w, h);
    };

    unsubscribeFrames = host.subscribeFrames(render);
    return () => {
      running = false;
      window.removeEventListener('resize', resize);
      canvas.removeEventListener('wheel', onWheel);
      canvas.removeEventListener('pointerdown', onDown);
      canvas.removeEventListener('pointermove', onMove);
      canvas.removeEventListener('pointerup', onUp);
      window.removeEventListener('keydown', onKey);
      unsubscribeFrames?.();
    };
  }, []);

  return (
    <canvas
      ref={canvasRef}
      className="absolute inset-0 h-full w-full touch-none select-none"
      style={{ cursor: 'grab' }}
    />
  );
}
