'use client';

import { useSyncExternalStore } from 'react';
import { host, type Snapshot, type Selection, type SpeedIndex } from '@/lib/engine/host';

export interface UiState {
  ready: boolean;
  error: string | null;
  speed: SpeedIndex;
  selection: Selection;
  director: boolean;
  fps: number;
  tps: number;
  seed: string;
}

export function useUi(): UiState {
  return useSyncExternalStore(host.subscribe, host.getUi, host.getUi);
}

export function useSnapshot(): Snapshot | null {
  return useSyncExternalStore(host.subscribe, host.getSnapshot, host.getSnapshot);
}

/** In-sim date: 1 tick = 1 week. */
export function tickToDate(tick: number): string {
  const year = Math.floor(tick / 52);
  const week = Math.floor(tick % 52);
  return `第 ${year} 年 第 ${week + 1} 周`;
}
