/**
 * The Human Box-inspired palette: earthy tones, one-pixel terrain with
 * top-left lighting. Biome colors are tuned for readability on a canvas
 * world map with soft contrast (no neon, no pure black).
 */

import type { NoosphereEngine } from './wasm';

export const BIOME_COLORS: Record<number, string> = {
  0: '#1f3a52', // deep ocean
  1: '#2d5270', // ocean
  2: '#d9c58f', // beach
  3: '#8aa15c', // grassland
  4: '#4e7345', // forest
  5: '#3e6b40', // jungle
  6: '#b0a05a', // savanna
  7: '#5f7d6b', // wetland
  8: '#d2b078', // desert
  9: '#a5764f', // badlands
  10: '#4a6a62', // taiga
  11: '#9aa6a0', // tundra
  12: '#7d7568', // mountain
  13: '#e8e6df', // snow peak
  14: '#5d3f3a', // volcanic
};

export const BIOME_LABELS_ZH: Record<number, string> = {
  0: '深海', 1: '浅海', 2: '海滩', 3: '草原', 4: '森林', 5: '丛林',
  6: '稀树草原', 7: '湿地', 8: '荒漠', 9: '恶地', 10: '针叶林',
  11: '苔原', 12: '山地', 13: '雪峰', 14: '火山',
};

/** ui palette */
export const UI = {
  ink: '#f0ead8',
  inkDim: 'rgba(240,234,216,0.55)',
  panel: 'rgba(20, 24, 20, 0.82)',
  panelBorder: 'rgba(240,234,216,0.14)',
  accent: '#e0b354',
  danger: '#d96459',
  calm: '#7fae8a',
};

export function civColor(colorInt: number): string {
  return '#' + (colorInt & 0xffffff).toString(16).padStart(6, '0');
}

export function shade(hex: string, amount: number): string {
  const n = parseInt(hex.slice(1), 16);
  const r = Math.min(255, Math.max(0, ((n >> 16) & 255) + amount));
  const g = Math.min(255, Math.max(0, ((n >> 8) & 255) + amount));
  const b = Math.min(255, Math.max(0, (n & 255) + amount));
  return `rgb(${r},${g},${b})`;
}

/** Build the offscreen terrain canvas (one pixel per tile, then upscaled). */
export function buildTerrainCanvas(eng: NoosphereEngine): HTMLCanvasElement {
  const size = eng.worldSize;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d')!;
  const img = ctx.createImageData(size, size);
  const height = eng.heightmap;
  const biomes = eng.biomes;

  for (let i = 0; i < size * size; i++) {
    const biome = biomes[i];
    const base = BIOME_COLORS[biome] ?? '#8aa15c';
    const n = parseInt(base.slice(1), 16);
    let r = (n >> 16) & 255;
    let g = (n >> 8) & 255;
    let b = n & 255;

    // top-left lighting: northwestern tiles slightly brighter
    const x = i % size;
    const y = (i / size) | 0;
    const shadeAmt = ((x + (size - y)) / size) * 18 - 9; // -9..+9
    r += shadeAmt;
    g += shadeAmt;
    b += shadeAmt;

    // elevation shading on land: higher = slightly lighter+warm
    const h = height[i];
    if (h >= 0.42) {
      const relief = (h - 0.42) * 46;
      r += relief * 0.9;
      g += relief * 0.8;
      b += relief * 0.6;
    } else {
      // depth: deeper = darker blue
      const depth = (0.42 - h) * 60;
      r -= depth * 0.6;
      g -= depth * 0.4;
      b -= depth * 0.15;
    }

    const o = i * 4;
    img.data[o] = Math.max(0, Math.min(255, r));
    img.data[o + 1] = Math.max(0, Math.min(255, g));
    img.data[o + 2] = Math.max(0, Math.min(255, b));
    img.data[o + 3] = 255;
  }
  ctx.putImageData(img, 0, 0);
  return canvas;
}
