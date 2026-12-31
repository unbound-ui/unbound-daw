use core::f32::consts::FRAC_PI_2;

pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqualPowerGains {
    pub outgoing: f32,
    pub incoming: f32,
}

#[inline]
pub fn sanitize_sample_rate_hz(sample_rate_hz: f32) -> f32 {
    if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
        sample_rate_hz
    } else {
        DEFAULT_SAMPLE_RATE_HZ
    }
}

#[inline]
pub fn ms_to_frames(sample_rate_hz: f32, duration_ms: f32) -> u64 {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
        || !duration_ms.is_finite()
        || duration_ms <= 0.0
    {
        return 0;
    }
    let frames = (f64::from(sample_rate_hz) * f64::from(duration_ms) / 1000.0).round();
    if !frames.is_finite() || frames <= 0.0 {
        0
    } else if frames >= u64::MAX as f64 {
        u64::MAX
    } else {
        frames as u64
    }
}

#[inline]
pub fn equal_power_gains(progress: f32) -> EqualPowerGains {
    let clamped = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let angle = clamped * FRAC_PI_2;
    EqualPowerGains {
        outgoing: angle.cos(),
        incoming: angle.sin(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SongCrossfader {
    sample_rate_hz: f32,
    active: bool,
    current_frame: u64,
    total_frames: u64,
    progress: f32,
}

impl SongCrossfader {
    pub fn new(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz: sanitize_sample_rate_hz(sample_rate_hz),
            active: false,
            current_frame: 0,
            total_frames: 0,
            progress: 0.0,
        }
    }

    pub fn begin(&mut self, duration_ms: f32) {
        let frames = ms_to_frames(self.sample_rate_hz, duration_ms);
        if frames == 0 {
            self.active = false;
            self.current_frame = 0;
            self.total_frames = 0;
            self.progress = 1.0;
        } else {
            self.active = true;
            self.current_frame = 0;
            self.total_frames = frames;
            self.progress = 0.0;
        }
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    #[inline]
    pub const fn progress(&self) -> f32 {
        self.progress
    }

    #[inline]
    pub fn next_frame_gains(&mut self) -> EqualPowerGains {
        if self.active && self.total_frames > 0 {
            self.current_frame = self.current_frame.saturating_add(1);
            if self.current_frame >= self.total_frames {
                self.current_frame = self.total_frames;
                self.active = false;
                self.progress = 1.0;
            } else {
                self.progress = ((self.current_frame as f64) / (self.total_frames as f64)) as f32;
                self.progress = self.progress.clamp(0.0, 1.0);
            }
        }
        equal_power_gains(self.progress)
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.current_frame = 0;
        self.total_frames = 0;
        self.progress = 0.0;
    }
}
