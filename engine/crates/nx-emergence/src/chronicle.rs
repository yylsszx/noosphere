//! The chronicle: an ordered event log with sequence numbers, fetched
//! incrementally (`events after seq N`). This is both the UI's history feed
//! and the copilot's source of truth about what happened.

use nx_core::events::{Event, EventKind};
use nx_core::JsonWriter;
use std::collections::VecDeque;

pub struct Chronicle {
    events: VecDeque<Event>,
    seq: u64,
    cap: usize,
    /// Counters per kind (for stats).
    pub counts: [u32; 32],
}

impl Chronicle {
    pub fn new(cap: usize) -> Self {
        Chronicle {
            events: VecDeque::with_capacity(cap.min(4096)),
            seq: 0,
            cap,
            counts: [0; 32],
        }
    }

    pub fn push(
        &mut self,
        tick: u64,
        kind: EventKind,
        severity: f32,
        x: f32,
        y: f32,
        text: String,
    ) {
        self.seq += 1;
        let kid = kind.id() as usize;
        if kid < 32 {
            self.counts[kid] += 1;
        }
        if self.events.len() >= self.cap {
            self.events.pop_front();
        }
        self.events.push_back(Event {
            seq: self.seq,
            tick,
            kind: kind.id(),
            severity: severity.clamp(0.0, 1.0),
            x,
            y,
            text,
        });
    }

    /// Latest sequence number.
    pub fn last_seq(&self) -> u64 {
        self.seq
    }

    /// Serialize events with seq > after, newest first, at most `limit`.
    pub fn write_json_after(&self, out: &mut JsonWriter, after: u64, limit: usize) {
        out.begin_arr();
        let mut n = 0;
        for e in self.events.iter().rev() {
            if e.seq <= after || n >= limit {
                break;
            }
            out.begin_obj();
            out.key_int("seq", e.seq as i64);
            out.key_int("tick", e.tick as i64);
            out.key_int("kind", e.kind as i64);
            out.key_num("sev", e.severity as f64);
            out.key_num("x", e.x as f64);
            out.key_num("y", e.y as f64);
            out.key_str("text", &e.text);
            out.end_obj();
            n += 1;
        }
        out.end_arr();
    }

    /// Most severe recent events (the "big history" digest).
    pub fn write_digest_json(&self, out: &mut JsonWriter, limit: usize) {
        let mut best: Vec<&Event> = self.events.iter().collect();
        best.sort_by(|a, b| b.severity.partial_cmp(&a.severity).unwrap_or(std::cmp::Ordering::Equal));
        out.begin_arr();
        for e in best.into_iter().take(limit) {
            out.begin_obj();
            out.key_int("seq", e.seq as i64);
            out.key_int("tick", e.tick as i64);
            out.key_int("kind", e.kind as i64);
            out.key_num("sev", e.severity as f64);
            out.key_num("x", e.x as f64);
            out.key_num("y", e.y as f64);
            out.key_str("text", &e.text);
            out.end_obj();
        }
        out.end_arr();
    }
}
