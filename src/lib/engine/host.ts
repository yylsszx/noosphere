/**
 * EngineHost: the singleton that owns the engine, drives the tick loop,
 * and publishes throttled snapshots to React (UI) and full-rate frames to
 * the canvas renderer. Deterministic seeds, resumable speed control.
 */

import { NoosphereEngine, type Status, type CivSummary, type ChronEvent, type NeuralStatus, type StageInfo, type RelationsInfo, type NameEntry } from './wasm';
import { S, SETTLEMENT_STRIDE } from './wasm';

export type SpeedIndex = 0 | 1 | 2 | 3 | 4 | 5;

/** ticks per second for each speed preset (0 = paused). */
export const SPEEDS = [0, 60, 120, 240, 480, 960];

export type Selection =
  | { type: 'civ'; id: number }
  | { type: 'settlement'; id: number }
  | { type: 'agent'; id: number }
  | null;

export interface Snapshot {
  status: Status;
  civs: CivSummary[];
  events: ChronEvent[]; // newest first, incremental
  neural: NeuralStatus;
  stage: StageInfo;
  relations: RelationsInfo;
}

export interface UiStateCached {
  ready: boolean;
  error: string | null;
  speed: SpeedIndex;
  selection: Selection;
  director: boolean;
  fps: number;
  tps: number;
  seed: string;
}

export interface CameraTarget {
  x: number;
  y: number;
  zoom?: number;
  immediate?: boolean;
}

class EngineHost {
  engine: NoosphereEngine | null = null;
  ready = false;
  error: string | null = null;
  seed = 1337n;
  speed: SpeedIndex = 1;
  selection: Selection = null;
  director = false; // cinematic auto-camera
  cameraCommand: CameraTarget | null = null;
  lastEventSeq = 0;
  fps = 0;
  tps = 0; // measured ticks per second

  private listeners = new Set<() => void>();
  private frameListeners = new Set<() => void>();
  private raf = 0;
  private lastFrameTime = 0;
  private tickAccum = 0;
  private lastUiPublish = 0;
  private snap: Snapshot | null = null;
  private fpsCounter = { frames: 0, ticks: 0, last: 0 };

  subscribe = (fn: () => void) => {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  };

  subscribeFrames = (fn: () => void) => {
    this.frameListeners.add(fn);
    return () => this.frameListeners.delete(fn);
  };

  getSnapshot = (): Snapshot | null => this.snap;

  getUi = (): UiStateCached => this.uiCache;

  private uiCache: UiStateCached = {
    ready: false,
    error: null,
    speed: 1,
    selection: null,
    director: false,
    fps: 0,
    tps: 0,
    seed: '1337',
  };

  private rebuildUi(): UiStateCached {
    return {
      ready: this.ready,
      error: this.error,
      speed: this.speed,
      selection: this.selection,
      director: this.director,
      fps: this.fps,
      tps: this.tps,
      seed: this.seed.toString(),
    };
  }

  private emit() {
    this.uiCache = this.rebuildUi();
    for (const fn of this.listeners) fn();
  }

  private emitFrame() {
    for (const fn of this.frameListeners) fn();
  }

  async launch(seed: bigint, civs = 5, maxAgents = 4000) {
    this.destroy();
    this.error = null;
    this.ready = false;
    this.seed = seed;
    this.lastEventSeq = 0;
    this.selection = null;
    try {
      this.engine = await NoosphereEngine.create(seed, civs, maxAgents);
      this.ready = true;
      this.speed = 1;
      this.publish(); // first snapshot
      this.startLoop();
      this.emit();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
      this.emit();
    }
  }

  destroy() {
    if (this.raf) cancelAnimationFrame(this.raf);
    this.raf = 0;
    this.engine?.destroy();
    this.engine = null;
    this.ready = false;
  }

  private startLoop() {
    const loop = (t: number) => {
      this.raf = requestAnimationFrame(loop);
      if (!this.engine) return;
      const dtMs = Math.min(100, t - (this.lastFrameTime || t));
      this.lastFrameTime = t;

      // step the simulation according to speed
      const tps = SPEEDS[this.speed];
      if (tps > 0) {
        this.tickAccum += (dtMs / 1000) * tps;
        let n = Math.floor(this.tickAccum);
        this.tickAccum -= n;
        // cap per-frame work to keep the UI responsive
        n = Math.min(n, tps / 30);
        if (n > 0) {
          this.engine.step(n);
          this.fpsCounter.ticks += n;
        }
      }

      // fps/tps bookkeeping
      this.fpsCounter.frames++;
      if (t - this.fpsCounter.last > 1000) {
        this.fps = this.fpsCounter.frames;
        this.tps = this.fpsCounter.ticks;
        this.fpsCounter.frames = 0;
        this.fpsCounter.ticks = 0;
        this.fpsCounter.last = t;
      }

      // throttled UI snapshots (~3 Hz)
      if (t - this.lastUiPublish > 330) {
        this.lastUiPublish = t;
        this.publish();
        this.emit();
      }
      this.emitFrame();
    };
    this.raf = requestAnimationFrame(loop);
  }

  private nameCache: NameEntry[] = [];
  private nameCacheAt = 0;

  /** Settlement name (cached, refreshed each minute of sim time). */
  settlementName(id: number): string {
    this.refreshNames();
    return this.nameCache.find((n) => n.id === id)?.name ?? `#${id}`;
  }

  /** Capital position of a civ (from the flat settlement buffer). */
  civCapitalPos(civId: number): [number, number] | null {
    const eng = this.engine;
    if (!eng) return null;
    const sets = eng.settlements;
    const n = sets.length / SETTLEMENT_STRIDE;
    for (let i = 0; i < n; i++) {
      const o = i * SETTLEMENT_STRIDE;
      if (Math.round(sets[o + S.CIV]) === civId && sets[o + S.CAPITAL] > 0.5) {
        return [sets[o + S.X], sets[o + S.Y]];
      }
    }
    return null;
  }

  private refreshNames() {
    if (Date.now() - this.nameCacheAt < 5000) return;
    if (!this.engine) return;
    this.nameCacheAt = Date.now();
    try {
      this.nameCache = this.engine.names();
    } catch {
      /* engine mid-step; retry later */
    }
  }

  private publish() {
    if (!this.engine) return;
    const eng = this.engine;
    try {
      const status = eng.status();
      const civs = eng.civs();
      const events = eng.events(this.lastEventSeq, 48);
      if (events.length > 0) {
        // newest first; remember the highest seq we have seen
        this.lastEventSeq = Math.max(this.lastEventSeq, ...events.map((e) => e.seq));
      }
      this.snap = {
        status,
        civs,
        events,
        neural: eng.neural(),
        stage: eng.stage(),
        relations: eng.relations(),
      };
    } catch (e) {
      console.error('snapshot failed', e);
    }
  }

  setSpeed(s: SpeedIndex) {
    this.speed = s;
    this.emit();
  }

  select(sel: Selection) {
    this.selection = sel;
    this.emit();
  }

  toggleDirector() {
    this.director = !this.director;
    this.emit();
  }

  focusOn(x: number, y: number, zoom?: number) {
    this.cameraCommand = { x, y, zoom, immediate: false };
  }

  takeCameraCommand(): CameraTarget | null {
    const c = this.cameraCommand;
    this.cameraCommand = null;
    return c;
  }

  /** Detail queries (used by panels and the copilot). */
  detailCiv(id: number) { return this.engine?.civDetail(id) ?? null; }
  detailSettlement(id: number) { return this.engine?.settlementDetail(id) ?? null; }
  detailAgent(id: number) { return this.engine?.agentDetail(id) ?? null; }
  digest(limit = 20) { return this.engine?.digest(limit) ?? []; }
  metrics() { return this.engine?.metrics() ?? null; }
}

export const host = new EngineHost();

if (typeof window !== 'undefined') {
  // expose for power users / research console (open all the low levels)
  (window as any).noosphere = host;
}
