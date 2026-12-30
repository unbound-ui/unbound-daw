use super::filters::BiquadFilter;
use super::params::PinkNoiseTestMode;

const DEFAULT_SEED: u64 = 0x51A7_C3E9_2B4D_8F61;

#[derive(Debug, Clone, Copy)]
pub struct PinkNoiseSource {
    rng_state: u64,
    b0: f32,
    b1: f32,
    b2: f32,
    b3: f32,
    b4: f32,
    b5: f32,
    b6: f32,
    screen_hp: BiquadFilter,
    screen_lp: BiquadFilter,
    lfe_hp: BiquadFilter,
    lfe_lp: BiquadFilter,
    mode: PinkNoiseTestMode,
    sample_rate_hz: f32,
}

impl PinkNoiseSource {
    pub fn new(sample_rate_hz: f32, mode: PinkNoiseTestMode) -> Self {
        let mut source = Self {
            rng_state: DEFAULT_SEED,
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            b3: 0.0,
            b4: 0.0,
            b5: 0.0,
            b6: 0.0,
            screen_hp: BiquadFilter::identity(),
            screen_lp: BiquadFilter::identity(),
            lfe_hp: BiquadFilter::identity(),
            lfe_lp: BiquadFilter::identity(),
            mode,
            sample_rate_hz,
        };
        source.configure(sample_rate_hz, mode);
        source
    }

    pub fn configure(&mut self, sample_rate_hz: f32, mode: PinkNoiseTestMode) {
        self.mode = mode;
        if (self.sample_rate_hz - sample_rate_hz).abs() > 1e-3 || !self.sample_rate_hz.is_finite() {
            self.sample_rate_hz = sample_rate_hz;
        }
        let q = core::f32::consts::FRAC_1_SQRT_2;
        self.screen_hp.set_high_pass(sample_rate_hz, 500.0, q);
        self.screen_lp.set_low_pass(sample_rate_hz, 2000.0, q);
        self.lfe_hp.set_high_pass(sample_rate_hz, 20.0, q);
        self.lfe_lp.set_low_pass(sample_rate_hz, 120.0, q);
    }

    pub fn reset(&mut self) {
        self.rng_state = DEFAULT_SEED;
        self.b0 = 0.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.b3 = 0.0;
        self.b4 = 0.0;
        self.b5 = 0.0;
        self.b6 = 0.0;
        self.screen_hp.reset();
        self.screen_lp.reset();
        self.lfe_hp.reset();
        self.lfe_lp.reset();
    }

    #[inline]
    fn next_white(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        let normalized = ((x >> 40) as u32) as f32 / ((1u32 << 24) as f32);
        normalized * 2.0 - 1.0
    }

    #[inline]
    fn next_pink_raw(&mut self) -> f32 {
        let white = self.next_white();
        self.b0 = 0.99886 * self.b0 + white * 0.0555179;
        self.b1 = 0.99332 * self.b1 + white * 0.0750759;
        self.b2 = 0.96900 * self.b2 + white * 0.1538520;
        self.b3 = 0.86650 * self.b3 + white * 0.3104856;
        self.b4 = 0.55000 * self.b4 + white * 0.5329522;
        self.b5 = -0.7616 * self.b5 - white * 0.0168980;
        let pink =
            self.b0 + self.b1 + self.b2 + self.b3 + self.b4 + self.b5 + self.b6 + white * 0.5362;
        self.b6 = white * 0.115926;
        pink * 0.11
    }

    #[inline]
    pub fn next_sample(&mut self, target_rms_linear: f32) -> f32 {
        match self.mode {
            PinkNoiseTestMode::Off => 0.0,
            PinkNoiseTestMode::FullBandPink => self.next_pink_raw() * target_rms_linear * 4.5,
            PinkNoiseTestMode::BandLimitedScreen500To2000Hz => {
                let raw = self.next_pink_raw();
                let hp = self.screen_hp.process(raw);
                let bp = self.screen_lp.process(hp);
                bp * target_rms_linear * 14.5
            }
            PinkNoiseTestMode::BandLimitedLfe20To120Hz => {
                let raw = self.next_pink_raw();
                let hp = self.lfe_hp.process(raw);
                let bp = self.lfe_lp.process(hp);
                bp * target_rms_linear * 11.6
            }
        }
    }
}
