use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DMX_MIN_UNIVERSE: u16 = 1;
const DMX_MAX_UNIVERSES: u16 = 64;
const DMX_MIN_CHANNEL: u16 = 1;
const DMX_MAX_CHANNEL: u16 = 512;
const DMX_SLOTS_PER_UNIVERSE: usize = 512;
const DMX_MAX_REFRESH_HZ: u32 = 44;
const DMX_MIN_REFRESH_HZ: u32 = 1;
const US_PER_SEC: u64 = 1_000_000;
const US_PER_MIN: u64 = 60_000_000;
const BP_MAX: u32 = 10_000;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 300_000;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15_360;
const MAX_PRIORITY: u8 = 100;
const MAX_PATCHED_FIXTURES: usize = 1_024;
const MAX_ACTIVE_CUES: usize = 128;
const MAX_REGISTERED_CUES: usize = 2_048;
const MAX_AUDIT_ENTRIES: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmxSpecLimits {
    pub max_universes: u16,
    pub max_channel: u16,
    pub slots_per_universe: usize,
    pub max_refresh_hz: u32,
    pub min_frame_interval_us_at_44hz: u64,
    pub basis_points_max: u32,
    pub max_active_cues: usize,
}

pub fn dmx_spec_limits() -> DmxSpecLimits {
    DmxSpecLimits {
        max_universes: DMX_MAX_UNIVERSES,
        max_channel: DMX_MAX_CHANNEL,
        slots_per_universe: DMX_SLOTS_PER_UNIVERSE,
        max_refresh_hz: DMX_MAX_REFRESH_HZ,
        min_frame_interval_us_at_44hz: US_PER_SEC / u64::from(DMX_MAX_REFRESH_HZ),
        basis_points_max: BP_MAX,
        max_active_cues: MAX_ACTIVE_CUES,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DmxTimelineSyncError {
    InvalidUniverse(u16),
    ChannelOutOfBounds(u16, u16),
    FixtureFootprintOverflow(u32, u16, u16),
    FixtureChannelOverlap(u16, u16, u32, u32),
    InvalidConfig(String),
    NotFound(String),
    InvalidMusicalPosition(u32, u8, u32),
    InvalidRefreshRateHz(u32),
    MonotonicClockViolation(u64, u64),
    BlackoutLatchLocked(u32),
    BlackoutConfirmationRequired,
    UnpatchedUniverse(u16),
}

impl fmt::Display for DmxTimelineSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use DmxTimelineSyncError as E;
        match self {
            E::InvalidUniverse(u) => write!(f, "灯光域 {} 越界（1..={}）", u, DMX_MAX_UNIVERSES),
            E::ChannelOutOfBounds(u, c) => write!(f, "灯光域 {} 通道 {} 越界（1..=512）", u, c),
            E::FixtureFootprintOverflow(i, s, n) => {
                write!(f, "灯具 {} 起始 {} 占 {} 越界", i, s, n)
            }
            E::FixtureChannelOverlap(u, c, a, b) => {
                write!(f, "域 {} 通道 {} 冲突：{}/{}", u, c, a, b)
            }
            E::InvalidConfig(m) => write!(f, "配置无效：{}", m),
            E::NotFound(m) => write!(f, "未找到目标：{}", m),
            E::InvalidMusicalPosition(b, t, k) => write!(f, "音乐位置 {}:{}:{} 无效", b, t, k),
            E::InvalidRefreshRateHz(hz) => write!(f, "刷新率 {} 赫兹超出 1..=44", hz),
            E::MonotonicClockViolation(p, c) => write!(f, "时间戳 {} 微秒倒退于 {}", c, p),
            E::BlackoutLatchLocked(id) => write!(f, "紧急黑场锁存中，已拦截场景 {}", id),
            E::BlackoutConfirmationRequired => write!(f, "解除紧急黑场必须提供人工确认"),
            E::UnpatchedUniverse(u) => write!(f, "灯光域 {} 尚未初始化", u),
        }
    }
}

impl Error for DmxTimelineSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DmxAddress {
    universe: u16,
    channel: u16,
}

impl DmxAddress {
    pub fn new(universe: u16, channel: u16) -> Result<Self, DmxTimelineSyncError> {
        if !(DMX_MIN_UNIVERSE..=DMX_MAX_UNIVERSES).contains(&universe) {
            return Err(DmxTimelineSyncError::InvalidUniverse(universe));
        }
        if !(DMX_MIN_CHANNEL..=DMX_MAX_CHANNEL).contains(&channel) {
            return Err(DmxTimelineSyncError::ChannelOutOfBounds(universe, channel));
        }
        Ok(Self { universe, channel })
    }

    pub fn universe(&self) -> u16 {
        self.universe
    }

    pub fn channel(&self) -> u16 {
        self.channel
    }

    pub fn slot_index(&self) -> usize {
        usize::from(self.channel - 1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelMergePolicy {
    Htp,
    Ltp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelBlackoutBehavior {
    ZeroImmediate,
    HoldLastPosition,
    ForceSafeHome(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelFunction {
    Dimmer,
    Red,
    Green,
    Blue,
    White,
    Strobe,
    PanCoarse,
    PanFine,
    TiltCoarse,
    TiltFine,
    ColorWheel,
    GoboWheel,
    Zoom,
    Shutter,
    Control,
}

impl ChannelFunction {
    pub fn default_merge_policy(self) -> ChannelMergePolicy {
        use ChannelFunction as F;
        match self {
            F::Dimmer | F::Red | F::Green | F::Blue | F::White | F::Strobe => {
                ChannelMergePolicy::Htp
            }
            _ => ChannelMergePolicy::Ltp,
        }
    }

    pub fn is_scaled_by_grand_master(self) -> bool {
        use ChannelFunction as F;
        matches!(self, F::Dimmer | F::Red | F::Green | F::Blue | F::White)
    }

    pub fn default_blackout_behavior(self) -> ChannelBlackoutBehavior {
        if self.default_merge_policy() == ChannelMergePolicy::Htp {
            ChannelBlackoutBehavior::ZeroImmediate
        } else if self == Self::Shutter {
            ChannelBlackoutBehavior::ForceSafeHome(0)
        } else {
            ChannelBlackoutBehavior::HoldLastPosition
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixtureChannelDescriptor {
    pub offset: u16,
    pub function: ChannelFunction,
    pub merge_policy: ChannelMergePolicy,
    pub blackout_behavior: ChannelBlackoutBehavior,
    pub default_value: u8,
    pub home_value: u8,
}

impl FixtureChannelDescriptor {
    pub fn standard(offset: u16, function: ChannelFunction) -> Self {
        let home_value = match function {
            ChannelFunction::PanCoarse | ChannelFunction::TiltCoarse => 128,
            _ => 0,
        };
        Self {
            offset,
            function,
            merge_policy: function.default_merge_policy(),
            blackout_behavior: function.default_blackout_behavior(),
            default_value: 0,
            home_value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixturePatch {
    pub fixture_id: u32,
    pub name: String,
    pub universe: u16,
    pub start_channel: u16,
    pub channels: Vec<FixtureChannelDescriptor>,
}

impl FixturePatch {
    pub fn footprint(&self) -> u16 {
        self.channels
            .iter()
            .map(|c| c.offset)
            .max()
            .map(|m| m.saturating_add(1))
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, Default)]
pub struct UniversePatchTable {
    fixtures: BTreeMap<u32, FixturePatch>,
    channels: BTreeMap<DmxAddress, (u32, FixtureChannelDescriptor)>,
    active_universes: BTreeSet<u16>,
}

impl UniversePatchTable {
    pub fn patch_fixture(&mut self, patch: FixturePatch) -> Result<(), DmxTimelineSyncError> {
        let fid = patch.fixture_id;
        if self.fixtures.len() >= MAX_PATCHED_FIXTURES
            || self.fixtures.contains_key(&fid)
            || patch.channels.is_empty()
        {
            return Err(DmxTimelineSyncError::InvalidConfig(format!(
                "灯具 {} 重复、超限或无通道",
                fid
            )));
        }
        let _ = DmxAddress::new(patch.universe, patch.start_channel)?;
        let fp = patch.footprint();
        if u32::from(patch.start_channel) + u32::from(fp) - 1 > u32::from(DMX_MAX_CHANNEL) {
            return Err(DmxTimelineSyncError::FixtureFootprintOverflow(
                fid,
                patch.start_channel,
                fp,
            ));
        }
        let mut seen = BTreeSet::new();
        let mut staged = Vec::with_capacity(patch.channels.len());
        for &d in &patch.channels {
            if !seen.insert(d.offset) {
                return Err(DmxTimelineSyncError::InvalidConfig(format!(
                    "灯具 {} 偏移重复",
                    fid
                )));
            }
            let ch = patch.start_channel + d.offset;
            let addr = DmxAddress::new(patch.universe, ch)?;
            if let Some(&(ex_id, _)) = self.channels.get(&addr) {
                return Err(DmxTimelineSyncError::FixtureChannelOverlap(
                    patch.universe,
                    ch,
                    ex_id,
                    fid,
                ));
            }
            staged.push((addr, d));
        }
        self.active_universes.insert(patch.universe);
        for (addr, d) in staged {
            self.channels.insert(addr, (fid, d));
        }
        self.fixtures.insert(fid, patch);
        Ok(())
    }

    pub fn unpatch_fixture(
        &mut self,
        fixture_id: u32,
    ) -> Result<FixturePatch, DmxTimelineSyncError> {
        let Some(removed) = self.fixtures.remove(&fixture_id) else {
            return Err(DmxTimelineSyncError::NotFound(format!(
                "灯具 {}",
                fixture_id
            )));
        };
        for d in &removed.channels {
            if let Ok(addr) = DmxAddress::new(removed.universe, removed.start_channel + d.offset) {
                self.channels.remove(&addr);
            }
        }
        if !self
            .fixtures
            .values()
            .any(|f| f.universe == removed.universe)
        {
            self.active_universes.remove(&removed.universe);
        }
        Ok(removed)
    }

    pub fn channel_desc(&self, address: DmxAddress) -> Option<FixtureChannelDescriptor> {
        self.channels.get(&address).map(|(_, d)| *d)
    }

    pub fn fixture_count(&self) -> usize {
        self.fixtures.len()
    }

    pub fn patched_channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn active_universes(&self) -> &BTreeSet<u16> {
        &self.active_universes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, DmxTimelineSyncError> {
        if numerator == 0 || numerator > 32 || !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(DmxTimelineSyncError::InvalidConfig(format!(
                "拍号 {}/{} 无效",
                numerator, denominator
            )));
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn ticks_per_beat(&self, ppq: u32) -> u32 {
        (ppq.saturating_mul(4)) / u32::from(self.denominator)
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> u64 {
        u64::from(self.ticks_per_beat(ppq)) * u64::from(self.numerator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MusicalPosition {
    pub bar: u32,
    pub beat: u8,
    pub tick: u32,
}

impl MusicalPosition {
    pub fn new(bar: u32, beat: u8, tick: u32) -> Self {
        Self { bar, beat, tick }
    }

    pub fn bar_downbeat(bar: u32) -> Self {
        Self {
            bar,
            beat: 1,
            tick: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeGrid {
    Immediate,
    Sixteenth,
    Eighth,
    Beat,
    Bar,
    TwoBars,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalClockConfig {
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub initial_bpm_milli: u32,
    pub lookahead_ticks: u32,
}

#[derive(Debug, Clone)]
pub struct MusicalTimelineSync {
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub lookahead_ticks: u32,
    tempo_segments: Vec<(u64, u32)>,
}

impl MusicalTimelineSync {
    pub fn new(cfg: MusicalClockConfig) -> Result<Self, DmxTimelineSyncError> {
        let ok = (MIN_PPQ..=MAX_PPQ).contains(&cfg.ppq)
            && (MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&cfg.initial_bpm_milli)
            && cfg.lookahead_ticks <= MAX_PPQ;
        if !ok {
            return Err(DmxTimelineSyncError::InvalidConfig(String::from(
                "时钟参数越界",
            )));
        }
        Ok(Self {
            ppq: cfg.ppq,
            time_signature: cfg.time_signature,
            lookahead_ticks: cfg.lookahead_ticks,
            tempo_segments: vec![(0, cfg.initial_bpm_milli)],
        })
    }

    pub fn add_tempo_change(
        &mut self,
        start_tick: u64,
        bpm_milli: u32,
    ) -> Result<(), DmxTimelineSyncError> {
        if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli)
            || self
                .tempo_segments
                .last()
                .is_some_and(|(t, _)| start_tick <= *t)
        {
            return Err(DmxTimelineSyncError::InvalidConfig(String::from(
                "速度变更无效或未递增",
            )));
        }
        self.tempo_segments.push((start_tick, bpm_milli));
        Ok(())
    }

    pub fn position_to_ticks(&self, pos: MusicalPosition) -> Result<u64, DmxTimelineSyncError> {
        let tpb = self.time_signature.ticks_per_beat(self.ppq);
        if pos.bar == 0
            || pos.beat == 0
            || pos.beat > self.time_signature.numerator
            || pos.tick >= tpb
        {
            return Err(DmxTimelineSyncError::InvalidMusicalPosition(
                pos.bar, pos.beat, pos.tick,
            ));
        }
        let bar_t = self.time_signature.ticks_per_bar(self.ppq);
        Ok(u64::from(pos.bar - 1).saturating_mul(bar_t)
            + u64::from(pos.beat - 1) * u64::from(tpb)
            + u64::from(pos.tick))
    }

    pub fn ticks_to_position(&self, ticks: u64) -> MusicalPosition {
        let bar_t = self.time_signature.ticks_per_bar(self.ppq).max(1);
        let beat_t = u64::from(self.time_signature.ticks_per_beat(self.ppq).max(1));
        let rem = ticks % bar_t;
        MusicalPosition {
            bar: (ticks / bar_t + 1) as u32,
            beat: (rem / beat_t + 1) as u8,
            tick: (rem % beat_t) as u32,
        }
    }

    pub fn quantize_ticks(&self, ticks: u64, grid: QuantizeGrid) -> u64 {
        let bar = self.time_signature.ticks_per_bar(self.ppq).max(1);
        let step = match grid {
            QuantizeGrid::Immediate => return ticks,
            QuantizeGrid::Sixteenth => u64::from((self.ppq / 4).max(1)),
            QuantizeGrid::Eighth => u64::from((self.ppq / 2).max(1)),
            QuantizeGrid::Beat => u64::from(self.time_signature.ticks_per_beat(self.ppq).max(1)),
            QuantizeGrid::Bar => bar,
            QuantizeGrid::TwoBars => bar.saturating_mul(2),
        };
        let rem = ticks % step;
        if rem == 0 {
            ticks
        } else {
            ticks.saturating_add(step - rem)
        }
    }

    pub fn ticks_to_us(&self, target: u64) -> u64 {
        let (mut total, ppq_u) = (0u128, u128::from(self.ppq));
        for (i, &(start, bpm)) in self.tempo_segments.iter().enumerate() {
            if target <= start {
                break;
            }
            let next = self
                .tempo_segments
                .get(i + 1)
                .map(|(t, _)| *t)
                .unwrap_or(u64::MAX);
            total += (u128::from(target.min(next) - start) * u128::from(US_PER_MIN) * 1_000)
                / (ppq_u * u128::from(bpm));
        }
        total.min(u128::from(u64::MAX)) as u64
    }

    pub fn us_to_ticks(&self, target_us: u64) -> u64 {
        let (mut rem, ppq_u, scale, mut acc) = (
            u128::from(target_us),
            u128::from(self.ppq),
            u128::from(US_PER_MIN) * 1_000,
            0u64,
        );
        for (i, &(start, bpm)) in self.tempo_segments.iter().enumerate() {
            let denom = ppq_u * u128::from(bpm);
            let ticks_rem = (rem * denom) / scale;
            if let Some(&(next_s, _)) = self.tempo_segments.get(i + 1) {
                let cap = next_s - start;
                if ticks_rem >= u128::from(cap) {
                    rem = rem.saturating_sub((u128::from(cap) * scale) / denom);
                    acc = acc.saturating_add(cap);
                    continue;
                }
            }
            acc = acc.saturating_add(ticks_rem as u64);
            break;
        }
        acc
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    SCurve,
    Step,
}

pub fn evaluate_fade_curve_bp(curve: FadeCurve, progress_bp: u32) -> u32 {
    let (t, m) = (u64::from(progress_bp.min(BP_MAX)), u64::from(BP_MAX));
    let out = match curve {
        FadeCurve::Linear => t,
        FadeCurve::EaseIn => (t * t) / m,
        FadeCurve::EaseOut => m - ((m - t) * (m - t)) / m,
        FadeCurve::EaseInOut => {
            if t < m / 2 {
                (2 * t * t) / m
            } else {
                m - (2 * (m - t) * (m - t)) / m
            }
        }
        FadeCurve::SCurve => {
            let t2 = (t * t) / m;
            (3 * t2).saturating_sub(2 * ((t2 * t) / m))
        }
        FadeCurve::Step => {
            if t >= m {
                m
            } else {
                0
            }
        }
    };
    out.min(m) as u32
}

pub fn interpolate_dmx_value(start: u8, target: u8, weight_bp: u32) -> u8 {
    let (w, s, d, h) = (
        i64::from(weight_bp.min(BP_MAX)),
        i64::from(start),
        i64::from(target) - i64::from(start),
        i64::from(BP_MAX) / 2,
    );
    let step = if d >= 0 {
        (d * w + h) / i64::from(BP_MAX)
    } else {
        (d * w - h) / i64::from(BP_MAX)
    };
    (s + step).clamp(0, 255) as u8
}

pub fn scale_dmx_by_bp(value: u8, scale_bp: u16) -> u8 {
    ((u32::from(value) * u32::from(scale_bp.min(BP_MAX as u16)) + BP_MAX / 2) / BP_MAX).min(255)
        as u8
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CueChannelTarget {
    pub address: DmxAddress,
    pub target_value: u8,
    pub override_policy: Option<ChannelMergePolicy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueTriggerRule {
    ExactPosition(MusicalPosition),
    BarQuantized { target_bar: u32, grid: QuantizeGrid },
    ManualImmediate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingCue {
    pub cue_id: u32,
    pub name: String,
    pub priority: u8,
    pub trigger: CueTriggerRule,
    pub fade_in_us: u64,
    pub hold_us: Option<u64>,
    pub fade_out_us: u64,
    pub curve: FadeCurve,
    pub targets: Vec<CueChannelTarget>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CuePlaybackPhase {
    FadingIn,
    Holding,
    FadingOut,
    Completed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ActiveCueInstance {
    priority: u8,
    trigger_seq: u64,
    triggered_at_us: u64,
    phase: CuePlaybackPhase,
    phase_started_us: u64,
    weight_bp: u32,
    ltp_baseline: BTreeMap<DmxAddress, u8>,
}

fn advance_cue_envelope(inst: &mut ActiveCueInstance, cue: &LightingCue, now_us: u64) {
    if inst.phase == CuePlaybackPhase::FadingIn {
        let el = now_us.saturating_sub(inst.phase_started_us);
        if cue.fade_in_us == 0 || el >= cue.fade_in_us {
            inst.weight_bp = BP_MAX;
            inst.phase = CuePlaybackPhase::Holding;
            inst.phase_started_us = inst.phase_started_us.saturating_add(cue.fade_in_us);
        } else {
            let raw = ((u128::from(el) * u128::from(BP_MAX)) / u128::from(cue.fade_in_us)) as u32;
            inst.weight_bp = evaluate_fade_curve_bp(cue.curve, raw);
            return;
        }
    }
    if inst.phase == CuePlaybackPhase::Holding {
        inst.weight_bp = BP_MAX;
        if let Some(h) = cue.hold_us {
            if now_us.saturating_sub(inst.phase_started_us) >= h {
                inst.phase = CuePlaybackPhase::FadingOut;
                inst.phase_started_us = inst.phase_started_us.saturating_add(h);
            }
        }
    }
    if inst.phase == CuePlaybackPhase::FadingOut {
        let el = now_us.saturating_sub(inst.phase_started_us);
        if cue.fade_out_us == 0 || el >= cue.fade_out_us {
            inst.weight_bp = 0;
            inst.phase = CuePlaybackPhase::Completed;
        } else {
            let raw = ((u128::from(el) * u128::from(BP_MAX)) / u128::from(cue.fade_out_us)) as u32;
            inst.weight_bp = BP_MAX.saturating_sub(evaluate_fade_curve_bp(cue.curve, raw));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelArbitrationRecord {
    pub address: DmxAddress,
    pub policy: ChannelMergePolicy,
    pub winning_cue_id: Option<u32>,
    pub raw_value: u8,
    pub post_master_value: u8,
    pub final_value: u8,
    pub contributors: usize,
    pub blackout_clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlackoutMode {
    Inactive,
    EngagedLatched,
    RecoveringFadeIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlackoutPolicy {
    pub latch_block_new_cues: bool,
    pub respect_ltp_hold_position: bool,
    pub recovery_fade_in_us: u64,
    pub bypass_refresh_throttle: bool,
}

impl Default for BlackoutPolicy {
    fn default() -> Self {
        Self {
            latch_block_new_cues: true,
            respect_ltp_hold_position: true,
            recovery_fade_in_us: 250_000,
            bypass_refresh_throttle: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BlackoutController {
    pub policy: BlackoutPolicy,
    pub mode: BlackoutMode,
    recovery_started_us: Option<u64>,
    pub last_reason: Option<String>,
    pub trigger_count: u64,
    pub blocked_cue_attempts: u64,
}

impl BlackoutController {
    pub fn new(policy: BlackoutPolicy) -> Self {
        Self {
            policy,
            mode: BlackoutMode::Inactive,
            recovery_started_us: None,
            last_reason: None,
            trigger_count: 0,
            blocked_cue_attempts: 0,
        }
    }

    pub fn trigger(&mut self, reason: String) -> Result<(), DmxTimelineSyncError> {
        if reason.trim().is_empty() {
            return Err(DmxTimelineSyncError::InvalidConfig(String::from(
                "黑场原因不能为空",
            )));
        }
        self.mode = BlackoutMode::EngagedLatched;
        self.recovery_started_us = None;
        self.last_reason = Some(reason);
        self.trigger_count = self.trigger_count.saturating_add(1);
        Ok(())
    }

    pub fn release(
        &mut self,
        now_us: u64,
        confirm: bool,
    ) -> Result<BlackoutMode, DmxTimelineSyncError> {
        if self.mode == BlackoutMode::EngagedLatched && !confirm {
            return Err(DmxTimelineSyncError::BlackoutConfirmationRequired);
        }
        if self.mode != BlackoutMode::Inactive {
            self.mode = if self.policy.recovery_fade_in_us > 0 {
                self.recovery_started_us = Some(now_us);
                BlackoutMode::RecoveringFadeIn
            } else {
                self.recovery_started_us = None;
                BlackoutMode::Inactive
            };
        }
        Ok(self.mode)
    }

    pub fn output_scale_bp(&mut self, now_us: u64) -> u16 {
        match self.mode {
            BlackoutMode::Inactive => BP_MAX as u16,
            BlackoutMode::EngagedLatched => 0,
            BlackoutMode::RecoveringFadeIn => {
                let el = now_us.saturating_sub(self.recovery_started_us.unwrap_or(now_us));
                let dur = self.policy.recovery_fade_in_us;
                if dur == 0 || el >= dur {
                    self.mode = BlackoutMode::Inactive;
                    self.recovery_started_us = None;
                    BP_MAX as u16
                } else {
                    let raw = ((u128::from(el) * u128::from(BP_MAX)) / u128::from(dur)) as u32;
                    evaluate_fade_curve_bp(FadeCurve::EaseOut, raw) as u16
                }
            }
        }
    }

    pub fn check_cue_trigger_allowed(&mut self, cue_id: u32) -> Result<(), DmxTimelineSyncError> {
        if self.mode == BlackoutMode::EngagedLatched && self.policy.latch_block_new_cues {
            self.blocked_cue_attempts = self.blocked_cue_attempts.saturating_add(1);
            return Err(DmxTimelineSyncError::BlackoutLatchLocked(cue_id));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DmxFrameEmitResult {
    Emitted {
        emitted_at_us: u64,
        universes: Vec<u16>,
        blackout_bypass: bool,
    },
    Throttled {
        next_due_us: u64,
        pending_universes: Vec<u16>,
    },
    IdleNoChanges,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniverseFrameSnapshot {
    pub universe: u16,
    pub frame_sequence: u64,
    pub updated_at_us: u64,
    pub slots: Vec<u8>,
}

impl UniverseFrameSnapshot {
    fn blank(universe: u16) -> Self {
        Self {
            universe,
            frame_sequence: 0,
            updated_at_us: 0,
            slots: vec![0u8; DMX_SLOTS_PER_UNIVERSE],
        }
    }

    pub fn channel_value(&self, channel: u16) -> Result<u8, DmxTimelineSyncError> {
        if !(DMX_MIN_CHANNEL..=DMX_MAX_CHANNEL).contains(&channel) {
            return Err(DmxTimelineSyncError::ChannelOutOfBounds(
                self.universe,
                channel,
            ));
        }
        Ok(self.slots[usize::from(channel - 1)])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineTickOutcome {
    pub timestamp_us: u64,
    pub musical_position: MusicalPosition,
    pub triggered_cues: Vec<u32>,
    pub completed_cues: Vec<u32>,
    pub blocked_cues: Vec<u32>,
    pub emit_result: DmxFrameEmitResult,
    pub blackout_mode: BlackoutMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineDiagnosticsSnapshot {
    pub current_time_us: u64,
    pub current_position: MusicalPosition,
    pub active_universe_count: usize,
    pub patched_fixture_count: usize,
    pub active_cue_count: usize,
    pub grand_master_bp: u16,
    pub refresh_hz: u32,
    pub frames_emitted: u64,
    pub frames_throttled: u64,
    pub blackout_bypass_emits: u64,
    pub blackout_mode: BlackoutMode,
}

#[derive(Debug, Clone)]
pub struct DmxLightingCueSyncEngine {
    patch_table: UniversePatchTable,
    timeline: MusicalTimelineSync,
    cues: BTreeMap<u32, LightingCue>,
    scheduled: BTreeMap<u32, (u64, bool)>,
    active_cues: BTreeMap<u32, ActiveCueInstance>,
    next_trigger_seq: u64,
    refresh_hz: u32,
    min_frame_interval_us: u64,
    last_emitted_us: Option<u64>,
    dirty_universes: BTreeSet<u16>,
    frames_emitted: u64,
    frames_throttled: u64,
    blackout_bypass_emits: u64,
    blackout: BlackoutController,
    universes: BTreeMap<u16, UniverseFrameSnapshot>,
    arbitration: BTreeMap<DmxAddress, ChannelArbitrationRecord>,
    grand_master_bp: u16,
    current_time_us: u64,
    audit_log: Vec<(u64, String)>,
}

impl DmxLightingCueSyncEngine {
    pub fn new(
        clock: MusicalClockConfig,
        refresh_hz: u32,
        blackout_policy: BlackoutPolicy,
    ) -> Result<Self, DmxTimelineSyncError> {
        if !(DMX_MIN_REFRESH_HZ..=DMX_MAX_REFRESH_HZ).contains(&refresh_hz) {
            return Err(DmxTimelineSyncError::InvalidRefreshRateHz(refresh_hz));
        }
        Ok(Self {
            patch_table: UniversePatchTable::default(),
            timeline: MusicalTimelineSync::new(clock)?,
            cues: BTreeMap::new(),
            scheduled: BTreeMap::new(),
            active_cues: BTreeMap::new(),
            next_trigger_seq: 1,
            refresh_hz,
            min_frame_interval_us: US_PER_SEC / u64::from(refresh_hz),
            last_emitted_us: None,
            dirty_universes: BTreeSet::new(),
            frames_emitted: 0,
            frames_throttled: 0,
            blackout_bypass_emits: 0,
            blackout: BlackoutController::new(blackout_policy),
            universes: BTreeMap::new(),
            arbitration: BTreeMap::new(),
            grand_master_bp: BP_MAX as u16,
            current_time_us: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn patch_table(&self) -> &UniversePatchTable {
        &self.patch_table
    }

    pub fn blackout_controller(&self) -> &BlackoutController {
        &self.blackout
    }

    pub fn audit_events(&self) -> &[(u64, String)] {
        &self.audit_log
    }

    pub fn patch_fixture(&mut self, patch: FixturePatch) -> Result<(), DmxTimelineSyncError> {
        let (fid, uni, start) = (patch.fixture_id, patch.universe, patch.start_channel);
        self.patch_table.patch_fixture(patch)?;
        let buf = self
            .universes
            .entry(uni)
            .or_insert_with(|| UniverseFrameSnapshot::blank(uni));
        if let Some(p) = self.patch_table.fixtures.get(&fid) {
            for d in &p.channels {
                if let Ok(a) = DmxAddress::new(uni, start.saturating_add(d.offset)) {
                    buf.slots[a.slot_index()] = d.default_value;
                }
            }
        }
        self.dirty_universes.insert(uni);
        self.record_audit(format!("配接灯具 {} 至域 {}", fid, uni));
        Ok(())
    }

    pub fn unpatch_fixture(
        &mut self,
        fixture_id: u32,
    ) -> Result<FixturePatch, DmxTimelineSyncError> {
        let removed = self.patch_table.unpatch_fixture(fixture_id)?;
        if let Some(buf) = self.universes.get_mut(&removed.universe) {
            for d in &removed.channels {
                if let Ok(addr) =
                    DmxAddress::new(removed.universe, removed.start_channel + d.offset)
                {
                    buf.slots[addr.slot_index()] = 0;
                    self.arbitration.remove(&addr);
                }
            }
            self.dirty_universes.insert(removed.universe);
        }
        self.record_audit(format!("卸载灯具 {}", fixture_id));
        Ok(removed)
    }

    pub fn register_cue(&mut self, cue: LightingCue) -> Result<(), DmxTimelineSyncError> {
        let bad = self.cues.len() >= MAX_REGISTERED_CUES
            || self.cues.contains_key(&cue.cue_id)
            || cue.priority > MAX_PRIORITY
            || cue.targets.is_empty()
            || cue.fade_in_us > 3_600_000_000
            || cue.fade_out_us > 3_600_000_000;
        if bad {
            return Err(DmxTimelineSyncError::InvalidConfig(format!(
                "场景 {} 参数无效",
                cue.cue_id
            )));
        }
        let mut seen = BTreeSet::new();
        for t in &cue.targets {
            if !seen.insert(t.address) {
                return Err(DmxTimelineSyncError::InvalidConfig(format!(
                    "场景 {} 通道重复",
                    cue.cue_id
                )));
            }
            let u = t.address.universe();
            self.universes
                .entry(u)
                .or_insert_with(|| UniverseFrameSnapshot::blank(u));
        }
        let tick = match cue.trigger {
            CueTriggerRule::ExactPosition(p) => Some(self.timeline.position_to_ticks(p)?),
            CueTriggerRule::BarQuantized { target_bar, grid } => Some(
                self.timeline.quantize_ticks(
                    self.timeline
                        .position_to_ticks(MusicalPosition::bar_downbeat(target_bar))?,
                    grid,
                ),
            ),
            CueTriggerRule::ManualImmediate => None,
        };
        let cid = cue.cue_id;
        if let Some(tk) = tick {
            self.scheduled.insert(cid, (tk, false));
        }
        self.cues.insert(cid, cue);
        self.record_audit(format!("注册场景 {}", cid));
        Ok(())
    }

    pub fn set_grand_master_bp(&mut self, bp: u16) -> Result<(), DmxTimelineSyncError> {
        if u32::from(bp) > BP_MAX {
            return Err(DmxTimelineSyncError::InvalidConfig(format!(
                "总控 {} 越界",
                bp
            )));
        }
        self.grand_master_bp = bp;
        self.mark_all_dirty();
        self.record_audit(format!("总控 {}", bp));
        Ok(())
    }

    pub fn trigger_cue_manual(
        &mut self,
        cue_id: u32,
        now_us: u64,
    ) -> Result<(), DmxTimelineSyncError> {
        self.check_clock(now_us)?;
        if !self.cues.contains_key(&cue_id) {
            return Err(DmxTimelineSyncError::NotFound(format!("场景 {}", cue_id)));
        }
        self.blackout.check_cue_trigger_allowed(cue_id)?;
        self.activate_cue(cue_id, now_us)?;
        self.current_time_us = now_us;
        Ok(())
    }

    pub fn trigger_emergency_blackout(
        &mut self,
        now_us: u64,
        reason: String,
    ) -> Result<DmxFrameEmitResult, DmxTimelineSyncError> {
        self.check_clock(now_us)?;
        self.current_time_us = now_us;
        self.blackout.trigger(reason.clone())?;
        self.record_audit(format!("紧急黑场：{}", reason));
        self.recompute_all_universes(now_us);
        self.mark_all_dirty();
        Ok(self.emit_if_ready(now_us, self.blackout.policy.bypass_refresh_throttle))
    }

    pub fn release_blackout(
        &mut self,
        now_us: u64,
        confirm: bool,
    ) -> Result<BlackoutMode, DmxTimelineSyncError> {
        self.check_clock(now_us)?;
        self.current_time_us = now_us;
        let mode = self.blackout.release(now_us, confirm)?;
        self.record_audit(String::from("解除紧急黑场"));
        self.mark_all_dirty();
        Ok(mode)
    }

    pub fn advance_to_musical_position(
        &mut self,
        pos: MusicalPosition,
    ) -> Result<TimelineTickOutcome, DmxTimelineSyncError> {
        let ticks = self.timeline.position_to_ticks(pos)?;
        self.advance_to_time(self.timeline.ticks_to_us(ticks))
    }

    pub fn advance_to_time(
        &mut self,
        now_us: u64,
    ) -> Result<TimelineTickOutcome, DmxTimelineSyncError> {
        self.check_clock(now_us)?;
        self.current_time_us = now_us;
        let cur_ticks = self.timeline.us_to_ticks(now_us);
        let look = cur_ticks.saturating_add(u64::from(self.timeline.lookahead_ticks));
        let musical_position = self.timeline.ticks_to_position(cur_ticks);
        let mut due = Vec::new();
        for (&cid, &(tk, fired)) in &self.scheduled {
            if !fired && tk <= look {
                due.push(cid);
            }
        }
        let (mut triggered_cues, mut blocked_cues, mut completed_cues) =
            (Vec::new(), Vec::new(), Vec::new());
        for cid in due {
            if self.blackout.check_cue_trigger_allowed(cid).is_err() {
                blocked_cues.push(cid);
                self.record_audit(format!("黑场拦截 {}", cid));
            } else {
                self.activate_cue(cid, now_us)?;
                self.scheduled.entry(cid).and_modify(|e| e.1 = true);
                triggered_cues.push(cid);
            }
        }
        for (&cid, inst) in &mut self.active_cues {
            if let Some(cue) = self.cues.get(&cid) {
                advance_cue_envelope(inst, cue, now_us);
                if inst.phase == CuePlaybackPhase::Completed {
                    completed_cues.push(cid);
                }
            }
        }
        for &cid in &completed_cues {
            self.active_cues.remove(&cid);
            self.record_audit(format!("完成场景 {}", cid));
        }
        self.recompute_all_universes(now_us);
        let emit_result = self.emit_if_ready(now_us, false);
        Ok(TimelineTickOutcome {
            timestamp_us: now_us,
            musical_position,
            triggered_cues,
            completed_cues,
            blocked_cues,
            emit_result,
            blackout_mode: self.blackout.mode,
        })
    }

    pub fn universe_snapshot(
        &self,
        universe: u16,
    ) -> Result<UniverseFrameSnapshot, DmxTimelineSyncError> {
        if !(DMX_MIN_UNIVERSE..=DMX_MAX_UNIVERSES).contains(&universe) {
            return Err(DmxTimelineSyncError::InvalidUniverse(universe));
        }
        self.universes
            .get(&universe)
            .cloned()
            .ok_or(DmxTimelineSyncError::UnpatchedUniverse(universe))
    }

    pub fn channel_arbitration(
        &self,
        addr: DmxAddress,
    ) -> Result<ChannelArbitrationRecord, DmxTimelineSyncError> {
        if let Some(rec) = self.arbitration.get(&addr) {
            return Ok(*rec);
        }
        let policy = self
            .patch_table
            .channel_desc(addr)
            .map(|d| d.merge_policy)
            .unwrap_or(ChannelMergePolicy::Htp);
        let val = self.live_slot(addr);
        Ok(ChannelArbitrationRecord {
            address: addr,
            policy,
            winning_cue_id: None,
            raw_value: val,
            post_master_value: val,
            final_value: val,
            contributors: 0,
            blackout_clamped: false,
        })
    }

    pub fn diagnostics(&self) -> EngineDiagnosticsSnapshot {
        EngineDiagnosticsSnapshot {
            current_time_us: self.current_time_us,
            current_position: self
                .timeline
                .ticks_to_position(self.timeline.us_to_ticks(self.current_time_us)),
            active_universe_count: self.universes.len(),
            patched_fixture_count: self.patch_table.fixture_count(),
            active_cue_count: self.active_cues.len(),
            grand_master_bp: self.grand_master_bp,
            refresh_hz: self.refresh_hz,
            frames_emitted: self.frames_emitted,
            frames_throttled: self.frames_throttled,
            blackout_bypass_emits: self.blackout_bypass_emits,
            blackout_mode: self.blackout.mode,
        }
    }

    fn check_clock(&self, now_us: u64) -> Result<(), DmxTimelineSyncError> {
        if now_us < self.current_time_us {
            return Err(DmxTimelineSyncError::MonotonicClockViolation(
                self.current_time_us,
                now_us,
            ));
        }
        Ok(())
    }

    fn mark_all_dirty(&mut self) {
        self.dirty_universes.extend(self.universes.keys().copied());
    }

    fn live_slot(&self, addr: DmxAddress) -> u8 {
        self.universes
            .get(&addr.universe())
            .map(|b| b.slots[addr.slot_index()])
            .unwrap_or(0)
    }

    fn emit_if_ready(&mut self, now_us: u64, bypass: bool) -> DmxFrameEmitResult {
        if self.dirty_universes.is_empty() && !bypass {
            return DmxFrameEmitResult::IdleNoChanges;
        }
        if let Some(last) = self.last_emitted_us {
            if now_us.saturating_sub(last) < self.min_frame_interval_us && !bypass {
                self.frames_throttled = self.frames_throttled.saturating_add(1);
                return DmxFrameEmitResult::Throttled {
                    next_due_us: last.saturating_add(self.min_frame_interval_us),
                    pending_universes: self.dirty_universes.iter().copied().collect(),
                };
            }
        }
        let universes: Vec<u16> = core::mem::take(&mut self.dirty_universes)
            .into_iter()
            .collect();
        self.last_emitted_us = Some(now_us);
        self.frames_emitted = self.frames_emitted.saturating_add(1);
        if bypass {
            self.blackout_bypass_emits = self.blackout_bypass_emits.saturating_add(1);
        }
        for &u in &universes {
            if let Some(b) = self.universes.get_mut(&u) {
                b.frame_sequence = b.frame_sequence.saturating_add(1);
                b.updated_at_us = now_us;
            }
        }
        DmxFrameEmitResult::Emitted {
            emitted_at_us: now_us,
            universes,
            blackout_bypass: bypass,
        }
    }

    fn activate_cue(&mut self, cue_id: u32, now_us: u64) -> Result<(), DmxTimelineSyncError> {
        if !self.active_cues.contains_key(&cue_id) && self.active_cues.len() >= MAX_ACTIVE_CUES {
            return Err(DmxTimelineSyncError::InvalidConfig(format!(
                "活跃场景超限 {}",
                MAX_ACTIVE_CUES
            )));
        }
        let Some(cue) = self.cues.get(&cue_id) else {
            return Err(DmxTimelineSyncError::NotFound(format!("场景 {}", cue_id)));
        };
        let mut ltp_baseline = BTreeMap::new();
        for t in &cue.targets {
            ltp_baseline.insert(t.address, self.live_slot(t.address));
        }
        let (phase, weight_bp) = if cue.fade_in_us == 0 {
            (CuePlaybackPhase::Holding, BP_MAX)
        } else {
            (CuePlaybackPhase::FadingIn, 0)
        };
        let seq = self.next_trigger_seq;
        self.next_trigger_seq = self.next_trigger_seq.saturating_add(1);
        self.active_cues.insert(
            cue_id,
            ActiveCueInstance {
                priority: cue.priority,
                trigger_seq: seq,
                triggered_at_us: now_us,
                phase,
                phase_started_us: now_us,
                weight_bp,
                ltp_baseline,
            },
        );
        self.record_audit(format!("触发场景 {}", cue_id));
        Ok(())
    }

    fn recompute_all_universes(&mut self, now_us: u64) {
        let bo_scale = self.blackout.output_scale_bp(now_us);
        let mut addrs: BTreeSet<DmxAddress> = self.arbitration.keys().copied().collect();
        addrs.extend(self.patch_table.channels.keys().copied());
        for &cid in self.active_cues.keys() {
            if let Some(cue) = self.cues.get(&cid) {
                addrs.extend(cue.targets.iter().map(|t| t.address));
            }
        }
        for addr in addrs {
            let rec = self.evaluate_channel(addr, bo_scale);
            if let Some(buf) = self.universes.get_mut(&addr.universe()) {
                let slot = addr.slot_index();
                if buf.slots[slot] != rec.final_value {
                    buf.slots[slot] = rec.final_value;
                    self.dirty_universes.insert(addr.universe());
                }
            }
            self.arbitration.insert(addr, rec);
        }
    }

    fn evaluate_channel(&self, addr: DmxAddress, bo_scale: u16) -> ChannelArbitrationRecord {
        let desc = self.patch_table.channel_desc(addr);
        let prev = self.live_slot(addr);
        let (def_v, mut policy, home_v) = match desc {
            Some(d) => (d.default_value, d.merge_policy, d.home_value),
            None => (0, ChannelMergePolicy::Htp, 0),
        };
        let mut htp: Option<(u8, u32)> = None;
        let mut ltp: Option<((u64, u8, u64), u8, u32)> = None;
        let mut count = 0usize;
        for (&cid, inst) in &self.active_cues {
            let Some(cue) = self.cues.get(&cid) else {
                continue;
            };
            for t in &cue.targets {
                if t.address != addr {
                    continue;
                }
                count += 1;
                if let Some(ov) = t.override_policy {
                    policy = ov;
                }
                if policy == ChannelMergePolicy::Htp {
                    let v = interpolate_dmx_value(0, t.target_value, inst.weight_bp);
                    if htp.is_none_or(|(b, _)| v > b) {
                        htp = Some((v, cid));
                    }
                } else {
                    let from = if inst.phase == CuePlaybackPhase::FadingOut {
                        def_v
                    } else {
                        inst.ltp_baseline.get(&addr).copied().unwrap_or(def_v)
                    };
                    let v = interpolate_dmx_value(from, t.target_value, inst.weight_bp);
                    let rank = (inst.triggered_at_us, inst.priority, inst.trigger_seq);
                    if ltp.is_none_or(|(br, _, _)| rank > br) {
                        ltp = Some((rank, v, cid));
                    }
                }
            }
        }
        let (raw_value, winning_cue_id) = match policy {
            ChannelMergePolicy::Htp => htp.map_or((def_v, None), |(v, c)| (v, Some(c))),
            ChannelMergePolicy::Ltp => ltp.map_or((prev, None), |(_, v, c)| (v, Some(c))),
        };
        let gm_scaled = desc.map_or(policy == ChannelMergePolicy::Htp, |d| {
            d.function.is_scaled_by_grand_master()
        });
        let post_master_value = if gm_scaled {
            scale_dmx_by_bp(raw_value, self.grand_master_bp)
        } else {
            raw_value
        };
        use ChannelBlackoutBehavior as B;
        let def_bo = if policy == ChannelMergePolicy::Htp {
            B::ZeroImmediate
        } else {
            B::HoldLastPosition
        };
        let bo_beh = desc.map_or(def_bo, |d| d.blackout_behavior);
        let (final_value, blackout_clamped) = if self.blackout.mode == BlackoutMode::EngagedLatched
        {
            match bo_beh {
                B::ZeroImmediate => (0, true),
                B::ForceSafeHome(v) => (v, true),
                B::HoldLastPosition => {
                    if self.blackout.policy.respect_ltp_hold_position {
                        (prev, false)
                    } else {
                        (home_v, true)
                    }
                }
            }
        } else if bo_scale < BP_MAX as u16 && bo_beh == B::ZeroImmediate {
            (scale_dmx_by_bp(post_master_value, bo_scale), true)
        } else {
            (post_master_value, false)
        };
        ChannelArbitrationRecord {
            address: addr,
            policy,
            winning_cue_id,
            raw_value,
            post_master_value,
            final_value,
            contributors: count,
            blackout_clamped,
        }
    }

    fn record_audit(&mut self, msg: String) {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        self.audit_log.push((self.current_time_us, msg));
    }
}

fn build_patch(
    fixture_id: u32,
    name: &str,
    universe: u16,
    start_channel: u16,
    funcs: &[ChannelFunction],
) -> FixturePatch {
    let channels = funcs
        .iter()
        .enumerate()
        .map(|(i, f)| FixtureChannelDescriptor::standard(i as u16, *f))
        .collect();
    FixturePatch {
        fixture_id,
        name: String::from(name),
        universe,
        start_channel,
        channels,
    }
}

pub fn build_standard_rgbw_par_patch(
    fixture_id: u32,
    name: &str,
    universe: u16,
    start_channel: u16,
) -> FixturePatch {
    use ChannelFunction::{Blue, Dimmer, Green, Red, Strobe, White};
    build_patch(
        fixture_id,
        name,
        universe,
        start_channel,
        &[Dimmer, Red, Green, Blue, White, Strobe],
    )
}

pub fn build_standard_moving_head_patch(
    fixture_id: u32,
    name: &str,
    universe: u16,
    start_channel: u16,
) -> FixturePatch {
    use ChannelFunction::{
        ColorWheel, Control, Dimmer, GoboWheel, PanCoarse, PanFine, Shutter, TiltCoarse, TiltFine,
        Zoom,
    };
    build_patch(
        fixture_id,
        name,
        universe,
        start_channel,
        &[
            PanCoarse, PanFine, TiltCoarse, TiltFine, Dimmer, Shutter, ColorWheel, GoboWheel, Zoom,
            Control,
        ],
    )
}

#[cfg(test)]
mod tests;
