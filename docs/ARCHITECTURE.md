# Architecture 架构

```
┌──────────────────────────── Browser ────────────────────────────┐
│                                                                  │
│  WorldCanvas (60fps Canvas2D)        PanelsDock / Copilot        │
│   terrain ← offscreen px map          (React, 3Hz snapshots)     │
│   agents/settlements ← wasm buffers          │                   │
│   territory/trade/war overlays              │ JSON queries      │
│            ▲                                 ▼                   │
│            │ zero-copy views         EngineHost singleton        │
│            │                         tick loop + store           │
│   ┌────────┴──────────────────────────────────────────┐          │
│   │        NoosphereEngine  (wasm32-unknown-unknown) │          │
│   │  flat C ABI: buffers / nx_json / params          │          │
│   └──────────────────────────────────────────────────┘          │
└──────────────────────────────────────────────────────────────────┘
```

## Design principles

1. **Framework first** — the engine is layered so every subsystem can grow
   independently: `core → neural/world → agents/society → emergence → wasm`.
2. **Pure emergence** — no scripted history. All macro phenomena are the
   statistic of micro interactions. The only "magic numbers" are physical
   parameters (metabolism, fertility, travel costs), documented here.
3. **Real learning, no simulation** — every learning system computes real
   gradients. Proofs:
   - `cargo test -p nx-neural` — backprop matches numerical differentiation
     on single- and double-hidden topologies (`backprop_matches_numerical_gradient`).
   - Adam fits a representable regression target to < 1e-3 MSE.
   - REINFORCE concentrates probability on a consistently-rewarding arm.
   - EXP3 (no-regret) provably concentrates on the best arm.
   - The UI's Neural Lab surfaces live loss/gradient norms — you watch the
     same numbers the tests assert.
4. **Determinism** — same seed ⇒ same history (Xoshiro256++ everywhere,
   integer-hash noise). Enables reproducible research.
5. **Zero-copy ABI** — the renderer reads wasm linear memory directly
   (`Float32Array` views); JSON queries are for state, not per-frame data.
6. **Openness** — every subsystem is queryable (see ABI.md); the console
   exposes the full host API as `window.noosphere`.

## The tick pipeline

```
tick:
  world   — climate drift, forage regrowth (every 16)
  agents  — snapshot → spatial hash → per-agent update (EXP3 choice,
            movement, action, rewards queue) → damage resolution
  society — (every 4)  LOD production, economy, trade routes, tech
            breakthroughs, diplomacy/war/battles, religion, expansion
            intents, revolt/collapse, policy-net decisions & training
  stats   — (every 20) per-civ metrics, global features → meta-net
            online regression, stage machine update
  map     — (every 40) territory claiming (settlement strength fields)
```

## The learning stack (why it is real)

| Layer | What learns | Update rule | Data source |
|---|---|---|---|
| Individual | action selection | EXP3 exponential weights `w[a] *= exp(γr/p(a)/K)` | the individual's own observed reward |
| Civilization policy | grand strategy π(a\|s) | REINFORCE: `∇J = (R−b)·∇log π`, Adam | the civilization's own score delta between policy periods |
| Civilization world model | macro-state forecast | MSE regression + Adam backprop | observed macro transitions of its own history |
| Global Noosphere meta-net | whole-system forecast | MSE online regression | the world's observed global transitions |
| Cross-generation | traits + bandit priors | averaging + mutation | parent pairs |

Honesty notes (also visible in code comments):
- Starving individuals forage by *instinct* (biology), not by learned choice —
  the bandit owns all non-starving choice.
- Settlements above the simulated agent sample produce LOD abstract output
  (production scaled by fertility/tech) — the abstraction is documented, not
  hidden.
- Combat resolves through a damage queue (deterministic order), not
  simultaneous mutation.

## Research surface

Deterministic seeds + full JSON query API + metrics history make the engine
a research instrument: sweep seeds, record the integration index trajectory,
compare war-onset conditions, measure policy-net entropy vs outcome.
The copilot's tools are exactly these queries.
