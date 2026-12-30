//! Bounded measurements with explicit proxy names; never claim display-photon timing.

use std::collections::BTreeMap;

#[derive(Default)]
pub struct Metrics {
    pub baseline: bool,
    ready: Option<std::time::Duration>,
    case: Option<usize>,
    pub values: BTreeMap<String, Vec<f64>>,
}

impl Metrics {
    /// Enable the explicit timed workload only for opted-in window hosts.
    pub fn for_host() -> Self {
        Self {
            baseline: std::env::var("RITA_M2_BASELINE").as_deref() == Ok("1"),
            ..Default::default()
        }
    }

    /// Warm all combinations, then sample a single 120 s path; omit warmup and exit padding.
    pub fn begin_sample(
        &mut self,
        runtime: &mut crate::runtime::Runtime,
        elapsed: std::time::Duration,
    ) {
        if self.baseline {
            if runtime.scene_objects == 0 || !runtime.settings_loaded() {
                return;
            }
            let t = (elapsed - *self.ready.get_or_insert(elapsed)).as_secs_f64() - 30.;
            let case = runtime.sample_baseline(if t < 0. { t * 4. } else { t });
            self.case = (0.0..120.).contains(&t).then_some(case);
        }
    }

    /// Record up to 20,000 samples per metric to bound diagnostics memory.
    pub fn record(&mut self, name: &str, value: f64) {
        if self.baseline {
            let Some(case) = self.case else {
                return;
            };
            let samples = self.values.entry(format!("case{case}_{name}")).or_default();
            if samples.len() < 20000 && value.is_finite() {
                samples.push(value);
            }
        }
        let samples = self.values.entry(name.into()).or_default();
        if samples.len() < 20_000 && value.is_finite() {
            samples.push(value);
        }
    }

    /// Serialize nearest-rank quantiles and sample counts as a JSON object.
    pub fn report(&self) -> serde_json::Value {
        let mut result = serde_json::Map::new();
        for (name, values) in &self.values {
            let mut sorted = values.clone();
            sorted.sort_by(f64::total_cmp);
            if !sorted.is_empty() {
                result.insert(
                    name.clone(),
                    serde_json::json!({"count": sorted.len(),
                    "p50": percentile(&sorted, 0.50), "p95": percentile(&sorted, 0.95),
                    "p99": percentile(&sorted, 0.99), "max": sorted.last()}),
                );
            }
        }
        result.into()
    }
}

/// Select a nearest-rank quantile from nonempty sorted data.
fn percentile(sorted: &[f64], q: f64) -> f64 {
    sorted[((sorted.len() as f64 * q).ceil() as usize)
        .saturating_sub(1)
        .min(sorted.len() - 1)]
}
