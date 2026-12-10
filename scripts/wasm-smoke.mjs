// Node smoke test for the engine's wasm C ABI.
// Run: node scripts/wasm-smoke.mjs
import { readFileSync } from 'node:fs';

const wasmPath = process.argv[2] || 'engine/target/wasm32-unknown-unknown/release/nx_wasm.wasm';
const bytes = readFileSync(wasmPath);
const { instance } = await WebAssembly.instantiate(bytes, { env: {} });
const e = instance.exports;
const memory = e.memory;

let eng = 0;
function json(cmd, a = 0, b = 0) {
  const ptr = e.nx_json(eng, cmd, a, b);
  const len = e.nx_json_len(eng);
  return JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer, ptr, len)));
}

console.log('ABI version:', e.nx_version());
eng = e.nx_create(1337n, 5, 4000);
console.log('engine handle:', eng !== 0);
console.log('world size:', e.nx_world_size(eng));

// initial status
console.log('status:', JSON.stringify(json(1)));

// step 600 ticks, time it
let t0 = Date.now();
e.nx_step(eng, 600);
let ms = Date.now() - t0;
console.log(`600 ticks in ${ms}ms (${(600000 / ms).toFixed(0)} ticks/s theoretical at 60fps)`);

// buffers
const agents = e.nx_agents_count(eng);
console.log('agents:', agents, 'stride:', e.nx_agents_stride(eng));
const settlements = e.nx_settlements_count(eng);
console.log('settlements:', settlements);

// read agent buffer as Float32Array
const aptr = e.nx_agents_ptr(eng);
const stride = e.nx_agents_stride();
const f32 = new Float32Array(memory.buffer, aptr, agents * stride);
console.log('agent0:', Array.from(f32.slice(0, stride)).map((v) => +v.toFixed(2)));

// heightmap sample
const hptr = e.nx_height_ptr(eng);
const h = new Float32Array(memory.buffer, hptr, 256 * 256);
let land = 0;
for (const v of h) if (v >= 0.42) land++;
console.log(`heightmap land tiles: ${land}`);

// owner
console.log('owner revision:', e.nx_owner_revision(eng));

// JSON queries
for (const cmd of [2, 6, 7, 9, 11, 13, 14]) {
  const data = json(cmd, 0, 10);
  const summary =
    Array.isArray(data)
      ? `array[${data.length}]`
      : Object.keys(data).slice(0, 6).join(',');
  console.log(`cmd ${cmd}: ${summary}`);
}
console.log('civ0 name:', json(3, 0).name);
console.log('meta loss:', json(7).meta.loss, 'steps:', json(7).meta.steps);
console.log('neural proof:', JSON.stringify(json(7).proof));

// stress: 2000 more ticks
t0 = Date.now();
e.nx_step(eng, 2000);
ms = Date.now() - t0;
console.log(`2000 ticks in ${ms}ms`);
const status = json(1);
console.log('final status:', JSON.stringify(status));
console.log('recent events:', json(6, 0, 5).map((ev) => ev.text).join(' | '));

e.nx_destroy(eng);
console.log('SMOKE OK');
