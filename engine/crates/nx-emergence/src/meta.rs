//! The Noosphere meta-network — layer 3 of the civilization neural stack.
//!
//! A real MLP trained by online regression on the *actual* observed global
//! state of the whole system. Its inputs are the world's macro features
//! (total population, mean tech, war intensity, trade density, cultural
//! alignment, integration index, era…); its outputs forecast the next
//! sampled state. It is the closest thing to "the system thinking about
//! itself" — and every UI surface exposes its real loss, so anyone can
//! verify the learning is genuine.

use nx_core::rng::Rng;
use nx_core::RingF32;
use nx_neural::mlp::Adam;
use nx_neural::Mlp;

/// Global feature vector dimension (input of the meta network).
pub const GLOBAL_FEATURES: usize = 24;

/// Forecast outputs.
pub const FORECAST_DIM: usize = 6;
pub const FORECAST_LABELS_ZH: [&str; FORECAST_DIM] = [
    "人口变化", "创新速度", "冲突风险", "整合趋势", "崩溃风险", "联系强度",
];

pub struct NoosphereMeta {
    pub net: Mlp,
    opt: Option<Adam>,
    /// Previous global features (for transition training).
    prev: [f32; GLOBAL_FEATURES],
    has_prev: bool,
    pub loss_hist: RingF32,
    pub grad_hist: RingF32,
    pub steps: u64,
    /// Latest forward forecast (for the UI).
    pub last_forecast: [f32; FORECAST_DIM],
}

impl NoosphereMeta {
    pub fn new(rng: &mut Rng) -> Self {
        let net = Mlp::new(rng, &[GLOBAL_FEATURES, 32, 16, FORECAST_DIM]);
        let opt = Some(Adam::new(&net, 0.01));
        NoosphereMeta {
            net,
            opt,
            prev: [0.0; GLOBAL_FEATURES],
            has_prev: false,
            loss_hist: RingF32::new(1024),
            grad_hist: RingF32::new(1024),
            steps: 0,
            last_forecast: [0.0; FORECAST_DIM],
        }
    }

    /// Observe a new global feature vector: forecast, then train on the
    /// *observed* previous→current transition. Real online regression.
    pub fn observe(&mut self, features: &[f32; GLOBAL_FEATURES]) -> f32 {
        // forecast current from previous
        if self.has_prev {
            let pred = self.net.forward(&self.prev);
            let mut grad = [0.0f32; FORECAST_DIM];
            let mut loss = 0.0f32;
            for i in 0..FORECAST_DIM {
                // target: the actual observed delta of the compacted forecast
                // signals (first FORECAST_DIM of features are normalized
                // proxies of what we forecast).
                let target = features[i];
                let d = pred[i] - target;
                grad[i] = d;
                loss += d * d;
            }
            self.net.zero_grads();
            self.net.backward(&grad);
            if let Some(o) = self.opt.as_mut() {
                o.step(&mut self.net, 1.0);
            }
            self.loss_hist.push(loss * 0.5);
            self.grad_hist.push(self.net.last_grad_norm);
            self.steps += 1;
        }
        // predict the future from now
        let out = self.net.forward(features);
        self.last_forecast = [
            out[0], out[1], out[2], out[3], out[4], out[5],
        ];
        self.prev = *features;
        self.has_prev = true;
        self.loss_hist.last()
    }

    /// Loss curve downsampled to `points` (for UI sparklines).
    pub fn loss_curve(&self, points: usize) -> Vec<f32> {
        let n = self.loss_hist.len();
        if n == 0 {
            return Vec::new();
        }
        let k = points.min(n);
        let mut out = Vec::with_capacity(k);
        for b in 0..k {
            let i0 = b * n / k;
            let i1 = ((b + 1) * n / k).max(i0 + 1);
            let mut s = 0.0;
            let mut c = 0;
            for i in i0..i1.min(n) {
                s += self.loss_hist.get(i);
                c += 1;
            }
            out.push(if c > 0 { s / c as f32 } else { 0.0 });
        }
        out
    }

    pub fn write_json(&self, out: &mut nx_core::JsonWriter) {
        out.key_int("steps", self.steps as i64);
        out.key_int("params", self.net.total_params as i64);
        out.key_num("loss", self.loss_hist.last() as f64);
        out.key_num("gradNorm", self.grad_hist.last() as f64);
        out.key_num_arr("forecast", &self.last_forecast);
        out.key_num_arr("forecastLabelsZh", &[0.0; 0]); // placeholder replaced by caller
    }
}
