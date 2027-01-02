#![cfg_attr(not(test), no_std)]

use core::fmt;

const LN_10: f32 = 2.302_585_1;
const LN_2: f32 = 0.693_147_2;
const PI: f32 = core::f32::consts::PI;
const DB_TO_LN: f32 = LN_10 / 20.0;
const LN_TO_DB: f32 = 20.0 / LN_10;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_BIAS_POINT: f32 = -1.0;
const MAX_BIAS_POINT: f32 = 1.0;
const MIN_CATHODE_TAU_MS: f32 = 2.0;
const MAX_CATHODE_TAU_MS: f32 = 250.0;
const MIN_SAG_ATTACK_MS: f32 = 0.5;
const MAX_SAG_ATTACK_MS: f32 = 80.0;
const MIN_SAG_RELEASE_MS: f32 = 15.0;
const MAX_SAG_RELEASE_MS: f32 = 800.0;
const MIN_DC_BLOCK_HZ: f32 = 5.0;
const MAX_DC_BLOCK_HZ: f32 = 80.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 24.0;
const MIN_B_PLUS_RATIO: f32 = 0.45;
const MIN_LIN_FLOOR: f32 = 1.0e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeSagError {
    InvalidSampleRate,
    InvalidParameter,
    BufferLengthMismatch,
    ChannelCountMismatch,
    NonFiniteInput,
}

impl TriodeSagError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（8000 Hz 至 384000 Hz）",
            Self::InvalidParameter => "三极管饱和参数非法或超出有效范围",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::ChannelCountMismatch => "交错立体声缓冲区采样数必须为偶数",
            Self::NonFiniteInput => "输入音频缓冲区包含非有限浮点值（NaN 或 Inf）",
        }
    }
}

impl fmt::Display for TriodeSagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeModelKind {
    Triode12Ax7,
    Triode12Au7,
    Triode12At7,
    Triode6Sn7,
    TriodeEl84,
}

#[derive(Debug, Clone, Copy)]
struct TubeModelParams {
    gain_scale: f32,
    grid_offset: f32,
    pos_asym: f32,
    neg_asym: f32,
    knee: f32,
    cathode_feedback: f32,
    miller_cutoff_hz: f32,
    grid_threshold: f32,
}

impl TriodeModelKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Triode12Ax7 => "12AX7 高增益三极管",
            Self::Triode12Au7 => "12AU7 低增益宽余量三极管",
            Self::Triode12At7 => "12AT7 中增益平衡三极管",
            Self::Triode6Sn7 => "6SN7 复古母带三极管",
            Self::TriodeEl84 => "EL84 三极接法柔韧下陷管",
        }
    }

    fn params(self) -> TubeModelParams {
        match self {
            Self::Triode12Ax7 => TubeModelParams {
                gain_scale: 1.85,
                grid_offset: 0.14,
                pos_asym: 1.18,
                neg_asym: 0.78,
                knee: 0.85,
                cathode_feedback: 0.34,
                miller_cutoff_hz: 16_500.0,
                grid_threshold: 0.58,
            },
            Self::Triode12Au7 => TubeModelParams {
                gain_scale: 1.15,
                grid_offset: 0.08,
                pos_asym: 1.08,
                neg_asym: 0.90,
                knee: 1.15,
                cathode_feedback: 0.24,
                miller_cutoff_hz: 24_000.0,
                grid_threshold: 0.78,
            },
            Self::Triode12At7 => TubeModelParams {
                gain_scale: 1.48,
                grid_offset: 0.11,
                pos_asym: 1.12,
                neg_asym: 0.84,
                knee: 0.98,
                cathode_feedback: 0.29,
                miller_cutoff_hz: 20_000.0,
                grid_threshold: 0.66,
            },
            Self::Triode6Sn7 => TubeModelParams {
                gain_scale: 1.32,
                grid_offset: 0.12,
                pos_asym: 1.14,
                neg_asym: 0.82,
                knee: 1.08,
                cathode_feedback: 0.27,
                miller_cutoff_hz: 22_000.0,
                grid_threshold: 0.72,
            },
            Self::TriodeEl84 => TubeModelParams {
                gain_scale: 1.70,
                grid_offset: 0.17,
                pos_asym: 1.24,
                neg_asym: 0.72,
                knee: 0.80,
                cathode_feedback: 0.42,
                miller_cutoff_hz: 14_500.0,
                grid_threshold: 0.52,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RectifierSagKind {
    SolidState,
    Tube5Ar4,
    Tube5U4Gb,
    Tube5Y3Gt,
}

#[derive(Debug, Clone, Copy)]
struct RectifierParams {
    sag_resistance: f32,
    attack_scale: f32,
    release_scale: f32,
    max_sag_ratio: f32,
}

impl RectifierSagKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SolidState => "固态整流（紧致电源轨）",
            Self::Tube5Ar4 => "5AR4 胆整流（温和下陷）",
            Self::Tube5U4Gb => "5U4GB 胆整流（经典复古下陷）",
            Self::Tube5Y3Gt => "5Y3GT 胆整流（深度软压缩下陷）",
        }
    }

    fn params(self) -> RectifierParams {
        match self {
            Self::SolidState => RectifierParams {
                sag_resistance: 0.16,
                attack_scale: 0.55,
                release_scale: 0.50,
                max_sag_ratio: 0.14,
            },
            Self::Tube5Ar4 => RectifierParams {
                sag_resistance: 0.42,
                attack_scale: 0.90,
                release_scale: 0.95,
                max_sag_ratio: 0.28,
            },
            Self::Tube5U4Gb => RectifierParams {
                sag_resistance: 0.68,
                attack_scale: 1.25,
                release_scale: 1.35,
                max_sag_ratio: 0.40,
            },
            Self::Tube5Y3Gt => RectifierParams {
                sag_resistance: 0.92,
                attack_scale: 1.65,
                release_scale: 1.80,
                max_sag_ratio: 0.52,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversampleFactor {
    X1,
    X2,
    X4,
}

impl OversampleFactor {
    pub fn multiplier(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::X1 => "1 倍原生采样",
            Self::X2 => "2 倍过采样",
            Self::X4 => "4 倍过采样",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    DualMono,
    LinkedSag,
    MidSide,
}

impl StereoLinkMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DualMono => "双单声道独立偏置",
            Self::LinkedSag => "联动电源轨下陷",
            Self::MidSide => "中侧（M/S）分离处理",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeSagConfig {
    pub sample_rate_hz: f32,
    pub model: TriodeModelKind,
    pub rectifier: RectifierSagKind,
    pub oversample: OversampleFactor,
    pub stereo_link: StereoLinkMode,
    pub drive_db: f32,
    pub bias_point: f32,
    pub cathode_bypass_ratio: f32,
    pub cathode_tau_ms: f32,
    pub sag_depth: f32,
    pub sag_attack_ms: f32,
    pub sag_release_ms: f32,
    pub dc_block_hz: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub auto_gain: bool,
}

impl Default for TriodeSagConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            model: TriodeModelKind::Triode12Ax7,
            rectifier: RectifierSagKind::Tube5U4Gb,
            oversample: OversampleFactor::X2,
            stereo_link: StereoLinkMode::LinkedSag,
            drive_db: 6.0,
            bias_point: 0.0,
            cathode_bypass_ratio: 0.75,
            cathode_tau_ms: 28.0,
            sag_depth: 0.35,
            sag_attack_ms: 6.0,
            sag_release_ms: 140.0,
            dc_block_hz: 18.0,
            mix: 1.0,
            output_trim_db: 0.0,
            auto_gain: true,
        }
    }
}

impl TriodeSagConfig {
    pub fn validate(&self) -> Result<(), TriodeSagError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TriodeSagError::InvalidSampleRate);
        }
        let params_ok = self.drive_db.is_finite()
            && (MIN_DRIVE_DB..=MAX_DRIVE_DB).contains(&self.drive_db)
            && self.bias_point.is_finite()
            && (MIN_BIAS_POINT..=MAX_BIAS_POINT).contains(&self.bias_point)
            && self.cathode_bypass_ratio.is_finite()
            && (0.0..=1.0).contains(&self.cathode_bypass_ratio)
            && self.cathode_tau_ms.is_finite()
            && (MIN_CATHODE_TAU_MS..=MAX_CATHODE_TAU_MS).contains(&self.cathode_tau_ms)
            && self.sag_depth.is_finite()
            && (0.0..=1.0).contains(&self.sag_depth)
            && self.sag_attack_ms.is_finite()
            && (MIN_SAG_ATTACK_MS..=MAX_SAG_ATTACK_MS).contains(&self.sag_attack_ms)
            && self.sag_release_ms.is_finite()
            && (MIN_SAG_RELEASE_MS..=MAX_SAG_RELEASE_MS).contains(&self.sag_release_ms)
            && self.dc_block_hz.is_finite()
            && (MIN_DC_BLOCK_HZ..=MAX_DC_BLOCK_HZ).contains(&self.dc_block_hz)
            && self.mix.is_finite()
            && (0.0..=1.0).contains(&self.mix)
            && self.output_trim_db.is_finite()
            && (MIN_TRIM_DB..=MAX_TRIM_DB).contains(&self.output_trim_db);
        if !params_ok {
            return Err(TriodeSagError::InvalidParameter);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct TriodeChannelState {
    cathode_v: f32,
    plate_current_env: f32,
    dc_x1: f32,
    dc_y1: f32,
    miller_z1: f32,
    aa_z1: f32,
    aa_z2: f32,
    prev_in: f32,
    b_plus_ratio: f32,
    grid_conduction: f32,
}

impl TriodeChannelState {
    fn reset(&mut self) {
        self.cathode_v = 0.0;
        self.plate_current_env = 0.0;
        self.dc_x1 = 0.0;
        self.dc_y1 = 0.0;
        self.miller_z1 = 0.0;
        self.aa_z1 = 0.0;
        self.aa_z2 = 0.0;
        self.prev_in = 0.0;
        self.b_plus_ratio = 1.0;
        self.grid_conduction = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeSagTelemetry {
    pub peak_in: f32,
    pub peak_out: f32,
    pub b_plus_ratio: f32,
    pub sag_drop_pct: f32,
    pub cathode_bias_v: f32,
    pub even_harmonic_drive: f32,
    pub grid_conduction: f32,
    pub compression_db: f32,
    pub processed_frames: u64,
}

impl Default for TriodeSagTelemetry {
    fn default() -> Self {
        Self {
            peak_in: 0.0,
            peak_out: 0.0,
            b_plus_ratio: 1.0,
            sag_drop_pct: 0.0,
            cathode_bias_v: 0.0,
            even_harmonic_drive: 0.0,
            grid_conduction: 0.0,
            compression_db: 0.0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DerivedCoeffs {
    tube: TubeModelParams,
    rect: RectifierParams,
    oversample_steps: usize,
    cathode_alpha: f32,
    sag_atk_alpha: f32,
    sag_rel_alpha: f32,
    dc_r: f32,
    miller_alpha: f32,
    aa_alpha: f32,
    drive_lin: f32,
    trim_lin: f32,
    auto_comp_lin: f32,
}

impl DerivedCoeffs {
    fn from_config(config: TriodeSagConfig) -> Self {
        let tube = config.model.params();
        let rect = config.rectifier.params();
        let oversample_steps = config.oversample.multiplier();
        let eff_sr = config.sample_rate_hz * (oversample_steps as f32);
        let cathode_alpha = one_pole_alpha(config.cathode_tau_ms, eff_sr);
        let sag_atk_alpha = one_pole_alpha(config.sag_attack_ms * rect.attack_scale, eff_sr);
        let sag_rel_alpha = one_pole_alpha(config.sag_release_ms * rect.release_scale, eff_sr);
        let dc_w = 2.0 * PI * min_f32(config.dc_block_hz, config.sample_rate_hz * 0.1)
            / config.sample_rate_hz;
        let dc_r = clamp_f32(exp_f32(-dc_w), 0.85, 0.9999);
        let miller_fc = min_f32(tube.miller_cutoff_hz, eff_sr * 0.42);
        let miller_alpha = one_pole_cutoff_alpha(miller_fc, eff_sr);
        let aa_fc = min_f32(config.sample_rate_hz * 0.42, eff_sr * 0.42);
        let aa_alpha = one_pole_cutoff_alpha(aa_fc, eff_sr);
        let drive_lin = db_to_lin(config.drive_db);
        let trim_lin = db_to_lin(config.output_trim_db);
        let auto_comp_lin = if config.auto_gain {
            let norm_drive = max_f32(config.drive_db, 0.0) * 0.52;
            let base = db_to_lin(-norm_drive);
            clamp_f32(base / max_f32(tube.gain_scale * 0.72, 0.65), 0.20, 1.35)
        } else {
            1.0
        };
        Self {
            tube,
            rect,
            oversample_steps,
            cathode_alpha,
            sag_atk_alpha,
            sag_rel_alpha,
            dc_r,
            miller_alpha,
            aa_alpha,
            drive_lin,
            trim_lin,
            auto_comp_lin,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TriodeCathodeBiasSagDsp {
    config: TriodeSagConfig,
    coeffs: DerivedCoeffs,
    channels: [TriodeChannelState; 2],
    shared_sag_env: f32,
    shared_b_plus_ratio: f32,
    telemetry: TriodeSagTelemetry,
}

impl Default for TriodeCathodeBiasSagDsp {
    fn default() -> Self {
        let config = TriodeSagConfig::default();
        let coeffs = DerivedCoeffs::from_config(config);
        let mut ch0 = TriodeChannelState::default();
        let mut ch1 = TriodeChannelState::default();
        ch0.b_plus_ratio = 1.0;
        ch1.b_plus_ratio = 1.0;
        Self {
            config,
            coeffs,
            channels: [ch0, ch1],
            shared_sag_env: 0.0,
            shared_b_plus_ratio: 1.0,
            telemetry: TriodeSagTelemetry::default(),
        }
    }
}

impl TriodeCathodeBiasSagDsp {
    pub fn new(config: TriodeSagConfig) -> Result<Self, TriodeSagError> {
        config.validate()?;
        let coeffs = DerivedCoeffs::from_config(config);
        let mut ch0 = TriodeChannelState::default();
        let mut ch1 = TriodeChannelState::default();
        ch0.b_plus_ratio = 1.0;
        ch1.b_plus_ratio = 1.0;
        Ok(Self {
            config,
            coeffs,
            channels: [ch0, ch1],
            shared_sag_env: 0.0,
            shared_b_plus_ratio: 1.0,
            telemetry: TriodeSagTelemetry::default(),
        })
    }

    pub fn config(&self) -> TriodeSagConfig {
        self.config
    }

    pub fn set_config(&mut self, config: TriodeSagConfig) -> Result<(), TriodeSagError> {
        config.validate()?;
        self.config = config;
        self.coeffs = DerivedCoeffs::from_config(config);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
        self.shared_sag_env = 0.0;
        self.shared_b_plus_ratio = 1.0;
        self.telemetry = TriodeSagTelemetry::default();
    }

    pub fn telemetry(&self) -> TriodeSagTelemetry {
        self.telemetry
    }

    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn effective_drive_linear(&self) -> f32 {
        self.coeffs.drive_lin * self.coeffs.tube.gain_scale
    }

    pub fn process_sample_mono(&mut self, sample: f32) -> f32 {
        let dry = sanitize_f32(sample);
        let peak_in = abs_f32(dry);
        if peak_in > self.telemetry.peak_in {
            self.telemetry.peak_in = peak_in;
        }
        let wet = process_channel_core(&mut self.channels[0], dry, self.config, self.coeffs, None);
        let out = sanitize_f32(dry + (wet - dry) * self.config.mix);
        let peak_out = abs_f32(out);
        if peak_out > self.telemetry.peak_out {
            self.telemetry.peak_out = peak_out;
        }
        self.update_telemetry_from_channel(0, false);
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        out
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left);
        let dry_r = sanitize_f32(right);
        let peak_in = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        if peak_in > self.telemetry.peak_in {
            self.telemetry.peak_in = peak_in;
        }

        let (wet_l, wet_r, use_shared_sag) = match self.config.stereo_link {
            StereoLinkMode::DualMono => {
                let wl = process_channel_core(
                    &mut self.channels[0],
                    dry_l,
                    self.config,
                    self.coeffs,
                    None,
                );
                let wr = process_channel_core(
                    &mut self.channels[1],
                    dry_r,
                    self.config,
                    self.coeffs,
                    None,
                );
                (wl, wr, false)
            }
            StereoLinkMode::LinkedSag => {
                let draw = max_f32(abs_f32(dry_l), abs_f32(dry_r)) * self.coeffs.drive_lin;
                let alpha = if draw > self.shared_sag_env {
                    self.coeffs.sag_atk_alpha
                } else {
                    self.coeffs.sag_rel_alpha
                };
                self.shared_sag_env += (draw - self.shared_sag_env) * alpha;
                let sag_drop =
                    self.shared_sag_env * self.config.sag_depth * self.coeffs.rect.sag_resistance;
                let clamped_drop = min_f32(sag_drop, self.coeffs.rect.max_sag_ratio);
                let rail = clamp_f32(1.0 - clamped_drop, MIN_B_PLUS_RATIO, 1.0);
                self.shared_b_plus_ratio = rail;
                let wl = process_channel_core(
                    &mut self.channels[0],
                    dry_l,
                    self.config,
                    self.coeffs,
                    Some(rail),
                );
                let wr = process_channel_core(
                    &mut self.channels[1],
                    dry_r,
                    self.config,
                    self.coeffs,
                    Some(rail),
                );
                (wl, wr, true)
            }
            StereoLinkMode::MidSide => {
                let mid = (dry_l + dry_r) * 0.5;
                let side = (dry_l - dry_r) * 0.5;
                let wm = process_channel_core(
                    &mut self.channels[0],
                    mid,
                    self.config,
                    self.coeffs,
                    None,
                );
                let ws = process_channel_core(
                    &mut self.channels[1],
                    side,
                    self.config,
                    self.coeffs,
                    None,
                );
                (wm + ws, wm - ws, false)
            }
        };

        let out_l = sanitize_f32(dry_l + (wet_l - dry_l) * self.config.mix);
        let out_r = sanitize_f32(dry_r + (wet_r - dry_r) * self.config.mix);
        let peak_out = max_f32(abs_f32(out_l), abs_f32(out_r));
        if peak_out > self.telemetry.peak_out {
            self.telemetry.peak_out = peak_out;
        }
        self.update_telemetry_from_stereo(use_shared_sag);
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_mono_buffer(&mut self, buffer: &mut [f32]) -> Result<(), TriodeSagError> {
        for sample in buffer.iter() {
            if !sample.is_finite() {
                return Err(TriodeSagError::NonFiniteInput);
            }
        }
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
        Ok(())
    }

    pub fn process_stereo_buffers(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TriodeSagError> {
        if left.len() != right.len() {
            return Err(TriodeSagError::BufferLengthMismatch);
        }
        for (l, r) in left.iter().zip(right.iter()) {
            if !l.is_finite() || !r.is_finite() {
                return Err(TriodeSagError::NonFiniteInput);
            }
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame_stereo(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn process_stereo_interleaved(&mut self, buffer: &mut [f32]) -> Result<(), TriodeSagError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(TriodeSagError::ChannelCountMismatch);
        }
        for sample in buffer.iter() {
            if !sample.is_finite() {
                return Err(TriodeSagError::NonFiniteInput);
            }
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (ol, or) = self.process_frame_stereo(buffer[idx], buffer[idx + 1]);
            buffer[idx] = ol;
            buffer[idx + 1] = or;
            idx += 2;
        }
        Ok(())
    }

    fn update_telemetry_from_channel(&mut self, index: usize, use_shared_sag: bool) {
        let ch = self.channels[index];
        let rail = if use_shared_sag {
            self.shared_b_plus_ratio
        } else {
            ch.b_plus_ratio
        };
        let sag_drop_pct = clamp_f32((1.0 - rail) * 100.0, 0.0, 100.0);
        let bias_shift =
            abs_f32(ch.cathode_v + self.coeffs.tube.grid_offset + self.config.bias_point * 0.25);
        let fb_loss = 1.0 / (1.0 + abs_f32(ch.cathode_v) * self.coeffs.tube.cathode_feedback);
        let comp_db = max_f32(0.0, -lin_to_db(max_f32(rail * fb_loss, MIN_LIN_FLOOR)));
        self.telemetry.b_plus_ratio = rail;
        self.telemetry.sag_drop_pct = sag_drop_pct;
        self.telemetry.cathode_bias_v = ch.cathode_v;
        self.telemetry.even_harmonic_drive = clamp_f32(bias_shift, 0.0, 2.0);
        self.telemetry.grid_conduction = ch.grid_conduction;
        self.telemetry.compression_db = comp_db;
    }

    fn update_telemetry_from_stereo(&mut self, use_shared_sag: bool) {
        let c0 = self.channels[0];
        let c1 = self.channels[1];
        let rail = if use_shared_sag {
            self.shared_b_plus_ratio
        } else {
            min_f32(c0.b_plus_ratio, c1.b_plus_ratio)
        };
        let sag_drop_pct = clamp_f32((1.0 - rail) * 100.0, 0.0, 100.0);
        let cathode_v = if abs_f32(c0.cathode_v) >= abs_f32(c1.cathode_v) {
            c0.cathode_v
        } else {
            c1.cathode_v
        };
        let bias_shift =
            abs_f32(cathode_v + self.coeffs.tube.grid_offset + self.config.bias_point * 0.25);
        let fb_loss = 1.0 / (1.0 + abs_f32(cathode_v) * self.coeffs.tube.cathode_feedback);
        let comp_db = max_f32(0.0, -lin_to_db(max_f32(rail * fb_loss, MIN_LIN_FLOOR)));
        self.telemetry.b_plus_ratio = rail;
        self.telemetry.sag_drop_pct = sag_drop_pct;
        self.telemetry.cathode_bias_v = cathode_v;
        self.telemetry.even_harmonic_drive = clamp_f32(bias_shift, 0.0, 2.0);
        self.telemetry.grid_conduction = max_f32(c0.grid_conduction, c1.grid_conduction);
        self.telemetry.compression_db = comp_db;
    }
}

fn process_channel_core(
    state: &mut TriodeChannelState,
    input: f32,
    config: TriodeSagConfig,
    coeffs: DerivedCoeffs,
    forced_rail: Option<f32>,
) -> f32 {
    let steps = coeffs.oversample_steps;
    let inv_steps = 1.0 / (steps as f32);
    let mut acc = 0.0;
    let mut last_y = 0.0;
    let prev = state.prev_in;
    for s in 1..=steps {
        let frac = (s as f32) * inv_steps;
        let x_os = prev + (input - prev) * frac;
        let y_os = eval_triode_stage(state, x_os, config, coeffs, forced_rail);
        state.aa_z1 += (y_os - state.aa_z1) * coeffs.aa_alpha;
        state.aa_z2 += (state.aa_z1 - state.aa_z2) * coeffs.aa_alpha;
        last_y = if steps == 1 { y_os } else { state.aa_z2 };
        acc += last_y;
    }
    state.prev_in = input;

    let raw_out = if steps == 1 { last_y } else { acc * inv_steps };
    let dc_out = raw_out - state.dc_x1 + coeffs.dc_r * state.dc_y1;
    state.dc_x1 = raw_out;
    state.dc_y1 = sanitize_f32(dc_out);

    state.dc_y1 * coeffs.auto_comp_lin * coeffs.trim_lin
}

fn eval_triode_stage(
    state: &mut TriodeChannelState,
    sample: f32,
    config: TriodeSagConfig,
    coeffs: DerivedCoeffs,
    forced_rail: Option<f32>,
) -> f32 {
    let tube = coeffs.tube;
    let rect = coeffs.rect;
    let driven = sample * coeffs.drive_lin;

    state.miller_z1 += (driven - state.miller_z1) * coeffs.miller_alpha;
    let grid_raw = state.miller_z1;

    let grid_excess = max_f32(grid_raw - tube.grid_threshold, 0.0);
    let grid_cond = if grid_excess > 0.0 {
        let limited = grid_excess / (1.0 + grid_excess * 1.45);
        state.grid_conduction = clamp_f32(grid_excess / (0.65 + grid_excess), 0.0, 1.0);
        tube.grid_threshold + limited
    } else {
        state.grid_conduction *= 0.992;
        grid_raw
    };

    let rail = match forced_rail {
        Some(r) => r,
        None => {
            let draw = abs_f32(grid_cond);
            let alpha = if draw > state.plate_current_env {
                coeffs.sag_atk_alpha
            } else {
                coeffs.sag_rel_alpha
            };
            state.plate_current_env += (draw - state.plate_current_env) * alpha;
            let sag_drop = state.plate_current_env * config.sag_depth * rect.sag_resistance;
            let clamped_drop = min_f32(sag_drop, rect.max_sag_ratio);
            clamp_f32(1.0 - clamped_drop, MIN_B_PLUS_RATIO, 1.0)
        }
    };
    state.b_plus_ratio = rail;

    let static_bias = tube.grid_offset + config.bias_point * 0.28;
    let local_fb = 1.0 - config.cathode_bypass_ratio * 0.55;
    let v_gk = grid_cond * tube.gain_scale - state.cathode_v * local_fb + static_bias;

    let asym_scale = if v_gk >= 0.0 {
        tube.pos_asym
    } else {
        tube.neg_asym
    };
    let eff_knee = max_f32(tube.knee * rail, 0.28);
    let shaped = rail * tanh_f32((v_gk * asym_scale) / eff_knee);

    let quiescent_v_gk = static_bias;
    let quiescent_asym = if quiescent_v_gk >= 0.0 {
        tube.pos_asym
    } else {
        tube.neg_asym
    };
    let quiescent_out = rail * tanh_f32((quiescent_v_gk * quiescent_asym) / eff_knee);

    let plate_signal = shaped - quiescent_out;
    let current_draw = max_f32(plate_signal + abs_f32(plate_signal) * 0.35, 0.0);
    let target_cathode_v =
        current_draw * tube.cathode_feedback * (0.35 + config.cathode_bypass_ratio * 0.65);
    state.cathode_v += (target_cathode_v - state.cathode_v) * coeffs.cathode_alpha;

    sanitize_f32(plate_signal)
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    min_f32(max_f32(x, lo), hi)
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn exp_f32(x: f32) -> f32 {
    let xc = clamp_f32(x, -80.0, 20.0);
    let k_f = xc / LN_2;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i32
    } else {
        (k_f - 0.5) as i32
    };
    let r = xc - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let poly = 1.0 + r + r2 * 0.5 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) + r5 * (1.0 / 120.0);
    let pow2 = pow2_int(k);
    poly * pow2
}

fn pow2_int(exp: i32) -> f32 {
    let clamped = if exp < -126 {
        -126
    } else if exp > 127 {
        127
    } else {
        exp
    };
    let bits = ((clamped + 127) as u32) << 23;
    f32::from_bits(bits)
}

fn tanh_f32(x: f32) -> f32 {
    if x > 9.0 {
        return 1.0;
    }
    if x < -9.0 {
        return -1.0;
    }
    let e = exp_f32(-2.0 * abs_f32(x));
    let mag = (1.0 - e) / (1.0 + e);
    if x < 0.0 { -mag } else { mag }
}

fn ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -20.0;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 23) & 0xFF) as i32) - 127;
    let mant_bits = (bits & 0x007F_FFFF) | 0x3F80_0000;
    let m = f32::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let series = t
        * (1.0
            + t2 * (1.0 / 3.0)
            + t2 * t2 * (1.0 / 5.0)
            + t2 * t2 * t2 * (1.0 / 7.0)
            + t2 * t2 * t2 * t2 * (1.0 / 9.0));
    2.0 * series + (exp as f32) * LN_2
}

fn db_to_lin(db: f32) -> f32 {
    exp_f32(db * DB_TO_LN)
}

fn lin_to_db(lin: f32) -> f32 {
    if lin <= MIN_LIN_FLOOR {
        return -120.0;
    }
    ln_f32(lin) * LN_TO_DB
}

fn one_pole_alpha(tau_ms: f32, sample_rate_hz: f32) -> f32 {
    let denom = max_f32(tau_ms * sample_rate_hz * 0.001, 1.0);
    clamp_f32(1.0 - exp_f32(-1.0 / denom), 1.0e-5, 0.9999)
}

fn one_pole_cutoff_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let w = (2.0 * PI * cutoff_hz) / max_f32(sample_rate_hz, 1.0);
    clamp_f32(1.0 - exp_f32(-w), 1.0e-4, 0.9999)
}

#[cfg(test)]
mod tests;
