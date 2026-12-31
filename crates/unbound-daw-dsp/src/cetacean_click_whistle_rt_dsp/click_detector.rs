pub struct OdontoceteClickDetector {
    sample_rate_hz: f32,
    tk_threshold: f32,
    prev_sample_1: f32,
    prev_sample_2: f32,
    samples_since_click: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ClickStepResult {
    pub tk_energy: f32,
    pub triggered: bool,
    pub estimated_ici_ms: Option<f32>,
}

impl OdontoceteClickDetector {
    pub fn new(sample_rate_hz: f32, tk_threshold: f32) -> Self {
        Self {
            sample_rate_hz,
            tk_threshold,
            prev_sample_1: 0.0,
            prev_sample_2: 0.0,
            samples_since_click: 0,
        }
    }

    pub fn reset(&mut self) {
        self.prev_sample_1 = 0.0;
        self.prev_sample_2 = 0.0;
        self.samples_since_click = 0;
    }

    #[inline]
    pub fn step(&mut self, clean: f32) -> ClickStepResult {
        let tk_energy =
            (self.prev_sample_1 * self.prev_sample_1 - clean * self.prev_sample_2).abs();
        self.prev_sample_2 = self.prev_sample_1;
        self.prev_sample_1 = clean;

        if tk_energy >= self.tk_threshold {
            let estimated_ici_ms = if self.samples_since_click > 0 {
                Some(self.samples_since_click as f32 * 1000.0 / self.sample_rate_hz)
            } else {
                None
            };
            self.samples_since_click = 0;
            ClickStepResult {
                tk_energy,
                triggered: true,
                estimated_ici_ms,
            }
        } else {
            self.samples_since_click = self.samples_since_click.saturating_add(1);
            ClickStepResult {
                tk_energy,
                triggered: false,
                estimated_ici_ms: None,
            }
        }
    }
}
