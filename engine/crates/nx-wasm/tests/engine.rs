//! Engine-level integration tests (run natively on host).

use nx_wasm::engine::Engine;

#[test]
fn simultaneous_fronts_are_independent() {
    let mut engine = (0..32).map(|seed| Engine::new(seed, 8, 3000))
        .find(|world| world.society.civs.len() >= 3).unwrap();
    for enemy in 3..engine.society.civs.len() {
        engine.society.relation_mut(0, enemy as i16).state = 2;
    }
    engine.society.relation_mut(0, 1).state = 0;
    engine.society.relation_mut(0, 2).state = 0;
    engine.step(1);
    let before = engine.war_fronts[0].clone();
    assert_eq!(before.len(), 2);
    engine.society.relation_mut(0, 1).advance = 0.25;
    engine.step(1);
    assert_ne!(before[0], engine.war_fronts[0][0]);
    assert_eq!(before[1], engine.war_fronts[0][1]);
    engine.society.relation_mut(0, 1).state = 2;
    engine.step(1);
    assert_eq!(engine.war_fronts[0], vec![before[1]]);
}

#[test]
fn engine_runs_and_produces_history() {
    let mut e = Engine::new(42, 5, 3000);
    e.step(2400); // 2400 ticks

    // agents alive
    assert!(!e.agents.is_empty(), "all agents died immediately");
    assert!(e.agents.len() <= 3000);

    // chronicle has events
    assert!(e.chronicle.last_seq() >= 1, "no events were generated");

    // stats sampled
    assert!(e.stats.samples >= 100, "stats sampling broken");

    // the meta network actually trained on real transitions
    assert!(
        e.meta.steps > 50,
        "meta network did not learn: {} steps",
        e.meta.steps
    );
    assert!(e.meta.loss_hist.last().is_finite());

    // territory was claimed
    let total: u32 = e.tile_counts.iter().sum();
    assert!(total > 100, "no territory claimed: {total}");

    // stage machine alive
    assert!(e.stages.index >= 0.0);
}

#[test]
fn json_queries_are_valid() {
    let mut e = Engine::new(7, 4, 1500);
    e.step(600);
    for (cmd, a, b) in [
        (1u32, 0f64, 0f64),
        (2, 0.0, 0.0),
        (3, 0.0, 0.0),
        (4, 0.0, 0.0),
        (5, 1.0, 0.0),
        (6, 0.0, 20.0),
        (7, 0.0, 0.0),
        (8, 0.0, 0.0),
        (9, 0.0, 0.0),
        (10, 0.0, 0.0),
        (11, 0.0, 10.0),
        (12, 0.0, 0.0),
        (13, 0.0, 0.0),
        (14, 0.0, 0.0),
    ] {
        use nx_wasm::json_api::dispatch;
        dispatch(&mut e, cmd, a, b);
        let s = std::str::from_utf8(&e.scratch).unwrap_or("");
        assert!(!s.is_empty(), "cmd {cmd} returned empty");
        assert!(!s.contains("panic"), "cmd {cmd} panicked: {s}");
        assert!(s.starts_with('{') || s.starts_with('['), "cmd {cmd} not json: {s}");
        // structural validity: braces/brackets must balance
        let mut depth = 0i32;
        let mut in_str = false;
        let mut esc = false;
        for c in s.chars() {
            if esc {
                esc = false;
                continue;
            }
            match c {
                '\\' if in_str => esc = true,
                '"' => in_str = !in_str,
                '{' | '[' if !in_str => depth += 1,
                '}' | ']' if !in_str => {
                    depth -= 1;
                    assert!(depth >= 0, "cmd {cmd} unbalanced json: {s}");
                }
                _ => {}
            }
        }
        assert_eq!(depth, 0, "cmd {cmd} unbalanced json: {s}");
        assert!(!in_str, "cmd {cmd} unterminated string: {s}");
    }
}

#[test]
fn deterministic_from_seed() {
    let mut a = Engine::new(99, 3, 800);
    let mut b = Engine::new(99, 3, 800);
    a.step(300);
    b.step(300);
    assert_eq!(a.tick, b.tick);
    // populations identical => same history
    let pa: f32 = a.society.settlements.iter().map(|s| s.pop).sum();
    let pb: f32 = b.society.settlements.iter().map(|s| s.pop).sum();
    assert!((pa - pb).abs() < 0.001, "{pa} vs {pb}");
    assert_eq!(a.tile_counts, b.tile_counts);
}

#[test]
fn individuals_actually_learn() {
    // Run longer; verify the mean bandit entropy DROPS — real EXP3 learning
    // means individuals converge on strategies that work for them.
    let mut e = Engine::new(11, 3, 2000);
    let entropy_at = |e: &Engine| -> f32 {
        e.agents.iter().map(|a| a.bandit.entropy()).sum::<f32>() / e.agents.len().max(1) as f32
    };
    e.step(400);
    let early = entropy_at(&e);
    e.step(2600);
    let late = entropy_at(&e);
    // On average, live agents should be more decided than random start.
    assert!(
        late <= early + 0.05,
        "entropy rose instead of falling: {early} -> {late}"
    );
}
