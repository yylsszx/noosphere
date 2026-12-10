# Engine C ABI (wasm32-unknown-unknown)

The engine exports a flat C ABI. All pointers remain valid until the next
call on the same engine; hosts must copy data they want to keep.

## Exports

| Function | Signature | Description |
|---|---|---|
| `nx_version` | `() -> u32` | ABI version of the buffer layout |
| `nx_create` | `(seed: u64, civs: u32, max_agents: u32) -> *mut Engine` | Deterministic engine. `civs` clamped 2..12, `max_agents` 200..12000 |
| `nx_destroy` | `(*mut Engine)` | Free the engine |
| `nx_step` | `(*mut Engine, n: u32) -> u64` | Advance `n` ticks; returns tick (u64::MAX on panic) |
| `nx_tick` | `(*const Engine) -> u64` | Current tick |
| `nx_world_size` | `(*const Engine) -> u32` | 256 |
| `nx_height_ptr` | `(*const Engine) -> *const f32` | Heightmap, `size²` floats in [0,1], sea level 0.42 |
| `nx_moisture_ptr` | `(*const Engine) -> *const f32` | Moisture field |
| `nx_biome_ptr` | `(*const Engine) -> *const u8` | Biome id per tile (15 biomes, see colors.ts) |
| `nx_owner_ptr` | `(*const Engine) -> *const i16` | Territory owner per tile (-1 unclaimed) |
| `nx_owner_revision` | `(*const Engine) -> u32` | Bump counter — territory changed when it moves |
| `nx_agents_ptr` | `(*const Engine) -> *const f32` | Agent buffer, stride 16 (below) |
| `nx_agents_count` | `(*const Engine) -> u32` | Live agents |
| `nx_agents_stride` | `() -> u32` | 16 |
| `nx_settlements_ptr` | `(*const Engine) -> *const f32` | Settlement buffer, stride 10 |
| `nx_settlements_count` | `(*const Engine) -> u32` | Live settlements |
| `nx_snap_ptr` / `nx_snap_count` | | `[x, y, civ, id]` per agent (targeting) |
| `nx_json` | `(*mut Engine, cmd: u32, a: f64, b: f64) -> *const u8` | JSON query → scratch buffer |
| `nx_json_len` | `(*const Engine) -> u32` | Byte length of last JSON |
| `nx_last_error[_len]` | | Last panic message (catch_unwind guard) |
| `nx_set_param` / `nx_get_param` | `(id: u32, value: f64)` | Runtime parameters |

## Agent stride (16 × f32)

| idx | field | idx | field |
|---|---|---|---|
| 0 | x | 8 | action id (0..8) |
| 1 | y | 9 | target x |
| 2 | vx | 10 | target y |
| 3 | vy | 11 | home settlement id |
| 4 | age (ticks, 52/y) | 12 | sex (0 f / 1 m) |
| 5 | energy 0..1 | 13 | speed trait |
| 6 | civ id | 14 | bandit entropy |
| 7 | role id | 15 | health 0..1 |

Actions: 0 rest · 1 forage · 2 farm · 3 work · 4 trade · 5 fight · 6 study · 7 migrate
Roles: 0 child · 1 forager · 2 farmer · 3 worker · 4 trader · 5 soldier · 6 scholar · 7 elder

## Settlement stride (10 × f32)

`x, y, pop, food, wealth, tech, capital(0/1), civ, trade_degree, danger`

## JSON query commands (`nx_json`)

| cmd | a | b | returns |
|---|---|---|---|
| 1 status | | | tick, population, civsAlive, stageZh, integration, metaLoss, … |
| 2 civs | | | list of civ summaries (pop/tech/strategy/policyLoss) |
| 3 civ detail | civId | | full civ: culture, tech tree, settlements, metrics, relations |
| 4 settlement detail | setId | | full settlement incl. buildings |
| 5 agent detail | agentId | | traits, action, banditProbs (learned strategy) |
| 6 events after seq | afterSeq | limit | chronicle events (newest first) |
| 7 neural status | | | meta net + per-civ policy nets + individuals + proof |
| 8 neural detail | civId | | loss curves, weight snapshots, last features |
| 9 metrics | | | global + per-civ metric histories |
| 10 tech tree | civId | | branch levels / points / breakthroughs |
| 11 big history | | limit | high-severity events digest |
| 12 params | | | runtime parameters |
| 13 stage | | | stage machine + index history |
| 14 relations | | | diplomacy matrix + civ colors |
| 15 names | | | settlement names (id, name, civ, x, y, capital) |

## Parameters (`nx_set_param`)

| id | meaning | range |
|---|---|---|
| 10 | max individually-simulated agents | 200..12000 |
| 11 | founding/expedition rate × | 0..4 |
| 12 | war tendency × | 0..4 |
| 13 | trade formation × | 0..4 |

## Console access

The web app exposes the host singleton as `window.noosphere`:
`noosphere.engine.status()`, `.civs()`, `.metrics()`, … — every query above
is one keystroke away.
