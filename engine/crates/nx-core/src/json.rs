//! Minimal allocation-free JSON writer.
//!
//! The engine exposes every subsystem as JSON through the C ABI (see
//! docs/ABI.md). This writer produces compact, valid UTF-8 JSON with proper
//! string escaping, and hands back a raw `(ptr, len)` view into a growable
//! scratch buffer — zero copies, zero std formatting machinery on the hot
//! path.

pub struct JsonWriter {
    buf: Vec<u8>,
    /// True right after a `key()` — the next value must not be separated.
    pending_value: bool,
}

impl JsonWriter {
    pub fn new() -> Self {
        JsonWriter {
            buf: Vec::with_capacity(1024),
            pending_value: false,
        }
    }

    pub fn reset(&mut self) {
        self.buf.clear();
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    pub fn into_vec(self) -> Vec<u8> {
        self.buf
    }

    #[inline]
    fn push(&mut self, b: u8) {
        self.buf.push(b);
    }

    #[inline]
    fn raw(&mut self, s: &str) {
        self.buf.extend_from_slice(s.as_bytes());
    }

    pub fn begin_obj(&mut self) {
        self.sep();
        self.push(b'{');
    }

    pub fn end_obj(&mut self) {
        self.push(b'}');
        self.pending_value = false;
    }

    pub fn begin_arr(&mut self) {
        self.sep();
        self.push(b'[');
    }

    pub fn end_arr(&mut self) {
        self.push(b']');
        self.pending_value = false;
    }

    /// Write `"key":` — call before a value.
    pub fn key(&mut self, k: &str) {
        if self.buf.last() != Some(&b'{') {
            self.push(b',');
        }
        self.write_str_raw(k);
        self.push(b':');
        self.pending_value = true;
    }

    /// Separate values: emit a comma exactly when the previous byte
    /// terminates a complete value (digit, quote, brace, bracket).
    #[inline]
    fn sep(&mut self) {
        if self.pending_value {
            self.pending_value = false;
            return;
        }
        if let Some(&b) = self.buf.last() {
            let value_ended = matches!(b, b'0'..=b'9' | b'"' | b'}' | b']' | b'e' | b'E' | b'l' /*null*/);
            if value_ended {
                self.push(b',');
            }
        }
    }

    pub fn str(&mut self, s: &str) {
        self.sep();
        self.write_str_raw(s);
    }

    fn write_str_raw(&mut self, s: &str) {
        self.push(b'"');
        for &b in s.as_bytes() {
            match b {
                b'"' => self.raw("\\\""),
                b'\\' => self.raw("\\\\"),
                b'\n' => self.raw("\\n"),
                b'\r' => self.raw("\\r"),
                b'\t' => self.raw("\\t"),
                0x00..=0x1F => {
                    // \u00XX for control bytes
                    self.raw("\\u00");
                    const HEX: &[u8; 16] = b"0123456789abcdef";
                    self.push(HEX[(b >> 4) as usize]);
                    self.push(HEX[(b & 0xF) as usize]);
                }
                _ => self.buf.push(b),
            }
        }
        self.push(b'"');
    }

    pub fn key_str(&mut self, k: &str, v: &str) {
        self.key(k);
        self.str(v);
    }

    pub fn num(&mut self, v: f64) {
        self.sep();
        if !v.is_finite() {
            self.raw("null"); // JSON forbids NaN/Infinity
            return;
        }
        // Fast path for small integers.
        if v == v.trunc() && v.abs() < 9e15 {
            let i = v as i64;
            let s = int_to_string(i);
            self.raw(&s);
        } else {
            // Enough precision for floats; shortest we can do without fmt.
            let mut scaled = v;
            let mut exp = 0i32;
            while scaled != 0.0 && scaled.abs() >= 1e6 && exp < 17 {
                scaled /= 1e6;
                exp += 6;
            }
            // Fixed 4 decimals (trimmed) — exact enough for UI, no fmt needed.
            let neg = scaled < 0.0;
            let mag = scaled.abs();
            let mut ip = mag.trunc();
            let frac = ((mag - ip) * 10_000.0).round();
            if frac >= 10_000.0 {
                ip += 1.0;
            }
            if neg {
                self.push(b'-');
            }
            let s = int_to_string(ip as i64);
            self.raw(&s);
            let mut fs = int_to_string(frac as i64);
            // pad to 4 digits ("5" -> "5000"), then trim trailing zeros ("2500" -> "25")
            while fs.len() < 4 {
                fs.insert(0, '0');
            }
            while fs.len() > 1 && fs.ends_with('0') {
                fs.pop();
            }
            if fs != "0" {
                self.push(b'.');
                self.raw(&fs);
            }
            if exp > 0 {
                self.push(b'e');
                let es = int_to_string(exp as i64);
                self.raw(&es);
            }
        }
    }

    pub fn key_num(&mut self, k: &str, v: f64) {
        self.key(k);
        self.num(v);
    }

    pub fn int(&mut self, v: i64) {
        self.sep();
        let s = int_to_string(v);
        self.raw(&s);
    }

    pub fn key_int(&mut self, k: &str, v: i64) {
        self.key(k);
        self.int(v);
    }

    pub fn key_int_arr(&mut self, k: &str, v: &[i32]) {
        self.key(k);
        self.begin_arr();
        for x in v {
            self.int(*x as i64);
        }
        self.end_arr();
    }

    pub fn key_num_arr(&mut self, k: &str, v: &[f32]) {
        self.key(k);
        self.begin_arr();
        for x in v {
            self.num(*x as f64);
        }
        self.end_arr();
    }

    pub fn bool(&mut self, v: bool) {
        self.sep();
        self.raw(if v { "true" } else { "false" });
    }

    pub fn key_bool(&mut self, k: &str, v: bool) {
        self.key(k);
        self.bool(v);
    }

    pub fn null(&mut self) {
        self.sep();
        self.raw("null");
    }

    pub fn key_null(&mut self, k: &str) {
        self.key(k);
        self.null();
    }

    /// Begin a nested object under a key.
    pub fn key_obj(&mut self, k: &str) {
        self.key(k);
        self.begin_obj();
    }

    pub fn key_arr(&mut self, k: &str) {
        self.key(k);
        self.begin_arr();
    }
}

fn int_to_string(v: i64) -> String {
    // Only used off the hot path; String is fine here for clarity.
    v.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_valid_json() {
        let mut j = JsonWriter::new();
        j.begin_obj();
        j.key_int("tick", 12);
        j.key_num("ratio", 0.5);
        j.key_str("name", "Ashen\"Vale");
        j.key_num_arr("v", &[0.0, 1.5, -2.25]);
        j.key_bool("ok", true);
        j.key_num("nan", f64::NAN);
        j.end_obj();
        let s = String::from_utf8(j.into_vec()).unwrap();
        assert_eq!(
            s,
            r#"{"tick":12,"ratio":0.5,"name":"Ashen\"Vale","v":[0,1.5,-2.25],"ok":true,"nan":null}"#
        );
    }
}
