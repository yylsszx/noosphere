//! The Engine: one world, its peoples, its history — assembled.
//!
//! This crate owns the full state machine and exposes it to the host
//! (browser/Node) through a flat C ABI (see docs/ABI.md): raw buffers for
//! the renderer (zero-copy reads into wasm linear memory), JSON queries for
//! the UI and the copilot, and parameter setters. Every export is wrapped in
//! `catch_unwind` so a panic degrades to an error string, never a trap.

pub mod engine;
pub mod json_api;

pub use engine::{Engine, Params};

use nx_core::ABI_VERSION;

/// --- C ABI -----------------------------------------------------------
/// All pointers stay valid until the next call on the same engine; the host
/// must copy data it wants to keep.

/// ABI version of the buffer layout.
#[no_mangle]
pub extern "C" fn nx_version() -> u32 {
    ABI_VERSION
}

/// Create an engine. `seed` fully determines the world and its history.
#[no_mangle]
pub extern "C" fn nx_create(seed: u64, civs: u32, max_agents: u32) -> *mut Engine {
    let civs = civs.clamp(2, 12);
    let max_agents = max_agents.clamp(200, 12_000);
    match std::panic::catch_unwind(move || Box::new(Engine::new(seed, civs, max_agents))) {
        Ok(e) => Box::into_raw(e),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn nx_destroy(e: *mut Engine) {
    if !e.is_null() {
        unsafe {
            drop(Box::from_raw(e));
        }
    }
}

/// Advance `n` ticks. Returns the tick counter, or u64::MAX on panic.
#[no_mangle]
pub extern "C" fn nx_step(e: *mut Engine, n: u32) -> u64 {
    let eng = unsafe {
        if e.is_null() {
            return u64::MAX;
        }
        &mut *e
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| eng.step(n))) {
        Ok(()) => eng.tick,
        Err(_) => {
            eng.error = b"engine panicked in step".to_vec();
            u64::MAX
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_tick(e: *const Engine) -> u64 {
    unsafe {
        if e.is_null() {
            0
        } else {
            (*e).tick
        }
    }
}

// ---- raw renderer buffers ----

#[no_mangle]
pub extern "C" fn nx_world_size(e: *const Engine) -> u32 {
    unsafe {
        if e.is_null() {
            0
        } else {
            (*e).world.size
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_height_ptr(e: *const Engine) -> *const f32 {
    unsafe {
        if e.is_null() {
            std::ptr::null()
        } else {
            (*e).world.height.as_ptr()
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_moisture_ptr(e: *const Engine) -> *const f32 {
    unsafe {
        if e.is_null() {
            std::ptr::null()
        } else {
            (*e).world.moisture.as_ptr()
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_biome_ptr(e: *const Engine) -> *const u8 {
    unsafe {
        if e.is_null() {
            std::ptr::null()
        } else {
            (*e).world.biome.as_ptr()
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_owner_ptr(e: *const Engine) -> *const i16 {
    unsafe {
        if e.is_null() {
            std::ptr::null()
        } else {
            (*e).owner.as_ptr()
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_owner_revision(e: *const Engine) -> u32 {
    unsafe {
        if e.is_null() {
            0
        } else {
            (*e).owner_revision
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_agents_ptr(e: *const Engine) -> *const f32 {
    unsafe {
        if e.is_null() {
            std::ptr::null()
        } else {
            (*e).agents_buf.as_ptr()
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_agents_count(e: *const Engine) -> u32 {
    unsafe {
        if e.is_null() {
            0
        } else {
            (*e).agents_buf.len() as u32 / nx_agents_stride() as u32
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_agents_stride() -> u32 {
    nx_agents::AGENT_STRIDE as u32
}

#[no_mangle]
pub extern "C" fn nx_settlements_ptr(e: *const Engine) -> *const f32 {
    unsafe {
        if e.is_null() {
            std::ptr::null()
        } else {
            (*e).set_buf.as_ptr()
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_settlements_count(e: *const Engine) -> u32 {
    unsafe {
        if e.is_null() {
            0
        } else {
            (*e).set_buf.len() as u32 / 10
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_settlement_stride() -> u32 {
    10
}

/// Shared spatial-hash build info for the renderer (agents X/Y snapshot).
#[no_mangle]
pub extern "C" fn nx_snap_ptr(e: *const Engine) -> *const f32 {
    unsafe {
        if e.is_null() {
            std::ptr::null()
        } else {
            (*e).snap.as_ptr()
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_snap_count(e: *const Engine) -> u32 {
    unsafe {
        if e.is_null() {
            0
        } else {
            (*e).snap.len() as u32 / 4
        }
    }
}

/// --- JSON query API ----------------------------------------------------
/// Writes a JSON document into the engine scratch buffer and returns a
/// pointer into it; length via nx_json_len. Values `a`/`b` are query args
/// (civ id, sequence number, limits — see docs/ABI.md).

#[no_mangle]
pub extern "C" fn nx_json(e: *mut Engine, cmd: u32, a: f64, b: f64) -> *const u8 {
    let eng = unsafe {
        if e.is_null() {
            return std::ptr::null();
        }
        &mut *e
    };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        json_api::dispatch(eng, cmd, a, b);
    }));
    if r.is_err() {
        eng.scratch.clear();
        eng.scratch.extend_from_slice(b"{\"error\":\"panic\"}");
    }
    eng.scratch.as_ptr()
}

#[no_mangle]
pub extern "C" fn nx_json_len(e: *const Engine) -> u32 {
    unsafe {
        if e.is_null() {
            0
        } else {
            (*e).scratch.len() as u32
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_last_error(e: *const Engine) -> *const u8 {
    unsafe {
        if e.is_null() {
            std::ptr::null()
        } else {
            (*e).error.as_ptr()
        }
    }
}

#[no_mangle]
pub extern "C" fn nx_last_error_len(e: *const Engine) -> u32 {
    unsafe {
        if e.is_null() {
            0
        } else {
            (*e).error.len() as u32
        }
    }
}

/// --- parameters ---------------------------------------------------------

#[no_mangle]
pub extern "C" fn nx_set_param(e: *mut Engine, id: u32, value: f64) {
    let eng = unsafe {
        if e.is_null() {
            return;
        }
        &mut *e
    };
    eng.params.set(id, value);
}

#[no_mangle]
pub extern "C" fn nx_get_param(e: *const Engine, id: u32) -> f64 {
    unsafe {
        if e.is_null() {
            return f64::NAN;
        }
        (*e).params.get(id)
    }
}
