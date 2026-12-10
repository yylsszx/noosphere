/**
 * Noosphere engine bridge: loads the Rust→WASM module, wraps the flat C ABI
 * in a typed API (zero-copy buffer views + JSON queries), and drives the
 * tick loop. See docs/ABI.md for the raw ABI contract.
 */

export const AGENT_STRIDE = 16;
export const SETTLEMENT_STRIDE = 10;

// agent field indices (docs/ABI.md)
export const A = {
  X: 0, Y: 1, VX: 2, VY: 3, AGE: 4, ENERGY: 5, CIV: 6, ROLE: 7,
  ACTION: 8, TX: 9, TY: 10, HOME: 11, SEX: 12, SPEED: 13, ENTROPY: 14,
  HEALTH: 15,
} as const;

// settlement field indices
export const S = {
  X: 0, Y: 1, POP: 2, FOOD: 3, WEALTH: 4, TECH: 5, CAPITAL: 6, CIV: 7,
  TRADE: 8, DANGER: 9,
} as const;

// JSON query command ids (engine/crates/nx-wasm/src/json_api.rs)
export const Q = {
  STATUS: 1, CIVS: 2, CIV_DETAIL: 3, SETTLEMENT_DETAIL: 4, AGENT_DETAIL: 5,
  EVENTS: 6, NEURAL: 7, NEURAL_DETAIL: 8, METRICS: 9, TECH: 10, DIGEST: 11,
  PARAMS: 12, STAGE: 13, RELATIONS: 14, NAMES: 15,
} as const;

export interface Status {
  abi: number; seed: number; tick: number; agents: number;
  civsAlive: number; settlements: number; population: number;
  metaLoss: number; metaSteps: number;
  stageZh: string; stageEn: string; integration: number;
  chronicleSeq: number; eventsTotal: number;
}

export interface CivSummary {
  id: number; name: string; color: number; alive: boolean;
  pop: number; settlements: number; tech: number;
  strategyZh: string; strategyEn: string; territory: number;
  score: number; policyLoss: number; religion?: string;
}

export interface ChronEvent {
  seq: number; tick: number; kind: number; sev: number;
  x: number; y: number; text: string;
}

export interface NeuralStatus {
  meta: {
    params: number; steps: number; loss: number; gradNorm: number;
    forecast: number[];
  };
  civs: Array<{
    id: number; name: string; policyLoss: number; policyGradNorm: number;
    policyEntropy: number; lastReturn: number; policyParams: number;
    worldModelParams: number; strategy: number[]; probs: number[];
  }>;
  individuals: {
    actionMix: number[]; meanEntropy: number; count: number;
  };
  proof: {
    totalParameters: number; metaLossNow: number; metaLossEarly: number;
    method: string;
  };
}

export interface StageInfo {
  stage: number; stageZh: string; stageEn: string; index: number;
  progressNext: number; history: Array<[number, number]>;
}

export interface RelationsInfo {
  matrix: Array<{ a: number; b: number; state: number; trust: number; warExhaustion: number }>;
  civs: Array<{ id: number; name: string; color: number; alive: boolean }>;
}

export interface MetricsInfo {
  global: Record<string, number[]>;
  civs: Array<{ latest: number[]; [k: string]: unknown }>;
}

export interface CivDetail {
  id: number; name: string; color: number; alive: boolean;
  score: number; strategyZh: string; strategy: number[];
  policyLoss: number; policyEntropy: number; lastReturn: number;
  tech: { levels: number[]; points: number; breakthroughs: number; avg: number };
  culture: { values: number[]; religion?: string };
  settlements: Array<{ id: number; name: string; pop: number; x: number; y: number }>;
  metrics: { latest: number[]; [k: string]: unknown };
  relations: Array<{ other: number; otherName: string; state: number; trust: number }>;
}

export interface AgentDetail {
  id: number; x: number; y: number; civ: number; home: number;
  age: number; lifespan: number; energy: number; health: number;
  role: string; action: string;
  speedTrait: number; hardiness: number; curiosity: number;
  banditEntropy: number; banditProbs: number[];
  foodGain: number; goodsGain: number; researchGain: number; damageDealt: number;
}

export interface NameEntry {
  id: number; name: string; civ: number; x: number; y: number; capital: boolean;
}

export interface SettlementDetail {
  id: number; name: string; civ: number; x: number; y: number;
  pop: number; food: number; wealth: number; danger: number; unrest: number;
  plague: number; trade: number; kind: string; buildings: number[];
  founded: number; alive: boolean;
}

export class NoosphereEngine {
  private exports: any;
  private memory!: WebAssembly.Memory;
  private engine!: number;
  private jsonTextDecoder = new TextDecoder();

  status(): Status { return this.queryJson(Q.STATUS) as Status; }
  civs(): CivSummary[] { return this.queryJson(Q.CIVS) as CivSummary[]; }
  civDetail(id: number): CivDetail { return this.queryJson(Q.CIV_DETAIL, id) as CivDetail; }
  settlementDetail(id: number): SettlementDetail {
    return this.queryJson(Q.SETTLEMENT_DETAIL, id) as SettlementDetail;
  }
  agentDetail(id: number): AgentDetail { return this.queryJson(Q.AGENT_DETAIL, id) as AgentDetail; }
  events(afterSeq: number, limit = 40): ChronEvent[] {
    return this.queryJson(Q.EVENTS, afterSeq, limit) as ChronEvent[];
  }
  neural(): NeuralStatus { return this.queryJson(Q.NEURAL) as NeuralStatus; }
  neuralDetail(civId: number): any { return this.queryJson(Q.NEURAL_DETAIL, civId); }
  metrics(): MetricsInfo { return this.queryJson(Q.METRICS) as MetricsInfo; }
  tech(civId: number): any { return this.queryJson(Q.TECH, civId); }
  digest(limit = 20): ChronEvent[] { return this.queryJson(Q.DIGEST, 0, limit) as ChronEvent[]; }
  stage(): StageInfo { return this.queryJson(Q.STAGE) as StageInfo; }
  relations(): RelationsInfo { return this.queryJson(Q.RELATIONS) as RelationsInfo; }
  names(): NameEntry[] { return this.queryJson(Q.NAMES) as NameEntry[]; }

  private queryJson(cmd: number, a = 0, b = 0): any {
    const ptr = this.exports.nx_json(this.engine, cmd, a, b);
    const len = this.exports.nx_json_len(this.engine);
    if (len === 0) return null;
    const text = this.jsonTextDecoder.decode(
      new Uint8Array(this.memory.buffer, ptr, len),
    );
    return JSON.parse(text);
  }

  // ---- lifecycle ----

  static async create(seed: bigint, civs: number, maxAgents: number): Promise<NoosphereEngine> {
    const eng = new NoosphereEngine();
    await eng.load(seed, civs, maxAgents);
    return eng;
  }

  private async load(seed: bigint, civs: number, maxAgents: number) {
    const res = await fetch('/wasm/engine.wasm');
    const bytes = await res.arrayBuffer();
    const { instance } = await WebAssembly.instantiate(bytes, {});
    this.exports = instance.exports;
    this.memory = this.exports.memory as WebAssembly.Memory;
    this.engine = this.exports.nx_create(seed, civs, maxAgents);
    if (!this.engine) throw new Error('engine create failed');
  }

  destroy() {
    if (this.engine) this.exports.nx_destroy(this.engine);
    this.engine = 0;
  }

  get tick(): number { return Number(this.exports.nx_tick(this.engine)); }
  get worldSize(): number { return this.exports.nx_world_size(this.engine); }

  /** Advance `n` simulation ticks. */
  step(n: number) {
    this.exports.nx_step(this.engine, n);
  }

  // ---- raw buffers (zero-copy views into wasm memory) ----

  get agents(): Float32Array {
    const count = this.exports.nx_agents_count(this.engine);
    const ptr = this.exports.nx_agents_ptr(this.engine);
    return new Float32Array(this.memory.buffer, ptr, count * AGENT_STRIDE);
  }

  get settlements(): Float32Array {
    const count = this.exports.nx_settlements_count(this.engine);
    const ptr = this.exports.nx_settlements_ptr(this.engine);
    return new Float32Array(this.memory.buffer, ptr, count * SETTLEMENT_STRIDE);
  }

  get heightmap(): Float32Array {
    const size = this.worldSize;
    const ptr = this.exports.nx_height_ptr(this.engine);
    return new Float32Array(this.memory.buffer, ptr, size * size);
  }

  get biomes(): Uint8Array {
    const size = this.worldSize;
    const ptr = this.exports.nx_biome_ptr(this.engine);
    return new Uint8Array(this.memory.buffer, ptr, size * size);
  }

  get owners(): Int16Array {
    const size = this.worldSize;
    const ptr = this.exports.nx_owner_ptr(this.engine);
    return new Int16Array(this.memory.buffer, ptr, size * size);
  }

  get ownerRevision(): number { return this.exports.nx_owner_revision(this.engine); }

  setParam(id: number, value: number) {
    this.exports.nx_set_param(this.engine, id, value);
  }
  getParam(id: number): number {
    return this.exports.nx_get_param(this.engine, id);
  }
}

/** Parameter ids (docs/ABI.md). */
export const PARAM = {
  MAX_AGENTS: 10, FOUNDING: 11, WAR: 12, TRADE: 13, CHRONICLE_CAP: 14,
} as const;
