'use client';

/**
 * Top HUD: identity, in-sim date, stage + integration progress, speed
 * controls, director toggle, live perf. Plus the event ticker at the bottom.
 */

import { useEffect } from 'react';
import { host } from '@/lib/engine/host';
import { useUi, useSnapshot, tickToDate } from '@/hooks/useHost';

const SPEED_LABELS = ['⏸', '1×', '2×', '4×', '8×', '16×'];

export default function Hud() {
  const ui = useUi();
  const snap = useSnapshot();

  // keyboard shortcuts
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLSelectElement) return;
      if (e.code === 'Space') {
        e.preventDefault();
        host.setSpeed(ui.speed === 0 ? 1 : 0);
      }
      const idx = ['Digit1', 'Digit2', 'Digit3', 'Digit4', 'Digit5'].indexOf(e.code);
      if (idx >= 0) host.setSpeed(idx as 0 | 1 | 2 | 3 | 4 | 5);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [ui.speed]);

  const status = snap?.status;
  const stage = snap?.stage;

  return (
    <>
      {/* ---------- top bar ---------- */}
      <div className="pointer-events-none absolute inset-x-0 top-0 z-20 flex justify-center p-3">
        <div className="nx-panel pointer-events-auto flex flex-wrap items-center gap-x-4 gap-y-1 px-4 py-2">
          <div className="flex items-center gap-2">
            <span className="text-[13px] font-bold tracking-widest text-[var(--nx-accent)]">
              NOOSPHERE
            </span>
            <span className="nx-chip">智慧圈</span>
          </div>

          {status && (
            <>
              <div className="h-4 w-px bg-[var(--nx-border)]" />
              <span className="text-xs tabular-nums text-[var(--nx-ink-dim)]">
                {tickToDate(status.tick)}
              </span>
              <span className="text-xs tabular-nums">
                人口 {Math.floor(status.population).toLocaleString()}
              </span>
              <span className="text-xs text-[var(--nx-ink-dim)]">
                聚落 {status.settlements}
              </span>
              <span className="text-xs text-[var(--nx-ink-dim)]">
                文明 {status.civsAlive}
              </span>
            </>
          )}

          <div className="h-4 w-px bg-[var(--nx-border)]" />

          {/* stage + integration */}
          {stage && (
            <div className="flex items-center gap-2">
              <span className="text-xs font-medium text-[var(--nx-accent)]">
                {stage.stageZh}
              </span>
              <div className="h-1.5 w-28 overflow-hidden rounded-full bg-white/10">
                <div
                  className="h-full rounded-full bg-[var(--nx-accent)] transition-all duration-700"
                  style={{ width: `${stage.index * 100}%` }}
                />
              </div>
              <span className="text-[10px] tabular-nums text-[var(--nx-ink-dim)]">
                整合 {(stage.index * 100).toFixed(0)}%
              </span>
            </div>
          )}

          <div className="h-4 w-px bg-[var(--nx-border)]" />

          {/* speed */}
          <div className="flex items-center gap-1">
            {SPEED_LABELS.map((label, i) => (
              <button
                key={i}
                onClick={() => host.setSpeed(i as 0 | 1 | 2 | 3 | 4 | 5)}
                className={`nx-btn px-2.5 py-1 ${ui.speed === i ? 'nx-btn-active' : ''}`}
              >
                {label}
              </button>
            ))}
            <button
              onClick={() => host.toggleDirector()}
              className={`nx-btn px-2.5 py-1 ${ui.director ? 'nx-btn-active' : ''}`}
              title="电影镜头自动追踪大事件 (D)"
            >
              🎬 导演
            </button>
          </div>

          <div className="h-4 w-px bg-[var(--nx-border)]" />
          <span className="text-[10px] tabular-nums text-[var(--nx-ink-dim)]">
            {ui.fps}fps · {ui.tps}tps · seed {ui.seed}
          </span>
        </div>
      </div>

      {/* ---------- bottom event ticker ---------- */}
      <div className="pointer-events-none absolute inset-x-0 bottom-0 z-10 p-3">
        <div className="mx-auto max-w-[min(94vw, 860px)]">
          {snap?.events?.slice(0, 3).reverse().map((e) => (
            <div
              key={e.seq}
              className="nx-fade mx-auto mb-1 w-fit rounded-full border border-[var(--nx-border)] bg-black/55 px-3.5 py-1 text-[11px] text-[var(--nx-ink)] backdrop-blur-sm"
            >
              {eventIcon(e.kind)} {e.text}
            </div>
          ))}
        </div>
      </div>
    </>
  );
}

export function eventIcon(kind: number): string {
  switch (kind) {
    case 0: return '🌐';
    case 1: return '🏕';
    case 2: return '🏘';
    case 3: return '🏛';
    case 4: return '📜';
    case 5: return '✨';
    case 6: return '⚔️';
    case 7: return '🔥';
    case 8: return '🕊';
    case 9: return '🤝';
    case 10: return '☠️';
    case 11: return '🌾';
    case 12: return '🧭';
    case 13: return '💥';
    case 14: return '🚩';
    case 15: return '🌟';
    case 16: return '⏳';
    case 17: return '🌌';
    case 18: return '🧠';
    case 19: return '🏳️';
    case 20: return '🛶';
    default: return '•';
  }
}
