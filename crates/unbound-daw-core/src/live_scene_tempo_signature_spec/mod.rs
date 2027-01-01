use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MIN_NUMERATOR: u8 = 1;
const MAX_NUMERATOR: u8 = 32;
const MAX_DENOMINATOR: u8 = 32;
const DEFAULT_PPQ: u32 = 960;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_RAMP_BEATS: f64 = 256.0;
const MAX_RAMP_SECONDS: f64 = 300.0;
const MAX_RAMP_SEGMENTS: usize = 512;
const MAX_SCENE_COUNT: usize = 512;
const MAX_ID_BYTES: usize = 64;
const MAX_NAME_BYTES: usize = 128;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum SceneTempoSignatureError {
    InvalidSceneId { id: String },
    InvalidDisplayName { name: String },
    InvalidBpm { bpm: f64 },
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidPpq { ppq: u32 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidQuantizeGrid { detail: String },
    InvalidRampDuration { detail: String },
    InvalidRampSegments { segments: usize },
    InvalidProgress { progress: f64 },
    DuplicateSceneId { id: String },
    SceneNotFound { id: String },
    SceneCapacityExceeded { max_scenes: usize },
    TickOverflow { context: String },
}

impl SceneTempoSignatureError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSceneId { id } => {
                format!(
                    "场景标识非法：\"{id}\"（需为非空 ASCII 字母、数字、下划线或短横线，且不超过 {MAX_ID_BYTES} 字节）"
                )
            }
            Self::InvalidDisplayName { name } => {
                format!("场景显示名称非法：\"{name}\"（需为非空且不超过 {MAX_NAME_BYTES} 字节）")
            }
            Self::InvalidBpm { bpm } => {
                format!("速度 BPM 非法：{bpm}（需为有限数值且位于 [{MIN_BPM}, {MAX_BPM}] 范围内）")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                format!(
                    "拍号非法：{numerator}/{denominator}（分子需在 {MIN_NUMERATOR}..={MAX_NUMERATOR}，分母需为 2 的幂且在 1..={MAX_DENOMINATOR}）"
                )
            }
            Self::InvalidPpq { ppq } => {
                format!("每四分音符脉冲数 PPQ 非法：{ppq}（需大于 0）")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率非法：{sample_rate_hz} Hz（需位于 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidQuantizeGrid { detail } => {
                format!("量化网格非法：{detail}")
            }
            Self::InvalidRampDuration { detail } => {
                format!("速度渐变时长非法：{detail}")
            }
            Self::InvalidRampSegments { segments } => {
                format!("速度渐变采样段数非法：{segments}（需位于 1..={MAX_RAMP_SEGMENTS}）")
            }
            Self::InvalidProgress { progress } => {
                format!("速度渐变进度非法：{progress}（需为有限数值且位于 [0.0, 1.0] 范围内）")
            }
            Self::DuplicateSceneId { id } => {
                format!("场景标识重复：\"{id}\" 已存在")
            }
            Self::SceneNotFound { id } => {
                format!("未找到目标场景：\"{id}\"")
            }
            Self::SceneCapacityExceeded { max_scenes } => {
                format!("场景数量超出上限：最多允许 {max_scenes} 个场景")
            }
            Self::TickOverflow { context } => {
                format!("时间脉冲计算溢出：{context}")
            }
        }
    }
}

impl fmt::Display for SceneTempoSignatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for SceneTempoSignatureError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SceneTempoSignatureError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(&self) -> Result<(), SceneTempoSignatureError> {
        let numerator_ok = (MIN_NUMERATOR..=MAX_NUMERATOR).contains(&self.numerator);
        let denominator_ok = self.denominator >= 1
            && self.denominator <= MAX_DENOMINATOR
            && self.denominator.is_power_of_two();
        if !numerator_ok || !denominator_ok {
            return Err(SceneTempoSignatureError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn is_compound(&self) -> bool {
        self.numerator >= 6 && self.numerator.is_multiple_of(3) && self.denominator >= 8
    }

    pub fn beat_unit_quarter_ratio(&self) -> f64 {
        4.0 / f64::from(self.denominator)
    }

    pub fn ticks_per_beat(&self, ppq: u32) -> Result<u64, SceneTempoSignatureError> {
        validate_ppq(ppq)?;
        let numerator = u64::from(ppq) * 4;
        let denom = u64::from(self.denominator);
        let ticks = numerator / denom;
        if ticks == 0 {
            return Err(SceneTempoSignatureError::InvalidPpq { ppq });
        }
        Ok(ticks)
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> Result<u64, SceneTempoSignatureError> {
        let beat_ticks = self.ticks_per_beat(ppq)?;
        beat_ticks
            .checked_mul(u64::from(self.numerator))
            .ok_or_else(|| SceneTempoSignatureError::TickOverflow {
                context: format!(
                    "计算拍号 {}/{} 单小节脉冲数时溢出",
                    self.numerator, self.denominator
                ),
            })
    }

    pub fn bar_duration_seconds(&self, bpm: f64) -> Result<f64, SceneTempoSignatureError> {
        self.validate()?;
        validate_bpm(bpm)?;
        let quarter_notes_per_bar = f64::from(self.numerator) * self.beat_unit_quarter_ratio();
        Ok(quarter_notes_per_bar * (60.0 / bpm))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoOverride {
    Inherit,
    Explicit(f64),
}

impl TempoOverride {
    pub fn validate(&self) -> Result<(), SceneTempoSignatureError> {
        match self {
            Self::Inherit => Ok(()),
            Self::Explicit(bpm) => validate_bpm(*bpm),
        }
    }

    pub fn resolve(&self, global_bpm: f64) -> Result<(f64, bool), SceneTempoSignatureError> {
        validate_bpm(global_bpm)?;
        match self {
            Self::Inherit => Ok((global_bpm, false)),
            Self::Explicit(bpm) => {
                validate_bpm(*bpm)?;
                Ok((*bpm, true))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureOverride {
    Inherit,
    Explicit(TimeSignature),
}

impl SignatureOverride {
    pub fn validate(&self) -> Result<(), SceneTempoSignatureError> {
        match self {
            Self::Inherit => Ok(()),
            Self::Explicit(sig) => sig.validate(),
        }
    }

    pub fn resolve(
        &self,
        global_signature: TimeSignature,
    ) -> Result<(TimeSignature, bool), SceneTempoSignatureError> {
        global_signature.validate()?;
        match self {
            Self::Inherit => Ok((global_signature, false)),
            Self::Explicit(sig) => {
                sig.validate()?;
                Ok((*sig, true))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeGrid {
    Immediate,
    Subdivision(u16),
    Beat,
    Bar,
    MultiBar(u32),
}

impl QuantizeGrid {
    pub fn validate(&self, ppq: u32) -> Result<(), SceneTempoSignatureError> {
        validate_ppq(ppq)?;
        match self {
            Self::Immediate | Self::Beat | Self::Bar => Ok(()),
            Self::Subdivision(divisor) => {
                if *divisor == 0 {
                    return Err(SceneTempoSignatureError::InvalidQuantizeGrid {
                        detail: "细分除数不能为 0".to_string(),
                    });
                }
                let whole_note_ticks = u64::from(ppq) * 4;
                if whole_note_ticks / u64::from(*divisor) == 0 {
                    return Err(SceneTempoSignatureError::InvalidQuantizeGrid {
                        detail: format!("细分除数 {divisor} 在当前 PPQ={ppq} 下对应 0 脉冲"),
                    });
                }
                Ok(())
            }
            Self::MultiBar(bars) => {
                if *bars == 0 {
                    return Err(SceneTempoSignatureError::InvalidQuantizeGrid {
                        detail: "多小节量化数不能为 0".to_string(),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn step_ticks(
        &self,
        signature: TimeSignature,
        ppq: u32,
    ) -> Result<u64, SceneTempoSignatureError> {
        signature.validate()?;
        self.validate(ppq)?;
        match self {
            Self::Immediate => Ok(0),
            Self::Subdivision(divisor) => {
                let whole_note_ticks = u64::from(ppq) * 4;
                Ok(whole_note_ticks / u64::from(*divisor))
            }
            Self::Beat => signature.ticks_per_beat(ppq),
            Self::Bar => signature.ticks_per_bar(ppq),
            Self::MultiBar(bars) => {
                let bar_ticks = signature.ticks_per_bar(ppq)?;
                bar_ticks.checked_mul(u64::from(*bars)).ok_or_else(|| {
                    SceneTempoSignatureError::TickOverflow {
                        context: format!("计算 {bars} 小节量化步长时溢出"),
                    }
                })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RampCurve {
    Instant,
    Linear,
    Exponential,
    SCurve,
}

impl RampCurve {
    pub fn evaluate(
        &self,
        start_bpm: f64,
        target_bpm: f64,
        progress: f64,
    ) -> Result<f64, SceneTempoSignatureError> {
        validate_bpm(start_bpm)?;
        validate_bpm(target_bpm)?;
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(SceneTempoSignatureError::InvalidProgress { progress });
        }
        let value = match self {
            Self::Instant => {
                if progress <= 0.0 {
                    start_bpm
                } else {
                    target_bpm
                }
            }
            Self::Linear => start_bpm + (target_bpm - start_bpm) * progress,
            Self::Exponential => {
                let ratio = target_bpm / start_bpm;
                start_bpm * ratio.powf(progress)
            }
            Self::SCurve => {
                let smooth = progress * progress * (3.0 - 2.0 * progress);
                start_bpm + (target_bpm - start_bpm) * smooth
            }
        };
        Ok(value.clamp(MIN_BPM, MAX_BPM))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RampDuration {
    Immediate,
    Beats(f64),
    Seconds(f64),
    Ticks(u64),
}

impl RampDuration {
    pub fn validate(&self) -> Result<(), SceneTempoSignatureError> {
        match self {
            Self::Immediate => Ok(()),
            Self::Beats(beats) => {
                if !beats.is_finite() || *beats < 0.0 || *beats > MAX_RAMP_BEATS {
                    return Err(SceneTempoSignatureError::InvalidRampDuration {
                        detail: format!("拍数 {beats} 需为有限值且位于 [0.0, {MAX_RAMP_BEATS}]"),
                    });
                }
                Ok(())
            }
            Self::Seconds(seconds) => {
                if !seconds.is_finite() || *seconds < 0.0 || *seconds > MAX_RAMP_SECONDS {
                    return Err(SceneTempoSignatureError::InvalidRampDuration {
                        detail: format!(
                            "秒数 {seconds} 需为有限值且位于 [0.0, {MAX_RAMP_SECONDS}]"
                        ),
                    });
                }
                Ok(())
            }
            Self::Ticks(_) => Ok(()),
        }
    }

    pub fn resolve(
        &self,
        bpm: f64,
        signature: TimeSignature,
        ppq: u32,
    ) -> Result<(u64, f64), SceneTempoSignatureError> {
        validate_bpm(bpm)?;
        signature.validate()?;
        validate_ppq(ppq)?;
        self.validate()?;
        let seconds_per_quarter = 60.0 / bpm;
        let ppq_f64 = f64::from(ppq);
        match self {
            Self::Immediate => Ok((0, 0.0)),
            Self::Beats(beats) => {
                let beat_ticks = signature.ticks_per_beat(ppq)? as f64;
                let total_ticks = (*beats * beat_ticks).round() as u64;
                let quarter_beats = *beats * signature.beat_unit_quarter_ratio();
                let total_seconds = quarter_beats * seconds_per_quarter;
                Ok((total_ticks, total_seconds))
            }
            Self::Seconds(seconds) => {
                let quarter_notes = *seconds / seconds_per_quarter;
                let total_ticks = (quarter_notes * ppq_f64).round() as u64;
                Ok((total_ticks, *seconds))
            }
            Self::Ticks(ticks) => {
                let total_seconds = (*ticks as f64 / ppq_f64) * seconds_per_quarter;
                if !total_seconds.is_finite() || total_seconds > MAX_RAMP_SECONDS {
                    return Err(SceneTempoSignatureError::InvalidRampDuration {
                        detail: format!(
                            "脉冲数 {ticks} 换算秒数 {total_seconds:.3}s 超出上限 {MAX_RAMP_SECONDS}s"
                        ),
                    });
                }
                Ok((*ticks, total_seconds))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneTempoSignatureSpec {
    pub scene_id: String,
    pub display_name: String,
    pub tempo_override: TempoOverride,
    pub signature_override: SignatureOverride,
    pub quantize: QuantizeGrid,
    pub ramp_curve: RampCurve,
    pub ramp_duration: RampDuration,
}

impl SceneTempoSignatureSpec {
    pub fn validate(&self, ppq: u32) -> Result<(), SceneTempoSignatureError> {
        validate_scene_id(&self.scene_id)?;
        validate_display_name(&self.display_name)?;
        self.tempo_override.validate()?;
        self.signature_override.validate()?;
        self.quantize.validate(ppq)?;
        self.ramp_duration.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportSnapshot {
    pub current_tick: u64,
    pub current_bpm: f64,
    pub current_signature: TimeSignature,
    pub sample_rate_hz: u32,
    pub ppq: u32,
}

impl TransportSnapshot {
    pub fn validate(&self) -> Result<(), SceneTempoSignatureError> {
        validate_bpm(self.current_bpm)?;
        self.current_signature.validate()?;
        validate_sample_rate(self.sample_rate_hz)?;
        validate_ppq(self.ppq)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchBoundary {
    pub trigger_tick: u64,
    pub switch_tick: u64,
    pub wait_ticks: u64,
    pub wait_samples: u64,
    pub wait_seconds: f64,
    pub target_bar_index: u64,
    pub target_beat_in_bar: u8,
    pub aligned_on_boundary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoRampSample {
    pub progress: f64,
    pub tick_offset: u64,
    pub time_offset_seconds: f64,
    pub bpm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoRampPlan {
    pub start_bpm: f64,
    pub target_bpm: f64,
    pub curve: RampCurve,
    pub total_ticks: u64,
    pub total_seconds: f64,
    pub samples: Vec<TempoRampSample>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneSwitchPlan {
    pub from_scene_id: Option<String>,
    pub to_scene_id: String,
    pub effective_bpm: f64,
    pub effective_signature: TimeSignature,
    pub bpm_overridden: bool,
    pub signature_overridden: bool,
    pub boundary: SwitchBoundary,
    pub ramp: TempoRampPlan,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneTempoSignatureTable {
    global_bpm: f64,
    global_signature: TimeSignature,
    ppq: u32,
    sample_rate_hz: u32,
    scenes: BTreeMap<String, SceneTempoSignatureSpec>,
}

impl SceneTempoSignatureTable {
    pub fn new(
        global_bpm: f64,
        global_signature: TimeSignature,
        ppq: u32,
        sample_rate_hz: u32,
    ) -> Result<Self, SceneTempoSignatureError> {
        validate_bpm(global_bpm)?;
        global_signature.validate()?;
        validate_ppq(ppq)?;
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            global_bpm,
            global_signature,
            ppq,
            sample_rate_hz,
            scenes: BTreeMap::new(),
        })
    }

    pub fn with_defaults(
        global_bpm: f64,
        global_signature: TimeSignature,
    ) -> Result<Self, SceneTempoSignatureError> {
        Self::new(global_bpm, global_signature, DEFAULT_PPQ, 48_000)
    }

    pub fn global_bpm(&self) -> f64 {
        self.global_bpm
    }

    pub fn global_signature(&self) -> TimeSignature {
        self.global_signature
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn len(&self) -> usize {
        self.scenes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.scenes.is_empty()
    }

    pub fn register_scene(
        &mut self,
        spec: SceneTempoSignatureSpec,
    ) -> Result<(), SceneTempoSignatureError> {
        spec.validate(self.ppq)?;
        if self.scenes.contains_key(&spec.scene_id) {
            return Err(SceneTempoSignatureError::DuplicateSceneId { id: spec.scene_id });
        }
        if self.scenes.len() >= MAX_SCENE_COUNT {
            return Err(SceneTempoSignatureError::SceneCapacityExceeded {
                max_scenes: MAX_SCENE_COUNT,
            });
        }
        self.scenes.insert(spec.scene_id.clone(), spec);
        Ok(())
    }

    pub fn remove_scene(
        &mut self,
        scene_id: &str,
    ) -> Result<SceneTempoSignatureSpec, SceneTempoSignatureError> {
        self.scenes
            .remove(scene_id)
            .ok_or_else(|| SceneTempoSignatureError::SceneNotFound {
                id: scene_id.to_string(),
            })
    }

    pub fn get_scene(&self, scene_id: &str) -> Option<&SceneTempoSignatureSpec> {
        self.scenes.get(scene_id)
    }

    pub fn plan_switch(
        &self,
        from_scene_id: Option<&str>,
        to_scene_id: &str,
        transport: TransportSnapshot,
        ramp_segments: usize,
    ) -> Result<SceneSwitchPlan, SceneTempoSignatureError> {
        transport.validate()?;
        if let Some(prev_id) = from_scene_id
            && !self.scenes.contains_key(prev_id)
        {
            return Err(SceneTempoSignatureError::SceneNotFound {
                id: prev_id.to_string(),
            });
        }
        let target = self.scenes.get(to_scene_id).ok_or_else(|| {
            SceneTempoSignatureError::SceneNotFound {
                id: to_scene_id.to_string(),
            }
        })?;
        let (effective_bpm, bpm_overridden) = target.tempo_override.resolve(self.global_bpm)?;
        let (effective_signature, signature_overridden) =
            target.signature_override.resolve(self.global_signature)?;
        let boundary = compute_switch_boundary(transport, target.quantize)?;
        let ramp = build_tempo_ramp_plan(
            transport.current_bpm,
            effective_bpm,
            target.ramp_curve,
            target.ramp_duration,
            effective_signature,
            transport.ppq,
            ramp_segments,
        )?;
        let digest = compute_switch_plan_digest(
            from_scene_id,
            &target.scene_id,
            effective_bpm,
            effective_signature,
            boundary,
            &ramp,
        );
        Ok(SceneSwitchPlan {
            from_scene_id: from_scene_id.map(str::to_string),
            to_scene_id: target.scene_id.clone(),
            effective_bpm,
            effective_signature,
            bpm_overridden,
            signature_overridden,
            boundary,
            ramp,
            digest,
        })
    }

    pub fn digest_u64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_update_f64(h, self.global_bpm);
        h = fnv_update_bytes(
            h,
            &[
                self.global_signature.numerator,
                self.global_signature.denominator,
            ],
        );
        h = fnv_update_bytes(h, &self.ppq.to_le_bytes());
        h = fnv_update_bytes(h, &self.sample_rate_hz.to_le_bytes());
        for (id, spec) in &self.scenes {
            h = fnv_update_bytes(h, id.as_bytes());
            h = fnv_update_bytes(h, &[0xff]);
            h = fnv_update_bytes(h, spec.display_name.as_bytes());
            match spec.tempo_override {
                TempoOverride::Inherit => h = fnv_update_bytes(h, &[0]),
                TempoOverride::Explicit(bpm) => {
                    h = fnv_update_bytes(h, &[1]);
                    h = fnv_update_f64(h, bpm);
                }
            }
            match spec.signature_override {
                SignatureOverride::Inherit => h = fnv_update_bytes(h, &[0]),
                SignatureOverride::Explicit(sig) => {
                    h = fnv_update_bytes(h, &[1, sig.numerator, sig.denominator]);
                }
            }
        }
        h
    }
}

pub fn compute_switch_boundary(
    transport: TransportSnapshot,
    quantize: QuantizeGrid,
) -> Result<SwitchBoundary, SceneTempoSignatureError> {
    transport.validate()?;
    let step = quantize.step_ticks(transport.current_signature, transport.ppq)?;
    let (switch_tick, aligned_on_boundary) = if step == 0 {
        (transport.current_tick, true)
    } else {
        let rem = transport.current_tick % step;
        if rem == 0 {
            (transport.current_tick, true)
        } else {
            let delta = step - rem;
            let next_tick = transport.current_tick.checked_add(delta).ok_or_else(|| {
                SceneTempoSignatureError::TickOverflow {
                    context: "计算下一个量化切换脉冲位置时溢出".to_string(),
                }
            })?;
            (next_tick, false)
        }
    };
    let wait_ticks = switch_tick - transport.current_tick;
    let wait_seconds = ticks_to_seconds(wait_ticks, transport.current_bpm, transport.ppq)?;
    let wait_samples = (wait_seconds * f64::from(transport.sample_rate_hz)).round() as u64;
    let bar_ticks = transport.current_signature.ticks_per_bar(transport.ppq)?;
    let beat_ticks = transport.current_signature.ticks_per_beat(transport.ppq)?;
    let target_bar_index = switch_tick / bar_ticks;
    let tick_in_bar = switch_tick % bar_ticks;
    let target_beat_in_bar = (tick_in_bar / beat_ticks) as u8;
    Ok(SwitchBoundary {
        trigger_tick: transport.current_tick,
        switch_tick,
        wait_ticks,
        wait_samples,
        wait_seconds,
        target_bar_index,
        target_beat_in_bar,
        aligned_on_boundary,
    })
}

pub fn build_tempo_ramp_plan(
    start_bpm: f64,
    target_bpm: f64,
    curve: RampCurve,
    duration: RampDuration,
    signature: TimeSignature,
    ppq: u32,
    segments: usize,
) -> Result<TempoRampPlan, SceneTempoSignatureError> {
    validate_bpm(start_bpm)?;
    validate_bpm(target_bpm)?;
    signature.validate()?;
    validate_ppq(ppq)?;
    if segments == 0 || segments > MAX_RAMP_SEGMENTS {
        return Err(SceneTempoSignatureError::InvalidRampSegments { segments });
    }
    let (total_ticks, total_seconds) = duration.resolve(start_bpm, signature, ppq)?;
    let effective_curve = if total_ticks == 0 && total_seconds == 0.0 {
        RampCurve::Instant
    } else if (target_bpm - start_bpm).abs() <= f64::EPSILON {
        RampCurve::Instant
    } else {
        curve
    };
    if effective_curve == RampCurve::Instant || (total_ticks == 0 && total_seconds == 0.0) {
        let samples = vec![TempoRampSample {
            progress: 1.0,
            tick_offset: 0,
            time_offset_seconds: 0.0,
            bpm: target_bpm,
        }];
        return Ok(TempoRampPlan {
            start_bpm,
            target_bpm,
            curve: RampCurve::Instant,
            total_ticks: 0,
            total_seconds: 0.0,
            samples,
        });
    }
    let mut samples = Vec::with_capacity(segments + 1);
    for idx in 0..=segments {
        let progress = idx as f64 / segments as f64;
        let tick_offset = (total_ticks as f64 * progress).round() as u64;
        let time_offset_seconds = total_seconds * progress;
        let bpm = effective_curve.evaluate(start_bpm, target_bpm, progress)?;
        samples.push(TempoRampSample {
            progress,
            tick_offset,
            time_offset_seconds,
            bpm,
        });
    }
    Ok(TempoRampPlan {
        start_bpm,
        target_bpm,
        curve: effective_curve,
        total_ticks,
        total_seconds,
        samples,
    })
}

pub fn ticks_to_seconds(ticks: u64, bpm: f64, ppq: u32) -> Result<f64, SceneTempoSignatureError> {
    validate_bpm(bpm)?;
    validate_ppq(ppq)?;
    let quarter_notes = ticks as f64 / f64::from(ppq);
    Ok(quarter_notes * (60.0 / bpm))
}

fn validate_bpm(bpm: f64) -> Result<(), SceneTempoSignatureError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(SceneTempoSignatureError::InvalidBpm { bpm });
    }
    Ok(())
}

fn validate_ppq(ppq: u32) -> Result<(), SceneTempoSignatureError> {
    if ppq == 0 {
        return Err(SceneTempoSignatureError::InvalidPpq { ppq });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), SceneTempoSignatureError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SceneTempoSignatureError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_scene_id(id: &str) -> Result<(), SceneTempoSignatureError> {
    if id.is_empty() || id.len() > MAX_ID_BYTES {
        return Err(SceneTempoSignatureError::InvalidSceneId { id: id.to_string() });
    }
    let valid_chars = id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !valid_chars {
        return Err(SceneTempoSignatureError::InvalidSceneId { id: id.to_string() });
    }
    Ok(())
}

fn validate_display_name(name: &str) -> Result<(), SceneTempoSignatureError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || name.len() > MAX_NAME_BYTES {
        return Err(SceneTempoSignatureError::InvalidDisplayName {
            name: name.to_string(),
        });
    }
    Ok(())
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_update_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv_update_bytes(hash, &normalized.to_le_bytes())
}

fn compute_switch_plan_digest(
    from_scene_id: Option<&str>,
    to_scene_id: &str,
    effective_bpm: f64,
    effective_signature: TimeSignature,
    boundary: SwitchBoundary,
    ramp: &TempoRampPlan,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    if let Some(prev) = from_scene_id {
        h = fnv_update_bytes(h, &[1]);
        h = fnv_update_bytes(h, prev.as_bytes());
    } else {
        h = fnv_update_bytes(h, &[0]);
    }
    h = fnv_update_bytes(h, to_scene_id.as_bytes());
    h = fnv_update_f64(h, effective_bpm);
    h = fnv_update_bytes(
        h,
        &[
            effective_signature.numerator,
            effective_signature.denominator,
        ],
    );
    h = fnv_update_bytes(h, &boundary.switch_tick.to_le_bytes());
    h = fnv_update_bytes(h, &ramp.total_ticks.to_le_bytes());
    h = fnv_update_bytes(h, &(ramp.samples.len() as u64).to_le_bytes());
    h
}

#[cfg(test)]
mod tests;
