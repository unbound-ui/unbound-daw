//! Wave-2 独立桥接模块：Amp Designer & Pedalboard Studio（#444）。
//!
//! 职责边界：
//! 1. Core (`unbound_daw_core::amp_pedalboard`) ↔ DSP (`amp_sim` / `cab_convolver` / `pedalboard`)
//!    ↔ UI (`crate::views::amp_pedalboard_studio`) 双向参数与枚举映射。
//! 2. 箱体 IR 零延迟无爆音热切换桥接：程序化双麦合成 IR 与用户自定义 WAV IR（单/立体声）热切换与回退。
//! 3. Bypass 切换与踏板顺序重排/跨区拖拽的 UI Action → Core Command 转换与 Undo/Redo 同步。
//! 4. 零堆分配音频路径与无锁原子遥测桥接，严守零不安全代码、有序映射与无崩溃红线。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use thiserror::Error;
use unbound_daw_core::amp_pedalboard::{
    AmpHeadSpec as CoreAmpHeadSpec, AmpPedalboardCommand, AmpPedalboardError, AmpPedalboardHistory,
    AmpRigState, AmpTopology as CoreAmpTopology, CabIrSource, CabModel as CoreCabModel, CabRigSpec,
    CustomIrSourceRef, DualMicSpec as CoreDualMicSpec,
    MAX_MASTER_VOLUME_DB as CORE_MAX_MASTER_VOLUME_DB,
    MIN_MASTER_VOLUME_DB as CORE_MIN_MASTER_VOLUME_DB, MicModel as CoreMicModel,
    OversamplingFactor as CoreOversamplingFactor, PedalKind as CorePedalKind, PedalSlotId,
    PedalSlotSpec as CorePedalSlotSpec, PedalZone as CorePedalZone, load_project_amp_pedalboard,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_dsp::amp_sim::amp_head::{
    MAX_MASTER_VOLUME_DB as DSP_MAX_MASTER_VOLUME_DB,
    MAX_NOISE_GATE_THRESHOLD_DB as DSP_MAX_NOISE_GATE_THRESHOLD_DB,
    MAX_TIGHT_HPF_HZ as DSP_MAX_TIGHT_HPF_HZ, MIN_MASTER_VOLUME_DB as DSP_MIN_MASTER_VOLUME_DB,
    MIN_NOISE_GATE_THRESHOLD_DB as DSP_MIN_NOISE_GATE_THRESHOLD_DB,
    MIN_TIGHT_HPF_HZ as DSP_MIN_TIGHT_HPF_HZ,
};
use unbound_daw_dsp::amp_sim::{
    AmpHeadConfig as DspAmpHeadConfig, AmpSimError, AmpTopology as DspAmpTopology,
    OversamplingRate as DspOversamplingRate, WhiteBoxAmpHead, db_to_linear,
};
use unbound_daw_dsp::cab_convolver::{
    CAB_BLOCK_SIZE, CAB_PREVIEW_POINTS, CabConvolverError, CabModel as DspCabModel,
    DualMicSpec as DspDualMicSpec, FreqResponsePoint, MAX_PARTITIONS, MicModel as DspMicModel,
    MicPlacementSpec as DspMicPlacementSpec, PartitionedIrSpectrum, StereoPartitionedCabConvolver,
    WavIrLoadConfig, load_user_wav_ir, load_user_wav_ir_bytes, synthesize_dual_mic_cab_ir,
};
use unbound_daw_dsp::pedalboard::{
    AutoWahDirection, AutoWahFilterMode, AutoWahParams, ChorusParams, FlangerParams, FuzzParams,
    OverdriveParams, PedalConfig as DspPedalConfig, PedalZone as DspPedalZone, PedalboardChain,
    PedalboardError, PhaserParams, PhaserStages, SpringReverbParams, TremoloParams,
    TremoloWaveform,
};
use unbound_ui::theme::ThemeKind;

use crate::views::amp_pedalboard_studio::{
    AmpKnobKind, AmpPedalboardStudioState, AmpStudioAction, AmpTopologyKind, CabinetModelKind,
    FREQ_RESPONSE_POINTS, MicChannel, MicModelKind, MicPlacementState, OversamplingMode,
    PedalKind as UiPedalKind, PedalSlotState, PedalZone as UiPedalZone,
};

/// 桥接层统一错误类型。
#[derive(Debug, Error)]
pub enum AmpPedalboardBridgeError {
    #[error("core amp/pedalboard error: {0}")]
    Core(#[from] AmpPedalboardError),
    #[error("amp head dsp error: {0}")]
    AmpSim(#[from] AmpSimError),
    #[error("cabinet convolver dsp error: {0}")]
    CabConvolver(#[from] CabConvolverError),
    #[error("pedalboard dsp error: {0}")]
    Pedalboard(#[from] PedalboardError),
    #[error("audio buffer length mismatch: in=({in_l}, {in_r}), out=({out_l}, {out_r})")]
    AudioBufferLengthMismatch {
        in_l: usize,
        in_r: usize,
        out_l: usize,
        out_r: usize,
    },
    #[error("invalid sample rate {0} Hz for amp/pedalboard bridge")]
    InvalidSampleRate(u32),
    #[error("empty custom IR display name or asset path")]
    EmptyCustomIrMetadata,
}

/// 箱体卷积器当前激活的 IR 模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CabIrSwitchMode {
    Procedural,
    CustomWav,
}

/// 箱体 IR 切换与频响预览回执。
#[derive(Debug, Clone, PartialEq)]
pub struct CabIrBridgeReport {
    pub mode: CabIrSwitchMode,
    pub display_name: String,
    pub sample_rate_hz: u32,
    pub active_partitions: usize,
    pub hot_swapped: bool,
    pub freq_response_64: [FreqResponsePoint; CAB_PREVIEW_POINTS],
}

// ============================================================================
// Core ↔ UI ↔ DSP 枚举映射
// ============================================================================

pub const fn core_topology_to_ui(topology: CoreAmpTopology) -> AmpTopologyKind {
    match topology {
        CoreAmpTopology::AmericanClean => AmpTopologyKind::AmericanClean,
        CoreAmpTopology::BritishCrunch => AmpTopologyKind::BritishCrunch,
        CoreAmpTopology::ModernLead => AmpTopologyKind::ModernLead,
        CoreAmpTopology::ClassicBassDi => AmpTopologyKind::ClassicBassDi,
    }
}

pub const fn ui_topology_to_core(topology: AmpTopologyKind) -> CoreAmpTopology {
    match topology {
        AmpTopologyKind::AmericanClean => CoreAmpTopology::AmericanClean,
        AmpTopologyKind::BritishCrunch => CoreAmpTopology::BritishCrunch,
        AmpTopologyKind::ModernLead => CoreAmpTopology::ModernLead,
        AmpTopologyKind::ClassicBassDi => CoreAmpTopology::ClassicBassDi,
    }
}

pub const fn core_topology_to_dsp(topology: CoreAmpTopology) -> DspAmpTopology {
    match topology {
        CoreAmpTopology::AmericanClean => DspAmpTopology::AmericanClean,
        CoreAmpTopology::BritishCrunch => DspAmpTopology::BritishCrunch,
        CoreAmpTopology::ModernLead => DspAmpTopology::ModernLead,
        CoreAmpTopology::ClassicBassDi => DspAmpTopology::ClassicBassDi,
    }
}

pub const fn core_oversampling_to_ui(os: CoreOversamplingFactor) -> OversamplingMode {
    match os {
        CoreOversamplingFactor::X1 => OversamplingMode::Standard,
        CoreOversamplingFactor::X4 => OversamplingMode::FourX,
        CoreOversamplingFactor::X8 => OversamplingMode::EightX,
    }
}

pub const fn ui_oversampling_to_core(os: OversamplingMode) -> CoreOversamplingFactor {
    match os {
        OversamplingMode::Standard => CoreOversamplingFactor::X1,
        OversamplingMode::FourX => CoreOversamplingFactor::X4,
        OversamplingMode::EightX => CoreOversamplingFactor::X8,
    }
}

pub const fn core_oversampling_to_dsp(os: CoreOversamplingFactor) -> DspOversamplingRate {
    match os {
        CoreOversamplingFactor::X1 => DspOversamplingRate::X1,
        CoreOversamplingFactor::X4 => DspOversamplingRate::X4,
        CoreOversamplingFactor::X8 => DspOversamplingRate::X8,
    }
}

pub const fn core_cab_model_to_ui(model: CoreCabModel) -> CabinetModelKind {
    match model {
        CoreCabModel::OpenBack1x12 => CabinetModelKind::OpenBack1x12,
        CoreCabModel::ClosedBack2x12 => CabinetModelKind::ClosedBack2x12,
        CoreCabModel::Vintage4x12 => CabinetModelKind::Vintage4x12,
        CoreCabModel::Bass8x10 => CabinetModelKind::Bass8x10,
    }
}

pub const fn ui_cab_model_to_core(model: CabinetModelKind) -> CoreCabModel {
    match model {
        CabinetModelKind::OpenBack1x12 => CoreCabModel::OpenBack1x12,
        CabinetModelKind::ClosedBack2x12 => CoreCabModel::ClosedBack2x12,
        CabinetModelKind::Vintage4x12 => CoreCabModel::Vintage4x12,
        CabinetModelKind::Bass8x10 => CoreCabModel::Bass8x10,
    }
}

pub const fn core_cab_model_to_dsp(model: CoreCabModel) -> DspCabModel {
    match model {
        CoreCabModel::OpenBack1x12 => DspCabModel::OpenBack1x12,
        CoreCabModel::ClosedBack2x12 => DspCabModel::ClosedBack2x12,
        CoreCabModel::Vintage4x12 => DspCabModel::Vintage4x12,
        CoreCabModel::Bass8x10 => DspCabModel::Bass8x10,
    }
}

pub const fn core_mic_model_to_ui(model: CoreMicModel) -> MicModelKind {
    match model {
        CoreMicModel::Dynamic57 => MicModelKind::Dynamic57,
        CoreMicModel::Condenser414 => MicModelKind::Condenser414,
        CoreMicModel::Ribbon121 => MicModelKind::Ribbon121,
        CoreMicModel::BassDynamic52 => MicModelKind::BassDynamic52,
    }
}

pub const fn ui_mic_model_to_core(model: MicModelKind) -> CoreMicModel {
    match model {
        MicModelKind::Dynamic57 => CoreMicModel::Dynamic57,
        MicModelKind::Condenser414 => CoreMicModel::Condenser414,
        MicModelKind::Ribbon121 => CoreMicModel::Ribbon121,
        MicModelKind::BassDynamic52 => CoreMicModel::BassDynamic52,
    }
}

pub const fn core_mic_model_to_dsp(model: CoreMicModel) -> DspMicModel {
    match model {
        CoreMicModel::Dynamic57 => DspMicModel::Dynamic57,
        CoreMicModel::Condenser414 => DspMicModel::Condenser414,
        CoreMicModel::Ribbon121 => DspMicModel::Ribbon121,
        CoreMicModel::BassDynamic52 => DspMicModel::BassDynamic52,
    }
}

pub const fn core_pedal_kind_to_ui(kind: CorePedalKind) -> UiPedalKind {
    match kind {
        CorePedalKind::Overdrive => UiPedalKind::Overdrive,
        CorePedalKind::Fuzz => UiPedalKind::Fuzz,
        CorePedalKind::Chorus => UiPedalKind::Chorus,
        CorePedalKind::Phaser => UiPedalKind::Phaser,
        CorePedalKind::Flanger => UiPedalKind::Flanger,
        CorePedalKind::SpringReverb => UiPedalKind::SpringReverb,
        CorePedalKind::Tremolo => UiPedalKind::Tremolo,
        CorePedalKind::AutoWah => UiPedalKind::AutoWah,
    }
}

pub const fn ui_pedal_kind_to_core(kind: UiPedalKind) -> CorePedalKind {
    match kind {
        UiPedalKind::Overdrive => CorePedalKind::Overdrive,
        UiPedalKind::Fuzz => CorePedalKind::Fuzz,
        UiPedalKind::Chorus => CorePedalKind::Chorus,
        UiPedalKind::Phaser => CorePedalKind::Phaser,
        UiPedalKind::Flanger => CorePedalKind::Flanger,
        UiPedalKind::SpringReverb => CorePedalKind::SpringReverb,
        UiPedalKind::Tremolo => CorePedalKind::Tremolo,
        UiPedalKind::AutoWah => CorePedalKind::AutoWah,
    }
}

pub const fn core_pedal_zone_to_ui(zone: CorePedalZone) -> UiPedalZone {
    match zone {
        CorePedalZone::PreAmp => UiPedalZone::PreAmp,
        CorePedalZone::PostAmpLoop => UiPedalZone::PostAmpLoop,
    }
}

pub const fn ui_pedal_zone_to_core(zone: UiPedalZone) -> CorePedalZone {
    match zone {
        UiPedalZone::PreAmp => CorePedalZone::PreAmp,
        UiPedalZone::PostAmpLoop => CorePedalZone::PostAmpLoop,
    }
}

pub const fn core_pedal_zone_to_dsp(zone: CorePedalZone) -> DspPedalZone {
    match zone {
        CorePedalZone::PreAmp => DspPedalZone::PreAmp,
        CorePedalZone::PostAmpLoop => DspPedalZone::PostAmpLoop,
    }
}

// ============================================================================
// 参数归一化与物理量映射
// ============================================================================

/// 将 Core 主音量（-48..=+12 dB）线性归一化为 UI 旋钮值（0.0..=1.0）。
pub fn master_db_to_ui_norm(master_db: f64) -> f32 {
    let clamped = if master_db.is_finite() {
        master_db.clamp(CORE_MIN_MASTER_VOLUME_DB, CORE_MAX_MASTER_VOLUME_DB)
    } else {
        0.0
    };
    let span = CORE_MAX_MASTER_VOLUME_DB - CORE_MIN_MASTER_VOLUME_DB;
    ((clamped - CORE_MIN_MASTER_VOLUME_DB) / span).clamp(0.0, 1.0) as f32
}

/// 将 UI 主音量旋钮值（0.0..=1.0）反映射为 Core 主音量（-48..=+12 dB）。
pub fn ui_norm_to_master_db(norm: f32) -> f64 {
    let safe = if norm.is_finite() {
        f64::from(norm).clamp(0.0, 1.0)
    } else {
        0.8
    };
    let span = CORE_MAX_MASTER_VOLUME_DB - CORE_MIN_MASTER_VOLUME_DB;
    CORE_MIN_MASTER_VOLUME_DB + safe * span
}

#[inline]
fn sanitize_norm_f64(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback
    }
}

#[inline]
fn lerp(min: f64, max: f64, t: f64) -> f64 {
    min + (max - min) * t.clamp(0.0, 1.0)
}

#[inline]
fn pedal_param(params: &BTreeMap<String, f64>, key: &str, fallback: f64) -> f64 {
    params
        .get(key)
        .copied()
        .map(|v| sanitize_norm_f64(v, fallback))
        .unwrap_or(fallback)
}

/// 将 Core `AmpHeadSpec` 映射为 DSP `AmpHeadConfig`，并对跨边界物理量做安全钳位。
pub fn core_amp_head_to_dsp_config(head: &CoreAmpHeadSpec) -> DspAmpHeadConfig {
    let base = match head.topology {
        CoreAmpTopology::AmericanClean => DspAmpHeadConfig::american_clean(),
        CoreAmpTopology::BritishCrunch => DspAmpHeadConfig::british_crunch(),
        CoreAmpTopology::ModernLead => DspAmpHeadConfig::modern_lead(),
        CoreAmpTopology::ClassicBassDi => DspAmpHeadConfig::classic_bass_di(),
    };
    let master_db = if head.master_volume_db.is_finite() {
        head.master_volume_db
            .clamp(DSP_MIN_MASTER_VOLUME_DB, DSP_MAX_MASTER_VOLUME_DB)
    } else {
        base.master_volume_db
    };
    let tight_hpf_hz = if head.tight_hpf_hz.is_finite() {
        head.tight_hpf_hz
            .clamp(DSP_MIN_TIGHT_HPF_HZ, DSP_MAX_TIGHT_HPF_HZ)
    } else {
        base.tight_hpf_hz
    };
    let gate_threshold_db = if head.noise_gate.threshold_db.is_finite() {
        head.noise_gate.threshold_db.clamp(
            DSP_MIN_NOISE_GATE_THRESHOLD_DB,
            DSP_MAX_NOISE_GATE_THRESHOLD_DB,
        )
    } else {
        base.noise_gate_threshold_db
    };
    DspAmpHeadConfig {
        topology: core_topology_to_dsp(head.topology),
        oversampling: core_oversampling_to_dsp(head.oversampling),
        gain: sanitize_norm_f64(head.input_gain, base.gain),
        bass: sanitize_norm_f64(head.bass, base.bass),
        mid: sanitize_norm_f64(head.mid, base.mid),
        treble: sanitize_norm_f64(head.treble, base.treble),
        presence: sanitize_norm_f64(head.presence, base.presence),
        depth: sanitize_norm_f64(head.depth, base.depth),
        sag: sanitize_norm_f64(head.sag, base.sag),
        sag_attack_ms: base.sag_attack_ms,
        sag_release_ms: base.sag_release_ms,
        master_volume_db: master_db,
        bright_cap: head.bright_cap,
        tight_hpf_hz,
        noise_gate_threshold_db: gate_threshold_db,
        noise_gate_enabled: head.noise_gate.enabled,
        bass_crossover_hz: base.bass_crossover_hz,
    }
}

/// 将 Core `CabModel` 与 `DualMicSpec` 映射为 DSP `DualMicSpec`。
pub fn core_dual_mic_to_dsp_spec(cab: CoreCabModel, dual: &CoreDualMicSpec) -> DspDualMicSpec {
    DspDualMicSpec {
        cab: core_cab_model_to_dsp(cab),
        mic_a: DspMicPlacementSpec::new(
            core_mic_model_to_dsp(dual.mic_a.model),
            sanitize_norm_f64(dual.mic_a.axis_offset, 0.25),
            if dual.mic_a.distance_cm.is_finite() {
                dual.mic_a.distance_cm.clamp(2.0, 40.0)
            } else {
                6.0
            },
            if dual.mic_a.angle_deg.is_finite() {
                dual.mic_a.angle_deg.clamp(0.0, 45.0)
            } else {
                0.0
            },
        ),
        mic_b: DspMicPlacementSpec::new(
            core_mic_model_to_dsp(dual.mic_b.model),
            sanitize_norm_f64(dual.mic_b.axis_offset, 0.55),
            if dual.mic_b.distance_cm.is_finite() {
                dual.mic_b.distance_cm.clamp(2.0, 40.0)
            } else {
                12.0
            },
            if dual.mic_b.angle_deg.is_finite() {
                dual.mic_b.angle_deg.clamp(0.0, 45.0)
            } else {
                15.0
            },
        ),
        mic_b_invert_phase: dual.mic_b_invert_phase,
        mic_b_delay_ms: if dual.mic_b_delay_ms.is_finite() {
            dual.mic_b_delay_ms.clamp(0.0, 5.0)
        } else {
            0.0
        },
        blend: sanitize_norm_f64(dual.blend, 0.35),
    }
}

/// 将 Core `PedalSlotSpec`（归一化 0..=1 参数）映射为 DSP 物理量 `PedalConfig`。
pub fn core_pedal_slot_to_dsp_config(slot: &CorePedalSlotSpec) -> DspPedalConfig {
    let p = &slot.params;
    match slot.kind {
        CorePedalKind::Overdrive => DspPedalConfig::Overdrive(OverdriveParams {
            drive: pedal_param(p, "drive", 0.55),
            tone: pedal_param(p, "tone", 0.55),
            level: pedal_param(p, "level", 0.65),
        }),
        CorePedalKind::Fuzz => DspPedalConfig::Fuzz(FuzzParams {
            fuzz: pedal_param(p, "fuzz", 0.72),
            bias_sag_gate: pedal_param(p, "gate_sag", 0.25),
            tone: pedal_param(p, "tone", 0.48),
            level: pedal_param(p, "level", 0.62),
        }),
        CorePedalKind::Chorus => DspPedalConfig::Chorus(ChorusParams {
            rate_hz: lerp(0.05, 8.0, pedal_param(p, "rate", 0.35)),
            depth: pedal_param(p, "depth", 0.45),
            tone: pedal_param(p, "tone", 0.58),
            mix: pedal_param(p, "mix", 0.40),
        }),
        CorePedalKind::Phaser => {
            let stages_norm = pedal_param(p, "stages", 0.50);
            let stages = if stages_norm < 0.34 {
                PhaserStages::Four
            } else if stages_norm < 0.67 {
                PhaserStages::Six
            } else {
                PhaserStages::Eight
            };
            DspPedalConfig::Phaser(PhaserParams {
                stages,
                rate_hz: lerp(0.05, 10.0, pedal_param(p, "rate", 0.30)),
                depth: pedal_param(p, "depth", 0.60),
                feedback: lerp(-0.85, 0.85, pedal_param(p, "feedback", 0.45)),
                mix: pedal_param(p, "mix", 0.45),
            })
        }
        CorePedalKind::Flanger => DspPedalConfig::Flanger(FlangerParams {
            rate_hz: lerp(0.05, 8.0, pedal_param(p, "rate", 0.28)),
            depth: pedal_param(p, "depth", 0.52),
            manual_ms: lerp(0.3, 10.0, pedal_param(p, "delay_base", 0.30)),
            feedback: lerp(-0.85, 0.85, pedal_param(p, "feedback", 0.40)),
            through_zero: pedal_param(p, "through_zero", 0.0) >= 0.5,
            mix: pedal_param(p, "mix", 0.42),
        }),
        CorePedalKind::SpringReverb => DspPedalConfig::SpringReverb(SpringReverbParams {
            decay: pedal_param(p, "decay", 0.48),
            tone: pedal_param(p, "tone", 0.56),
            drip: pedal_param(p, "drip", 0.35),
            mix: pedal_param(p, "mix", 0.30),
        }),
        CorePedalKind::Tremolo => {
            let wf_norm = pedal_param(p, "waveform", 0.0);
            let waveform = if wf_norm < 0.34 {
                TremoloWaveform::Sine
            } else if wf_norm < 0.67 {
                TremoloWaveform::Triangle
            } else {
                TremoloWaveform::Square
            };
            DspPedalConfig::Tremolo(TremoloParams {
                rate_hz: lerp(0.5, 16.0, pedal_param(p, "rate", 0.42)),
                depth: pedal_param(p, "depth", 0.50),
                waveform,
                stereo_phase_deg: lerp(0.0, 180.0, pedal_param(p, "stereo_phase", 0.25)),
            })
        }
        CorePedalKind::AutoWah => {
            let dir_norm = pedal_param(p, "direction", 0.0);
            let direction = if dir_norm < 0.5 {
                AutoWahDirection::Up
            } else {
                AutoWahDirection::Down
            };
            DspPedalConfig::AutoWah(AutoWahParams {
                sensitivity: pedal_param(p, "sensitivity", 0.60),
                resonance: pedal_param(p, "resonance", 0.55),
                range: pedal_param(p, "range", 0.65),
                direction,
                filter_mode: AutoWahFilterMode::BandPass,
                mix: pedal_param(p, "mix", 0.70),
            })
        }
    }
}

/// 将单块面板 4 旋钮索引映射为 Core 允许的参数键名。
pub const fn ui_pedal_param_key(kind: CorePedalKind, param_index: usize) -> Option<&'static str> {
    match (kind, param_index) {
        (CorePedalKind::Overdrive, 0) => Some("drive"),
        (CorePedalKind::Overdrive, 1) => Some("tone"),
        (CorePedalKind::Overdrive, 2) => Some("level"),
        (CorePedalKind::Fuzz, 0) => Some("fuzz"),
        (CorePedalKind::Fuzz, 1) => Some("gate_sag"),
        (CorePedalKind::Fuzz, 2) => Some("tone"),
        (CorePedalKind::Fuzz, 3) => Some("level"),
        (CorePedalKind::Chorus, 0) => Some("rate"),
        (CorePedalKind::Chorus, 1) => Some("depth"),
        (CorePedalKind::Chorus, 2) => Some("tone"),
        (CorePedalKind::Chorus, 3) => Some("mix"),
        (CorePedalKind::Phaser, 0) => Some("stages"),
        (CorePedalKind::Phaser, 1) => Some("rate"),
        (CorePedalKind::Phaser, 2) => Some("depth"),
        (CorePedalKind::Phaser, 3) => Some("feedback"),
        (CorePedalKind::Flanger, 0) => Some("rate"),
        (CorePedalKind::Flanger, 1) => Some("depth"),
        (CorePedalKind::Flanger, 2) => Some("delay_base"),
        (CorePedalKind::Flanger, 3) => Some("feedback"),
        (CorePedalKind::SpringReverb, 0) => Some("decay"),
        (CorePedalKind::SpringReverb, 1) => Some("tone"),
        (CorePedalKind::SpringReverb, 2) => Some("drip"),
        (CorePedalKind::SpringReverb, 3) => Some("mix"),
        (CorePedalKind::Tremolo, 0) => Some("rate"),
        (CorePedalKind::Tremolo, 1) => Some("depth"),
        (CorePedalKind::Tremolo, 2) => Some("waveform"),
        (CorePedalKind::Tremolo, 3) => Some("stereo_phase"),
        (CorePedalKind::AutoWah, 0) => Some("sensitivity"),
        (CorePedalKind::AutoWah, 1) => Some("resonance"),
        (CorePedalKind::AutoWah, 2) => Some("range"),
        (CorePedalKind::AutoWah, 3) => Some("mix"),
        _ => None,
    }
}

fn core_pedal_to_ui_params(slot: &CorePedalSlotSpec) -> [f32; 4] {
    let mut out = [0.5_f32; 4];
    for (idx, dst) in out.iter_mut().enumerate() {
        if let Some(key) = ui_pedal_param_key(slot.kind, idx) {
            let val = pedal_param(&slot.params, key, 0.5);
            *dst = val as f32;
        }
    }
    out
}

/// 将 Core `AmpRigState` 同步投影到 UI `AmpPedalboardStudioState`。
pub fn sync_ui_from_core_rig(rig: &AmpRigState, ui: &mut AmpPedalboardStudioState) {
    ui.amp_topology = core_topology_to_ui(rig.amp_head.topology);
    ui.oversampling = core_oversampling_to_ui(rig.amp_head.oversampling);
    ui.amp_bypassed = rig.amp_head.bypassed;
    ui.bright_switch = rig.amp_head.bright_cap;
    ui.noise_gate_enabled = rig.amp_head.noise_gate.enabled;

    ui.amp_knobs.insert(
        AmpKnobKind::Gain,
        sanitize_norm_f64(rig.amp_head.input_gain, 0.5) as f32,
    );
    ui.amp_knobs.insert(
        AmpKnobKind::Bass,
        sanitize_norm_f64(rig.amp_head.bass, 0.5) as f32,
    );
    ui.amp_knobs.insert(
        AmpKnobKind::Middle,
        sanitize_norm_f64(rig.amp_head.mid, 0.5) as f32,
    );
    ui.amp_knobs.insert(
        AmpKnobKind::Treble,
        sanitize_norm_f64(rig.amp_head.treble, 0.5) as f32,
    );
    ui.amp_knobs.insert(
        AmpKnobKind::Presence,
        sanitize_norm_f64(rig.amp_head.presence, 0.5) as f32,
    );
    ui.amp_knobs.insert(
        AmpKnobKind::Sag,
        sanitize_norm_f64(rig.amp_head.sag, 0.3) as f32,
    );
    ui.amp_knobs.insert(
        AmpKnobKind::Master,
        master_db_to_ui_norm(rig.amp_head.master_volume_db),
    );

    ui.pedals = rig
        .pedalboard
        .slots
        .iter()
        .map(|slot| {
            let mut ui_slot = PedalSlotState::new(
                slot.slot_id.get().min(u64::from(u32::MAX)) as u32,
                core_pedal_kind_to_ui(slot.kind),
                core_pedal_zone_to_ui(slot.zone),
                core_pedal_to_ui_params(slot),
            );
            ui_slot.bypassed = slot.bypassed;
            ui_slot
        })
        .collect();
    ui.next_slot_id = rig.pedalboard.next_slot_id.min(u64::from(u32::MAX)) as u32;
    if ui.pedals.is_empty() {
        ui.selected_pedal_index = None;
    } else if let Some(sel) = ui.selected_pedal_index {
        if sel >= ui.pedals.len() {
            ui.selected_pedal_index = Some(ui.pedals.len() - 1);
        }
    } else {
        ui.selected_pedal_index = Some(0);
    }

    ui.cabinet_model = core_cab_model_to_ui(rig.cab_rig.cab_model);
    ui.mic_primary = MicPlacementState {
        model: core_mic_model_to_ui(rig.cab_rig.dual_mic.mic_a.model),
        axis_offset: rig.cab_rig.dual_mic.mic_a.axis_offset as f32,
        distance_cm: rig.cab_rig.dual_mic.mic_a.distance_cm as f32,
        angle_deg: rig.cab_rig.dual_mic.mic_a.angle_deg as f32,
    }
    .clamped();
    ui.mic_secondary = MicPlacementState {
        model: core_mic_model_to_ui(rig.cab_rig.dual_mic.mic_b.model),
        axis_offset: rig.cab_rig.dual_mic.mic_b.axis_offset as f32,
        distance_cm: rig.cab_rig.dual_mic.mic_b.distance_cm as f32,
        angle_deg: rig.cab_rig.dual_mic.mic_b.angle_deg as f32,
    }
    .clamped();
    ui.secondary_invert_phase = rig.cab_rig.dual_mic.mic_b_invert_phase;
    ui.secondary_delay_ms = rig.cab_rig.dual_mic.mic_b_delay_ms as f32;
    ui.mic_blend = rig.cab_rig.dual_mic.blend as f32;
    ui.custom_impulse_name = match &rig.cab_rig.ir_source {
        CabIrSource::Procedural => None,
        CabIrSource::CustomWav(meta) => Some(meta.display_name.clone()),
    };
    ui.recompute_tube_indicators();
}

// ============================================================================
// UI Action → Core Command 转换（含 Bypass / 顺序重排 / 跨区拖拽）
// ============================================================================

/// 将 UI 交互事件 `AmpStudioAction` 转换为可持久化与撤销的 Core `AmpPedalboardCommand` 列表。
pub fn translate_ui_action_to_commands(
    track_id: TrackId,
    rig: &AmpRigState,
    ui: &AmpPedalboardStudioState,
    action: &AmpStudioAction,
) -> Vec<AmpPedalboardCommand> {
    match action {
        AmpStudioAction::SelectTopology(topology) => vec![AmpPedalboardCommand::SetAmpTopology {
            track_id,
            topology: ui_topology_to_core(*topology),
            reset_to_topology_defaults: false,
        }],
        AmpStudioAction::CycleOversampling => {
            let mut head = rig.amp_head.clone();
            head.oversampling = ui_oversampling_to_core(ui.oversampling.next());
            vec![AmpPedalboardCommand::UpdateAmpHead {
                track_id,
                amp_head: head,
            }]
        }
        AmpStudioAction::ToggleAmpBypass => vec![AmpPedalboardCommand::SetAmpHeadBypass {
            track_id,
            bypassed: !rig.amp_head.bypassed,
        }],
        AmpStudioAction::ToggleBrightSwitch => {
            let mut head = rig.amp_head.clone();
            head.bright_cap = !head.bright_cap;
            vec![AmpPedalboardCommand::UpdateAmpHead {
                track_id,
                amp_head: head,
            }]
        }
        AmpStudioAction::ToggleNoiseGate => {
            let mut head = rig.amp_head.clone();
            head.noise_gate.enabled = !head.noise_gate.enabled;
            vec![AmpPedalboardCommand::UpdateAmpHead {
                track_id,
                amp_head: head,
            }]
        }
        AmpStudioAction::SetAmpKnob { kind, value } => {
            if !value.is_finite() {
                return Vec::new();
            }
            let clamped = f64::from(value.clamp(0.0, 1.0));
            let mut head = rig.amp_head.clone();
            match kind {
                AmpKnobKind::Gain => head.input_gain = clamped,
                AmpKnobKind::Bass => head.bass = clamped,
                AmpKnobKind::Middle => head.mid = clamped,
                AmpKnobKind::Treble => head.treble = clamped,
                AmpKnobKind::Presence => head.presence = clamped,
                AmpKnobKind::Sag => head.sag = clamped,
                AmpKnobKind::Master => head.master_volume_db = ui_norm_to_master_db(*value),
            }
            vec![AmpPedalboardCommand::UpdateAmpHead {
                track_id,
                amp_head: head,
            }]
        }
        AmpStudioAction::TogglePedalBypass(index) => {
            let Some(slot) = rig.pedalboard.slots.get(*index) else {
                return Vec::new();
            };
            vec![AmpPedalboardCommand::SetPedalBypass {
                track_id,
                slot_id: slot.slot_id,
                bypassed: !slot.bypassed,
            }]
        }
        AmpStudioAction::TogglePedalZone(index) => {
            let Some(slot) = rig.pedalboard.slots.get(*index) else {
                return Vec::new();
            };
            let new_zone = match slot.zone {
                CorePedalZone::PreAmp => CorePedalZone::PostAmpLoop,
                CorePedalZone::PostAmpLoop => CorePedalZone::PreAmp,
            };
            vec![AmpPedalboardCommand::MovePedalZone {
                track_id,
                slot_id: slot.slot_id,
                zone: new_zone,
            }]
        }
        AmpStudioAction::ReorderPedal { from, to } => {
            build_reorder_commands(track_id, rig, *from, *to)
        }
        AmpStudioAction::CommitPedalDrag => {
            let Some(drag) = ui.drag_state else {
                return Vec::new();
            };
            let len = rig.pedalboard.slots.len();
            if len == 0 || drag.source_index >= len {
                return Vec::new();
            }
            let target = if drag.target_insert_index > drag.source_index {
                drag.target_insert_index.saturating_sub(1)
            } else {
                drag.target_insert_index
            }
            .min(len.saturating_sub(1));
            build_reorder_commands(track_id, rig, drag.source_index, target)
        }
        AmpStudioAction::AdjustSelectedPedalParam { param_index, delta } => {
            if !delta.is_finite() || *param_index >= 4 {
                return Vec::new();
            }
            let Some(sel_idx) = ui.selected_pedal_index else {
                return Vec::new();
            };
            let Some(slot) = rig.pedalboard.slots.get(sel_idx) else {
                return Vec::new();
            };
            let Some(key) = ui_pedal_param_key(slot.kind, *param_index) else {
                return Vec::new();
            };
            let cur = pedal_param(&slot.params, key, 0.5);
            let next_val = (cur + f64::from(*delta)).clamp(0.0, 1.0);
            vec![AmpPedalboardCommand::SetPedalParam {
                track_id,
                slot_id: slot.slot_id,
                key: key.to_string(),
                value: next_val,
            }]
        }
        AmpStudioAction::AddPedal { kind, zone } => {
            let core_zone = ui_pedal_zone_to_core(*zone);
            let insert_index = match core_zone {
                CorePedalZone::PreAmp => Some(
                    rig.pedalboard
                        .slots
                        .iter()
                        .filter(|s| s.zone == CorePedalZone::PreAmp)
                        .count(),
                ),
                CorePedalZone::PostAmpLoop => None,
            };
            vec![AmpPedalboardCommand::AddPedal {
                track_id,
                kind: ui_pedal_kind_to_core(*kind),
                zone: core_zone,
                insert_index,
            }]
        }
        AmpStudioAction::RemovePedal(index) => {
            let Some(slot) = rig.pedalboard.slots.get(*index) else {
                return Vec::new();
            };
            vec![AmpPedalboardCommand::RemovePedal {
                track_id,
                slot_id: slot.slot_id,
            }]
        }
        AmpStudioAction::SelectCabinet(cab) => {
            let mut cab_rig = rig.cab_rig.clone();
            cab_rig.cab_model = ui_cab_model_to_core(*cab);
            cab_rig.ir_source = CabIrSource::Procedural;
            vec![AmpPedalboardCommand::UpdateCabRig { track_id, cab_rig }]
        }
        AmpStudioAction::CycleActiveMicModel => {
            let mut dual = rig.cab_rig.dual_mic.clone();
            match ui.active_mic {
                MicChannel::Primary => {
                    dual.mic_a.model = ui_mic_model_to_core(ui.mic_primary.model.next());
                }
                MicChannel::Secondary => {
                    dual.mic_b.model = ui_mic_model_to_core(ui.mic_secondary.model.next());
                }
            }
            vec![AmpPedalboardCommand::UpdateDualMic {
                track_id,
                dual_mic: dual,
            }]
        }
        AmpStudioAction::SetMicPlacement {
            channel,
            axis_offset,
            distance_cm,
        } => {
            if !axis_offset.is_finite() || !distance_cm.is_finite() {
                return Vec::new();
            }
            let mut dual = rig.cab_rig.dual_mic.clone();
            let target = match channel {
                MicChannel::Primary => &mut dual.mic_a,
                MicChannel::Secondary => &mut dual.mic_b,
            };
            target.axis_offset = f64::from(axis_offset.clamp(0.0, 1.0));
            target.distance_cm = f64::from(distance_cm.clamp(2.0, 40.0));
            vec![AmpPedalboardCommand::UpdateDualMic {
                track_id,
                dual_mic: dual,
            }]
        }
        AmpStudioAction::AdjustActiveMicAngle(delta_deg) => {
            if !delta_deg.is_finite() {
                return Vec::new();
            }
            let mut dual = rig.cab_rig.dual_mic.clone();
            let target = match ui.active_mic {
                MicChannel::Primary => &mut dual.mic_a,
                MicChannel::Secondary => &mut dual.mic_b,
            };
            target.angle_deg = (target.angle_deg + f64::from(*delta_deg)).clamp(0.0, 45.0);
            vec![AmpPedalboardCommand::UpdateDualMic {
                track_id,
                dual_mic: dual,
            }]
        }
        AmpStudioAction::ToggleSecondaryPhaseInvert => {
            let mut dual = rig.cab_rig.dual_mic.clone();
            dual.mic_b_invert_phase = !dual.mic_b_invert_phase;
            vec![AmpPedalboardCommand::UpdateDualMic {
                track_id,
                dual_mic: dual,
            }]
        }
        AmpStudioAction::AdjustSecondaryDelayMs(delta_ms) => {
            if !delta_ms.is_finite() {
                return Vec::new();
            }
            let mut dual = rig.cab_rig.dual_mic.clone();
            dual.mic_b_delay_ms = (dual.mic_b_delay_ms + f64::from(*delta_ms)).clamp(0.0, 5.0);
            vec![AmpPedalboardCommand::UpdateDualMic {
                track_id,
                dual_mic: dual,
            }]
        }
        AmpStudioAction::AdjustMicBlend(delta) => {
            if !delta.is_finite() {
                return Vec::new();
            }
            let mut dual = rig.cab_rig.dual_mic.clone();
            dual.blend = (dual.blend + f64::from(*delta)).clamp(0.0, 1.0);
            vec![AmpPedalboardCommand::UpdateDualMic {
                track_id,
                dual_mic: dual,
            }]
        }
        AmpStudioAction::ClearCustomImpulse => {
            let mut cab_rig = rig.cab_rig.clone();
            cab_rig.ir_source = CabIrSource::Procedural;
            vec![AmpPedalboardCommand::UpdateCabRig { track_id, cab_rig }]
        }
        // 纯 UI 视图态（选中/拖拽预览/切换调节麦）与外部 WAV 文件加载（需经 load_custom_wav_ir_* 处理）
        AmpStudioAction::SelectPedal(_)
        | AmpStudioAction::BeginPedalDrag(_)
        | AmpStudioAction::UpdatePedalDragTarget(_)
        | AmpStudioAction::CancelPedalDrag
        | AmpStudioAction::SelectMicChannel(_)
        | AmpStudioAction::ImportCustomImpulse(_) => Vec::new(),
    }
}

fn build_reorder_commands(
    track_id: TrackId,
    rig: &AmpRigState,
    from: usize,
    to: usize,
) -> Vec<AmpPedalboardCommand> {
    let len = rig.pedalboard.slots.len();
    if from >= len || to >= len || from == to {
        return Vec::new();
    }
    let from_slot = &rig.pedalboard.slots[from];
    let target_zone = rig.pedalboard.slots[to].zone;
    let mut cmds = Vec::with_capacity(2);
    if from_slot.zone != target_zone {
        cmds.push(AmpPedalboardCommand::MovePedalZone {
            track_id,
            slot_id: from_slot.slot_id,
            zone: target_zone,
        });
    }
    cmds.push(AmpPedalboardCommand::ReorderPedal {
        track_id,
        from_index: from,
        to_index: to,
    });
    cmds
}

// ============================================================================
// 无锁原子参数与遥测桥接
// ============================================================================

/// 实时音频线程与 UI 线程之间的无锁原子快照桥接。
pub struct AmpPedalboardLockFreeBridge {
    param_gen: AtomicU64,
    applied_gen: AtomicU64,
    rig_enabled: AtomicBool,
    amp_bypassed: AtomicBool,
    cab_bypassed: AtomicBool,
    dry_wet_mix: AtomicU32,
    output_gain_db: AtomicU32,
    active_pedal_count: AtomicU32,
    cab_ir_mode: AtomicU32,
    telemetry_gen: AtomicU64,
    tel_sag_rail_voltage: AtomicU32,
    tel_output_peak_l: AtomicU32,
    tel_output_peak_r: AtomicU32,
}

/// 原子遥测读出快照。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmpPedalboardTelemetry {
    pub generation: u64,
    pub sag_rail_voltage: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
}

impl Default for AmpPedalboardLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl AmpPedalboardLockFreeBridge {
    pub fn new() -> Self {
        Self {
            param_gen: AtomicU64::new(0),
            applied_gen: AtomicU64::new(0),
            rig_enabled: AtomicBool::new(true),
            amp_bypassed: AtomicBool::new(false),
            cab_bypassed: AtomicBool::new(false),
            dry_wet_mix: AtomicU32::new(1.0_f32.to_bits()),
            output_gain_db: AtomicU32::new(0.0_f32.to_bits()),
            active_pedal_count: AtomicU32::new(0),
            cab_ir_mode: AtomicU32::new(0),
            telemetry_gen: AtomicU64::new(0),
            tel_sag_rail_voltage: AtomicU32::new(1.0_f32.to_bits()),
            tel_output_peak_l: AtomicU32::new(0.0_f32.to_bits()),
            tel_output_peak_r: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    pub fn publish_rig(&self, rig: &AmpRigState) -> u64 {
        self.rig_enabled.store(rig.enabled, Ordering::Relaxed);
        self.amp_bypassed
            .store(rig.amp_head.bypassed, Ordering::Relaxed);
        self.cab_bypassed
            .store(rig.cab_rig.bypassed, Ordering::Relaxed);
        self.dry_wet_mix
            .store((rig.dry_wet_mix as f32).to_bits(), Ordering::Relaxed);
        self.output_gain_db
            .store((rig.output_gain_db as f32).to_bits(), Ordering::Relaxed);
        let active_pedals = rig
            .pedalboard
            .slots
            .iter()
            .filter(|slot| !slot.bypassed)
            .count() as u32;
        self.active_pedal_count
            .store(active_pedals, Ordering::Relaxed);
        let mode_code = match rig.cab_rig.ir_source {
            CabIrSource::Procedural => 0,
            CabIrSource::CustomWav(_) => 1,
        };
        self.cab_ir_mode.store(mode_code, Ordering::Relaxed);
        self.param_gen.fetch_add(1, Ordering::Release) + 1
    }

    pub fn mark_applied(&self, generation: u64) {
        self.applied_gen.store(generation, Ordering::Release);
    }

    pub fn param_generation(&self) -> u64 {
        self.param_gen.load(Ordering::Acquire)
    }

    pub fn applied_generation(&self) -> u64 {
        self.applied_gen.load(Ordering::Acquire)
    }

    pub fn publish_telemetry(
        &self,
        sag_rail_voltage: f32,
        output_peak_l: f32,
        output_peak_r: f32,
    ) -> u64 {
        self.tel_sag_rail_voltage
            .store(sag_rail_voltage.to_bits(), Ordering::Relaxed);
        self.tel_output_peak_l
            .store(output_peak_l.to_bits(), Ordering::Relaxed);
        self.tel_output_peak_r
            .store(output_peak_r.to_bits(), Ordering::Relaxed);
        self.telemetry_gen.fetch_add(1, Ordering::Release) + 1
    }

    pub fn read_telemetry(&self) -> AmpPedalboardTelemetry {
        let generation = self.telemetry_gen.load(Ordering::Acquire);
        AmpPedalboardTelemetry {
            generation,
            sag_rail_voltage: f32::from_bits(self.tel_sag_rail_voltage.load(Ordering::Relaxed)),
            output_peak_l: f32::from_bits(self.tel_output_peak_l.load(Ordering::Relaxed)),
            output_peak_r: f32::from_bits(self.tel_output_peak_r.load(Ordering::Relaxed)),
        }
    }

    pub fn is_rig_enabled(&self) -> bool {
        self.rig_enabled.load(Ordering::Relaxed)
    }

    pub fn is_amp_bypassed(&self) -> bool {
        self.amp_bypassed.load(Ordering::Relaxed)
    }

    pub fn is_cab_bypassed(&self) -> bool {
        self.cab_bypassed.load(Ordering::Relaxed)
    }

    pub fn active_pedal_count(&self) -> u32 {
        self.active_pedal_count.load(Ordering::Relaxed)
    }

    pub fn cab_ir_mode(&self) -> CabIrSwitchMode {
        if self.cab_ir_mode.load(Ordering::Relaxed) == 1 {
            CabIrSwitchMode::CustomWav
        } else {
            CabIrSwitchMode::Procedural
        }
    }
}

// ============================================================================
// 主桥接器：AmpPedalboardStudioBridge
// ============================================================================

/// 音箱箱头 + 零延迟分区卷积箱体 + 八槽单块踏板链的完整 Studio 桥接器。
pub struct AmpPedalboardStudioBridge {
    track_id: TrackId,
    sample_rate_hz: u32,
    rig: AmpRigState,
    history: AmpPedalboardHistory,
    ui_state: AmpPedalboardStudioState,
    amp_head: WhiteBoxAmpHead,
    pedalboard: PedalboardChain,
    cab_convolver: StereoPartitionedCabConvolver,
    cab_ir_report: CabIrBridgeReport,
    lock_free: AmpPedalboardLockFreeBridge,
    scratch_l_f64: Vec<f64>,
    scratch_r_f64: Vec<f64>,
    scratch_l_f32: Vec<f32>,
    scratch_r_f32: Vec<f32>,
    cab_in_l: Vec<f64>,
    cab_in_r: Vec<f64>,
    cab_out_l: Vec<f64>,
    cab_out_r: Vec<f64>,
}

impl AmpPedalboardStudioBridge {
    /// 基于给定轨道、采样率与初始 `AmpRigState` 构建完整桥接器。
    pub fn new(
        track_id: TrackId,
        sample_rate_hz: u32,
        initial_rig: AmpRigState,
        theme: ThemeKind,
    ) -> Result<Self, AmpPedalboardBridgeError> {
        if !(8_000..=192_000).contains(&sample_rate_hz) {
            return Err(AmpPedalboardBridgeError::InvalidSampleRate(sample_rate_hz));
        }

        let sr_f64 = f64::from(sample_rate_hz);
        let dsp_amp_cfg = core_amp_head_to_dsp_config(&initial_rig.amp_head);
        let amp_head = WhiteBoxAmpHead::new(dsp_amp_cfg, sr_f64)?;
        let mut pedalboard = PedalboardChain::new(sr_f64)?;
        sync_pedalboard_dsp_from_core(&initial_rig, &mut pedalboard)?;

        let mut cab_convolver = StereoPartitionedCabConvolver::new(MAX_PARTITIONS)?;
        let cab_ir_report = apply_procedural_ir_to_convolver(
            &initial_rig.cab_rig,
            sample_rate_hz,
            &mut cab_convolver,
            false,
        )?;

        let mut ui_state = AmpPedalboardStudioState::new_full_load_sample(theme);
        sync_ui_from_core_rig(&initial_rig, &mut ui_state);

        let lock_free = AmpPedalboardLockFreeBridge::new();
        let generation = lock_free.publish_rig(&initial_rig);
        lock_free.mark_applied(generation);

        Ok(Self {
            track_id,
            sample_rate_hz,
            rig: initial_rig,
            history: AmpPedalboardHistory::new(128),
            ui_state,
            amp_head,
            pedalboard,
            cab_convolver,
            cab_ir_report,
            lock_free,
            scratch_l_f64: Vec::new(),
            scratch_r_f64: Vec::new(),
            scratch_l_f32: Vec::new(),
            scratch_r_f32: Vec::new(),
            cab_in_l: Vec::new(),
            cab_in_r: Vec::new(),
            cab_out_l: Vec::new(),
            cab_out_r: Vec::new(),
        })
    }

    /// 从工程持久化状态加载轨道对应的 `AmpRigState` 并初始化桥接器。
    pub fn from_project(
        project: &Project,
        track_id: TrackId,
        sample_rate_hz: u32,
        theme: ThemeKind,
    ) -> Result<Self, AmpPedalboardBridgeError> {
        let project_state = load_project_amp_pedalboard(project)?;
        let rig = project_state.rig_or_default(track_id);
        Self::new(track_id, sample_rate_hz, rig, theme)
    }

    pub const fn track_id(&self) -> TrackId {
        self.track_id
    }

    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn rig(&self) -> &AmpRigState {
        &self.rig
    }

    pub fn ui_state(&self) -> &AmpPedalboardStudioState {
        &self.ui_state
    }

    pub fn amp_head(&self) -> &WhiteBoxAmpHead {
        &self.amp_head
    }

    pub fn pedalboard(&self) -> &PedalboardChain {
        &self.pedalboard
    }

    pub fn cab_ir_report(&self) -> &CabIrBridgeReport {
        &self.cab_ir_report
    }

    pub fn lock_free(&self) -> &AmpPedalboardLockFreeBridge {
        &self.lock_free
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// 返回当前箱体 64 点对数频响曲线（dB），供 UI 频响图绘制使用。
    pub fn cab_freq_response_db(&self) -> [f32; FREQ_RESPONSE_POINTS] {
        let mut out = [0.0_f32; FREQ_RESPONSE_POINTS];
        for (dst, pt) in out
            .iter_mut()
            .zip(self.cab_ir_report.freq_response_64.iter())
        {
            *dst = pt.magnitude_db.clamp(-24.0, 12.0) as f32;
        }
        out
    }

    /// 应用一条 Core 命令到工程、同步 UI 与 DSP，并推入 Undo 历史。
    pub fn apply_core_command(
        &mut self,
        project: &mut Project,
        command: &AmpPedalboardCommand,
    ) -> Result<(), AmpPedalboardBridgeError> {
        let prev_rig = self.rig.clone();
        self.history.apply(project, command)?;
        self.sync_from_project_after_mutation(project, &prev_rig)
    }

    /// 将 UI 交互事件转换为 Core 命令执行，并同步更新 UI 视图态与 DSP 引擎。
    pub fn apply_ui_action(
        &mut self,
        project: &mut Project,
        action: AmpStudioAction,
    ) -> Result<usize, AmpPedalboardBridgeError> {
        let commands =
            translate_ui_action_to_commands(self.track_id, &self.rig, &self.ui_state, &action);
        let _ = self.ui_state.apply_action(action);
        if commands.is_empty() {
            return Ok(0);
        }
        let prev_rig = self.rig.clone();
        for cmd in &commands {
            self.history.apply(project, cmd)?;
        }
        self.sync_from_project_after_mutation(project, &prev_rig)?;
        Ok(commands.len())
    }

    /// 撤销最近一步 Core 命令，并同步回滚 UI 与 DSP。
    pub fn undo(&mut self, project: &mut Project) -> Result<bool, AmpPedalboardBridgeError> {
        let prev_rig = self.rig.clone();
        let undone = self.history.undo(project)?;
        if undone.is_none() {
            return Ok(false);
        }
        self.sync_from_project_after_mutation(project, &prev_rig)?;
        Ok(true)
    }

    /// 重做最近一步撤销的 Core 命令，并同步恢复 UI 与 DSP。
    pub fn redo(&mut self, project: &mut Project) -> Result<bool, AmpPedalboardBridgeError> {
        let prev_rig = self.rig.clone();
        let redone = self.history.redo(project)?;
        if redone.is_none() {
            return Ok(false);
        }
        self.sync_from_project_after_mutation(project, &prev_rig)?;
        Ok(true)
    }

    /// 加载内置中文工厂预设并热同步整条音箱/箱体/踏板链。
    pub fn load_factory_preset(
        &mut self,
        project: &mut Project,
        preset_id: &str,
    ) -> Result<(), AmpPedalboardBridgeError> {
        self.apply_core_command(
            project,
            &AmpPedalboardCommand::LoadFactoryPreset {
                track_id: self.track_id,
                preset_id: preset_id.to_string(),
            },
        )
    }

    /// 切换回程序化双麦合成箱体 IR（64 采样点等功率交叉淡化热切换）。
    pub fn switch_to_procedural_cab_ir(
        &mut self,
        project: &mut Project,
        cab_model: CoreCabModel,
        dual_mic: CoreDualMicSpec,
    ) -> Result<CabIrBridgeReport, AmpPedalboardBridgeError> {
        let cab_rig = CabRigSpec {
            bypassed: self.rig.cab_rig.bypassed,
            cab_model,
            dual_mic,
            ir_source: CabIrSource::Procedural,
        };
        self.apply_core_command(
            project,
            &AmpPedalboardCommand::UpdateCabRig {
                track_id: self.track_id,
                cab_rig,
            },
        )?;
        Ok(self.cab_ir_report.clone())
    }

    /// 从内存 WAV 字节流加载自定义箱体 IR，并热切换到立体声分区卷积器。
    pub fn load_custom_wav_ir_bytes(
        &mut self,
        project: &mut Project,
        asset_path: &str,
        display_name: &str,
        wav_bytes: &[u8],
        trim_leading_silence: bool,
        normalize_rms: bool,
    ) -> Result<CabIrBridgeReport, AmpPedalboardBridgeError> {
        let trimmed_path = asset_path.trim();
        let trimmed_name = display_name.trim();
        if trimmed_path.is_empty() || trimmed_name.is_empty() {
            return Err(AmpPedalboardBridgeError::EmptyCustomIrMetadata);
        }

        let mut cfg = WavIrLoadConfig::new(self.sample_rate_hz);
        cfg.trim_leading_silence = trim_leading_silence;
        cfg.normalize_rms_energy = normalize_rms;

        let loaded = load_user_wav_ir_bytes(wav_bytes, &cfg)?;
        let report = self.stage_loaded_wav_ir_and_commit(
            project,
            trimmed_path,
            trimmed_name,
            wav_bytes.len() as u64,
            trim_leading_silence,
            normalize_rms,
            &loaded,
        )?;
        Ok(report)
    }

    /// 从本地 WAV 文件路径加载自定义箱体 IR，并热切换到立体声分区卷积器。
    pub fn load_custom_wav_ir_path(
        &mut self,
        project: &mut Project,
        path: &Path,
        display_name: &str,
        trim_leading_silence: bool,
        normalize_rms: bool,
    ) -> Result<CabIrBridgeReport, AmpPedalboardBridgeError> {
        let asset_path = path.to_string_lossy();
        let trimmed_name = display_name.trim();
        if asset_path.trim().is_empty() || trimmed_name.is_empty() {
            return Err(AmpPedalboardBridgeError::EmptyCustomIrMetadata);
        }

        let mut cfg = WavIrLoadConfig::new(self.sample_rate_hz);
        cfg.trim_leading_silence = trim_leading_silence;
        cfg.normalize_rms_energy = normalize_rms;

        let loaded = load_user_wav_ir(path, &cfg)?;
        let file_size_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(1).max(1);
        let report = self.stage_loaded_wav_ir_and_commit(
            project,
            asset_path.as_ref(),
            trimmed_name,
            file_size_bytes,
            trim_leading_silence,
            normalize_rms,
            &loaded,
        )?;
        Ok(report)
    }

    #[allow(clippy::too_many_arguments)]
    fn stage_loaded_wav_ir_and_commit(
        &mut self,
        project: &mut Project,
        asset_path: &str,
        display_name: &str,
        file_size_bytes: u64,
        trim_leading_silence: bool,
        normalize_rms: bool,
        loaded: &unbound_daw_dsp::cab_convolver::LoadedWavIr,
    ) -> Result<CabIrBridgeReport, AmpPedalboardBridgeError> {
        let left_spec =
            PartitionedIrSpectrum::from_mono_ir(&loaded.left, self.sample_rate_hz, MAX_PARTITIONS)?;
        let active_partitions = left_spec.active_partitions();

        let duration_ms = ((loaded.left.len() as f64) / f64::from(self.sample_rate_hz)) * 1_000.0;
        let ir_ref = CustomIrSourceRef {
            asset_path: asset_path.to_string(),
            display_name: display_name.to_string(),
            sha256_hex: None,
            file_size_bytes,
            sample_rate_hz: loaded.original_sample_rate_hz,
            channels: loaded.original_channels,
            duration_ms,
            trim_leading_silence,
            normalize_rms,
        };
        let mut cab_rig = self.rig.cab_rig.clone();
        cab_rig.ir_source = CabIrSource::CustomWav(ir_ref);

        // 先验证并持久化到 Core；Core 校验通过后再提交卷积器热切换，保证出错时不破坏当前激活 IR。
        self.history.apply(
            project,
            &AmpPedalboardCommand::UpdateCabRig {
                track_id: self.track_id,
                cab_rig,
            },
        )?;

        if let Some(right_samples) = loaded.right.as_deref() {
            let right_spec = PartitionedIrSpectrum::from_mono_ir(
                right_samples,
                self.sample_rate_hz,
                MAX_PARTITIONS,
            )?;
            self.cab_convolver
                .stage_stereo_spectrum_hot_swap(&left_spec, &right_spec)?;
        } else {
            self.cab_convolver
                .stage_mono_spectrum_hot_swap(&left_spec)?;
        }

        let project_state = load_project_amp_pedalboard(project)?;
        self.rig = project_state.rig_or_default(self.track_id);
        sync_ui_from_core_rig(&self.rig, &mut self.ui_state);
        self.ui_state.status_notice = format!("已载入自定义脉冲响应：{display_name}");

        let report = CabIrBridgeReport {
            mode: CabIrSwitchMode::CustomWav,
            display_name: display_name.to_string(),
            sample_rate_hz: self.sample_rate_hz,
            active_partitions,
            hot_swapped: true,
            freq_response_64: loaded.freq_response_64,
        };
        self.cab_ir_report = report.clone();
        let generation = self.lock_free.publish_rig(&self.rig);
        self.lock_free.mark_applied(generation);
        Ok(report)
    }

    fn sync_from_project_after_mutation(
        &mut self,
        project: &Project,
        prev_rig: &AmpRigState,
    ) -> Result<(), AmpPedalboardBridgeError> {
        let project_state = load_project_amp_pedalboard(project)?;
        let next_rig = project_state.rig_or_default(self.track_id);

        if next_rig.amp_head != prev_rig.amp_head {
            let dsp_amp_cfg = core_amp_head_to_dsp_config(&next_rig.amp_head);
            self.amp_head.set_config(dsp_amp_cfg)?;
        }

        if next_rig.pedalboard != prev_rig.pedalboard {
            sync_pedalboard_dsp_from_core(&next_rig, &mut self.pedalboard)?;
        }

        let cab_ir_changed = next_rig.cab_rig.cab_model != prev_rig.cab_rig.cab_model
            || next_rig.cab_rig.dual_mic != prev_rig.cab_rig.dual_mic
            || next_rig.cab_rig.ir_source != prev_rig.cab_rig.ir_source;
        if cab_ir_changed && matches!(next_rig.cab_rig.ir_source, CabIrSource::Procedural) {
            self.cab_ir_report = apply_procedural_ir_to_convolver(
                &next_rig.cab_rig,
                self.sample_rate_hz,
                &mut self.cab_convolver,
                true,
            )?;
        }

        self.rig = next_rig;
        sync_ui_from_core_rig(&self.rig, &mut self.ui_state);
        let generation = self.lock_free.publish_rig(&self.rig);
        self.lock_free.mark_applied(generation);
        Ok(())
    }

    /// 端到端立体声处理管线：
    /// `PreAmp 单块链 -> 电子管箱头（可旁通） -> PostAmpLoop 单块链 -> 零延迟分区卷积箱体（可旁通） -> 干湿比与输出增益`。
    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), AmpPedalboardBridgeError> {
        let frames = in_l.len();
        if in_r.len() != frames || out_l.len() != frames || out_r.len() != frames {
            return Err(AmpPedalboardBridgeError::AudioBufferLengthMismatch {
                in_l: in_l.len(),
                in_r: in_r.len(),
                out_l: out_l.len(),
                out_r: out_r.len(),
            });
        }
        if frames == 0 {
            return Ok(());
        }

        if !self.rig.enabled {
            out_l.copy_from_slice(in_l);
            out_r.copy_from_slice(in_r);
            self.publish_block_telemetry(out_l, out_r);
            return Ok(());
        }

        self.ensure_scratch_capacity(frames);

        // 1. 输入转为 f64 并经过前级单块链（PreAmp）
        for i in 0..frames {
            self.scratch_l_f64[i] = sanitize_f32_to_f64(in_l[i]);
            self.scratch_r_f64[i] = sanitize_f32_to_f64(in_r[i]);
        }
        self.pedalboard.process_pre_amp_block(
            &self.scratch_l_f64[..frames],
            &self.scratch_r_f64[..frames],
            &mut self.cab_in_l[..frames],
            &mut self.cab_in_r[..frames],
        )?;

        // 2. 电子管箱头（若未旁通）
        if self.rig.amp_head.bypassed {
            self.scratch_l_f64[..frames].copy_from_slice(&self.cab_in_l[..frames]);
            self.scratch_r_f64[..frames].copy_from_slice(&self.cab_in_r[..frames]);
        } else {
            for i in 0..frames {
                self.scratch_l_f32[i] = self.cab_in_l[i] as f32;
                self.scratch_r_f32[i] = self.cab_in_r[i] as f32;
            }
            self.amp_head.process_block(
                &self.scratch_l_f32[..frames],
                &self.scratch_r_f32[..frames],
                out_l,
                out_r,
            )?;
            for i in 0..frames {
                self.scratch_l_f64[i] = sanitize_f32_to_f64(out_l[i]);
                self.scratch_r_f64[i] = sanitize_f32_to_f64(out_r[i]);
            }
        }

        // 3. 后级效果回路单块链（PostAmpLoop）
        self.pedalboard.process_post_amp_block(
            &self.scratch_l_f64[..frames],
            &self.scratch_r_f64[..frames],
            &mut self.cab_in_l[..frames],
            &mut self.cab_in_r[..frames],
        )?;

        // 4. 零延迟分区卷积箱体（按 CAB_BLOCK_SIZE=128 对齐填充处理）
        if self.rig.cab_rig.bypassed {
            self.cab_out_l[..frames].copy_from_slice(&self.cab_in_l[..frames]);
            self.cab_out_r[..frames].copy_from_slice(&self.cab_in_r[..frames]);
        } else {
            let padded = frames.div_ceil(CAB_BLOCK_SIZE) * CAB_BLOCK_SIZE;
            for i in frames..padded {
                self.cab_in_l[i] = 0.0;
                self.cab_in_r[i] = 0.0;
            }
            self.cab_convolver.process_stereo_block(
                &self.cab_in_l[..padded],
                &self.cab_in_r[..padded],
                &mut self.cab_out_l[..padded],
                &mut self.cab_out_r[..padded],
            )?;
        }

        // 5. 干湿混合 + 输出增益
        let wet_mix = sanitize_norm_f64(self.rig.dry_wet_mix, 1.0);
        let dry_mix = 1.0 - wet_mix;
        let out_gain = db_to_linear(if self.rig.output_gain_db.is_finite() {
            self.rig.output_gain_db.clamp(-24.0, 24.0)
        } else {
            0.0
        });
        for i in 0..frames {
            let dry_l = sanitize_f32_to_f64(in_l[i]);
            let dry_r = sanitize_f32_to_f64(in_r[i]);
            let mixed_l = (dry_l * dry_mix + self.cab_out_l[i] * wet_mix) * out_gain;
            let mixed_r = (dry_r * dry_mix + self.cab_out_r[i] * wet_mix) * out_gain;
            out_l[i] = if mixed_l.is_finite() {
                mixed_l as f32
            } else {
                0.0
            };
            out_r[i] = if mixed_r.is_finite() {
                mixed_r as f32
            } else {
                0.0
            };
        }

        self.publish_block_telemetry(out_l, out_r);
        Ok(())
    }

    /// 重置 DSP 内部状态（滤波器/延迟线/卷积 FDL）。
    pub fn reset_dsp(&mut self) {
        self.amp_head.reset();
        self.pedalboard.reset();
        self.cab_convolver.reset();
    }

    fn ensure_scratch_capacity(&mut self, frames: usize) {
        let padded = frames.div_ceil(CAB_BLOCK_SIZE) * CAB_BLOCK_SIZE;
        if self.scratch_l_f64.len() < frames {
            self.scratch_l_f64.resize(frames, 0.0);
            self.scratch_r_f64.resize(frames, 0.0);
            self.scratch_l_f32.resize(frames, 0.0);
            self.scratch_r_f32.resize(frames, 0.0);
        }
        if self.cab_in_l.len() < padded {
            self.cab_in_l.resize(padded, 0.0);
            self.cab_in_r.resize(padded, 0.0);
            self.cab_out_l.resize(padded, 0.0);
            self.cab_out_r.resize(padded, 0.0);
        }
    }

    fn publish_block_telemetry(&mut self, out_l: &[f32], out_r: &[f32]) {
        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        for &s in out_l {
            let a = s.abs();
            if a.is_finite() && a > peak_l {
                peak_l = a;
            }
        }
        for &s in out_r {
            let a = s.abs();
            if a.is_finite() && a > peak_r {
                peak_r = a;
            }
        }
        let sag_voltage = self.amp_head.sag_rail_voltage() as f32;
        self.lock_free
            .publish_telemetry(sag_voltage, peak_l, peak_r);
    }
}

#[inline]
fn sanitize_f32_to_f64(sample: f32) -> f64 {
    if sample.is_finite() {
        f64::from(sample)
    } else {
        0.0
    }
}

fn sync_pedalboard_dsp_from_core(
    rig: &AmpRigState,
    chain: &mut PedalboardChain,
) -> Result<(), PedalboardError> {
    let mut rebuilt = PedalboardChain::new(chain.sample_rate_hz())?;
    for (idx, slot) in rig.pedalboard.slots.iter().enumerate() {
        let cfg = core_pedal_slot_to_dsp_config(slot);
        let zone = core_pedal_zone_to_dsp(slot.zone);
        rebuilt.insert_pedal(idx, zone, cfg)?;
        rebuilt.set_slot_bypass(idx, slot.bypassed)?;
    }
    *chain = rebuilt;
    Ok(())
}

fn apply_procedural_ir_to_convolver(
    cab_rig: &CabRigSpec,
    sample_rate_hz: u32,
    convolver: &mut StereoPartitionedCabConvolver,
    hot_swap: bool,
) -> Result<CabIrBridgeReport, CabConvolverError> {
    let dsp_spec = core_dual_mic_to_dsp_spec(cab_rig.cab_model, &cab_rig.dual_mic);
    let procedural = synthesize_dual_mic_cab_ir(&dsp_spec, sample_rate_hz)?;
    let spectrum = PartitionedIrSpectrum::from_mono_ir(
        &procedural.ir_samples,
        sample_rate_hz,
        MAX_PARTITIONS,
    )?;
    if hot_swap {
        convolver.stage_mono_spectrum_hot_swap(&spectrum)?;
    } else {
        convolver.load_mono_spectrum_immediate(&spectrum)?;
    }
    Ok(CabIrBridgeReport {
        mode: CabIrSwitchMode::Procedural,
        display_name: cab_rig.cab_model.display_name_zh().to_string(),
        sample_rate_hz,
        active_partitions: spectrum.active_partitions(),
        hot_swapped: hot_swap,
        freq_response_64: procedural.freq_response_64,
    })
}

/// 便捷工具：构造单块槽位 ID（用于测试与外部桥接）。
pub const fn pedal_slot_id(raw: u64) -> PedalSlotId {
    PedalSlotId::new(raw)
}

// ============================================================================
// 单元测试（>= 8 个，全部返回 Result<(), String>，严格 0 unwrap / 0 expect / 0 panic!）
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::amp_pedalboard::{
        NoiseGateSpec, build_factory_amp_presets, validate_amp_rig,
    };
    use unbound_daw_core::freeze::TrackFreezeState;
    use unbound_daw_core::id::PatchNodeId;
    use unbound_daw_core::midi_record::TrackRecordArm;
    use unbound_daw_core::model::{BusTarget, GainDb, Pan, Track};
    use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
    use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

    fn make_test_project() -> Result<(Project, TrackId), String> {
        let bpm = BpmMilli::new(120_000).map_err(|e| format!("bpm error: {e}"))?;
        let ts = TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| format!("ts error: {e}"))?;
        let timebase = Timebase::new(bpm, ts);
        let proj_name = NonEmptyString::new("音箱单块桥接测试工程")
            .map_err(|e| format!("project name error: {e}"))?;
        let mut project = Project::new(proj_name, timebase);

        let track_id = project
            .id_allocator
            .allocate_track()
            .map_err(|e| format!("allocate track: {e}"))?;
        let node_id: PatchNodeId = project
            .id_allocator
            .allocate_patch_node()
            .map_err(|e| format!("allocate node: {e}"))?;
        let kind = NodeKindId::new("audio.pass").map_err(|e| format!("node kind: {e}"))?;
        let output_node = PatchNode {
            id: node_id,
            kind,
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };
        let track_name =
            NonEmptyString::new("电吉他主轨").map_err(|e| format!("track name: {e}"))?;
        let track = Track {
            id: track_id,
            name: track_name,
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).map_err(|e| format!("gain: {e}"))?,
            pan: Pan::new(0.0).map_err(|e| format!("pan: {e}"))?,
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: PatchGraph::new(output_node),
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);
        Ok((project, track_id))
    }

    fn build_synthetic_wav_ir_bytes(
        sample_rate: u32,
        channels: u16,
        frames: usize,
    ) -> Result<Vec<u8>, String> {
        let bits_per_sample: u16 = 16;
        let bytes_per_sample: u32 = u32::from(bits_per_sample / 8);
        let block_align: u16 = channels * (bits_per_sample / 8);
        let byte_rate: u32 = sample_rate * u32::from(block_align);
        let data_bytes: u32 = (frames as u32) * u32::from(channels) * bytes_per_sample;
        let riff_size: u32 = 36 + data_bytes;

        let mut buf = Vec::with_capacity((44 + data_bytes) as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&riff_size.to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&16_u32.to_le_bytes()); // PCM fmt chunk size
        buf.extend_from_slice(&1_u16.to_le_bytes()); // PCM format = 1
        buf.extend_from_slice(&channels.to_le_bytes());
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&byte_rate.to_le_bytes());
        buf.extend_from_slice(&block_align.to_le_bytes());
        buf.extend_from_slice(&bits_per_sample.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());

        for i in 0..frames {
            let decay = (-(i as f32) / 96.0).exp();
            let left = if i == 0 {
                0.85_f32
            } else {
                0.45 * decay * ((i as f32) * 0.21).sin()
            };
            let left_i16 = (left.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
            buf.extend_from_slice(&left_i16.to_le_bytes());
            if channels == 2 {
                let right = if i == 1 {
                    0.78_f32
                } else {
                    0.40 * decay * ((i as f32) * 0.17).cos()
                };
                let right_i16 = (right.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
                buf.extend_from_slice(&right_i16.to_le_bytes());
            }
        }
        Ok(buf)
    }

    fn make_guitar_test_signal(frames: usize, sr: f32) -> (Vec<f32>, Vec<f32>) {
        let mut l = vec![0.0_f32; frames];
        let mut r = vec![0.0_f32; frames];
        for i in 0..frames {
            let t = (i as f32) / sr;
            let s = 0.28 * (2.0 * std::f32::consts::PI * 220.0 * t).sin()
                + 0.14 * (2.0 * std::f32::consts::PI * 440.0 * t).sin();
            l[i] = s;
            r[i] = s * 0.96;
        }
        (l, r)
    }

    #[test]
    fn test_amp_head_parameter_mapping_and_range_clamping() -> Result<(), String> {
        let head = CoreAmpHeadSpec {
            topology: CoreAmpTopology::ModernLead,
            oversampling: CoreOversamplingFactor::X8,
            bypassed: false,
            bright_cap: true,
            input_gain: 0.88,
            tight_hpf_hz: 25.0, // Core 允许 20..250，DSP 限制 60..180
            bass: 0.52,
            mid: 0.61,
            treble: 0.73,
            presence: 0.68,
            depth: 0.57,
            sag: 0.35,
            master_volume_db: -46.0, // Core 允许 -48..12，DSP 限制 -36..12
            noise_gate: NoiseGateSpec {
                enabled: true,
                threshold_db: -12.0, // Core 允许 -90..-10，DSP 限制 -90..-20
                release_ms: 60.0,
            },
        };
        let dsp = core_amp_head_to_dsp_config(&head);
        dsp.validate()
            .map_err(|e| format!("dsp config should be valid after clamping: {e}"))?;
        if dsp.topology != DspAmpTopology::ModernLead {
            return Err("expected ModernLead topology".to_string());
        }
        if dsp.oversampling != DspOversamplingRate::X8 {
            return Err("expected X8 oversampling".to_string());
        }
        if (dsp.master_volume_db - DSP_MIN_MASTER_VOLUME_DB).abs() > 1e-9 {
            return Err(format!(
                "expected clamped master_volume_db, got {}",
                dsp.master_volume_db
            ));
        }
        if (dsp.tight_hpf_hz - DSP_MIN_TIGHT_HPF_HZ).abs() > 1e-9 {
            return Err(format!(
                "expected clamped tight_hpf_hz, got {}",
                dsp.tight_hpf_hz
            ));
        }
        if (dsp.noise_gate_threshold_db - DSP_MAX_NOISE_GATE_THRESHOLD_DB).abs() > 1e-9 {
            return Err(format!(
                "expected clamped gate threshold, got {}",
                dsp.noise_gate_threshold_db
            ));
        }

        // Master dB ↔ UI norm 往返精度检查
        let norm = master_db_to_ui_norm(-18.0);
        let restored = ui_norm_to_master_db(norm);
        if (restored - (-18.0)).abs() > 1e-3 {
            return Err(format!("master dB roundtrip drifted: {restored}"));
        }
        Ok(())
    }

    #[test]
    fn test_all_eight_pedal_kinds_parameter_mapping_to_dsp() -> Result<(), String> {
        let kinds = [
            CorePedalKind::Overdrive,
            CorePedalKind::Fuzz,
            CorePedalKind::Chorus,
            CorePedalKind::Phaser,
            CorePedalKind::Flanger,
            CorePedalKind::SpringReverb,
            CorePedalKind::Tremolo,
            CorePedalKind::AutoWah,
        ];
        let mut chain = PedalboardChain::new(48_000.0).map_err(|e| format!("chain init: {e}"))?;
        for (idx, kind) in kinds.iter().enumerate() {
            let slot = CorePedalSlotSpec::with_defaults(
                pedal_slot_id((idx + 1) as u64),
                *kind,
                kind.default_zone(),
            );
            let dsp_cfg = core_pedal_slot_to_dsp_config(&slot);
            dsp_cfg
                .validate()
                .map_err(|e| format!("invalid dsp config for {kind:?}: {e}"))?;
            chain
                .insert_pedal(idx, core_pedal_zone_to_dsp(slot.zone), dsp_cfg)
                .map_err(|e| format!("insert pedal {kind:?}: {e}"))?;
        }
        if chain.active_slot_count() != 8 {
            return Err(format!(
                "expected 8 active pedal slots, got {}",
                chain.active_slot_count()
            ));
        }
        Ok(())
    }

    #[test]
    fn test_ui_action_bypass_toggles_translate_and_apply_to_core_and_dsp() -> Result<(), String> {
        let (mut project, track_id) = make_test_project()?;
        let mut bridge =
            AmpPedalboardStudioBridge::from_project(&project, track_id, 48_000, ThemeKind::Dark)
                .map_err(|e| format!("bridge init: {e}"))?;

        bridge
            .apply_ui_action(
                &mut project,
                AmpStudioAction::AddPedal {
                    kind: UiPedalKind::Overdrive,
                    zone: UiPedalZone::PreAmp,
                },
            )
            .map_err(|e| format!("add pedal: {e}"))?;

        // 切换箱头旁通
        let n_amp = bridge
            .apply_ui_action(&mut project, AmpStudioAction::ToggleAmpBypass)
            .map_err(|e| format!("toggle amp bypass: {e}"))?;
        if n_amp != 1 || !bridge.rig().amp_head.bypassed || !bridge.ui_state().amp_bypassed {
            return Err("amp bypass toggle failed to sync core & ui".to_string());
        }
        if !bridge.lock_free().is_amp_bypassed() {
            return Err("lock-free bridge did not record amp bypass".to_string());
        }

        // 切换第 0 个单块旁通
        let n_pedal = bridge
            .apply_ui_action(&mut project, AmpStudioAction::TogglePedalBypass(0))
            .map_err(|e| format!("toggle pedal bypass: {e}"))?;
        if n_pedal != 1 {
            return Err(format!(
                "expected 1 command for pedal bypass, got {n_pedal}"
            ));
        }
        let dsp_slot = bridge
            .pedalboard()
            .slot(0)
            .map_err(|e| format!("read slot 0: {e}"))?
            .ok_or_else(|| "slot 0 missing in dsp chain".to_string())?;
        if !dsp_slot.is_bypassed() || bridge.lock_free().active_pedal_count() != 0 {
            return Err("pedal bypass failed to sync to dsp & lock-free bridge".to_string());
        }
        Ok(())
    }

    #[test]
    fn test_pedal_reorder_and_drag_commit_command_conversion_and_zone_sync() -> Result<(), String> {
        let (mut project, track_id) = make_test_project()?;
        let mut bridge =
            AmpPedalboardStudioBridge::from_project(&project, track_id, 48_000, ThemeKind::Dark)
                .map_err(|e| format!("bridge init: {e}"))?;

        bridge
            .apply_ui_action(
                &mut project,
                AmpStudioAction::AddPedal {
                    kind: UiPedalKind::Overdrive,
                    zone: UiPedalZone::PreAmp,
                },
            )
            .map_err(|e| format!("add overdrive: {e}"))?;
        bridge
            .apply_ui_action(
                &mut project,
                AmpStudioAction::AddPedal {
                    kind: UiPedalKind::Fuzz,
                    zone: UiPedalZone::PreAmp,
                },
            )
            .map_err(|e| format!("add fuzz: {e}"))?;
        bridge
            .apply_ui_action(
                &mut project,
                AmpStudioAction::AddPedal {
                    kind: UiPedalKind::SpringReverb,
                    zone: UiPedalZone::PostAmpLoop,
                },
            )
            .map_err(|e| format!("add reverb: {e}"))?;

        // 将 PreAmp 槽 0 (Overdrive) 拖拽到 PostAmpLoop 槽 2 (SpringReverb) 的位置
        bridge
            .apply_ui_action(&mut project, AmpStudioAction::BeginPedalDrag(0))
            .map_err(|e| format!("begin drag: {e}"))?;
        bridge
            .apply_ui_action(&mut project, AmpStudioAction::UpdatePedalDragTarget(3))
            .map_err(|e| format!("update drag target: {e}"))?;
        let emitted = bridge
            .apply_ui_action(&mut project, AmpStudioAction::CommitPedalDrag)
            .map_err(|e| format!("commit drag: {e}"))?;
        if emitted != 2 {
            return Err(format!(
                "expected 2 commands (MovePedalZone + ReorderPedal), got {emitted}"
            ));
        }

        let slots = &bridge.rig().pedalboard.slots;
        if slots.len() != 3 {
            return Err(format!("expected 3 slots, got {}", slots.len()));
        }
        if slots[0].kind != CorePedalKind::Fuzz
            || slots[1].kind != CorePedalKind::SpringReverb
            || slots[2].kind != CorePedalKind::Overdrive
        {
            return Err(format!("unexpected pedal order after drag: {slots:?}"));
        }
        if slots[2].zone != CorePedalZone::PostAmpLoop {
            return Err("moved pedal did not adopt target PostAmpLoop zone".to_string());
        }
        let dsp_slot2 = bridge
            .pedalboard()
            .slot(2)
            .map_err(|e| format!("dsp slot 2: {e}"))?
            .ok_or_else(|| "dsp slot 2 missing".to_string())?;
        if dsp_slot2.zone() != DspPedalZone::PostAmpLoop {
            return Err("dsp slot 2 zone mismatch".to_string());
        }
        Ok(())
    }

    #[test]
    fn test_procedural_cab_ir_switch_and_hot_swap_processing() -> Result<(), String> {
        let (mut project, track_id) = make_test_project()?;
        let mut bridge =
            AmpPedalboardStudioBridge::from_project(&project, track_id, 48_000, ThemeKind::Dark)
                .map_err(|e| format!("bridge init: {e}"))?;

        let initial_curve = bridge.cab_freq_response_db();
        let mut dual = bridge.rig().cab_rig.dual_mic.clone();
        dual.mic_a.model = CoreMicModel::Ribbon121;
        dual.mic_b.model = CoreMicModel::BassDynamic52;
        dual.blend = 0.65;

        let report = bridge
            .switch_to_procedural_cab_ir(&mut project, CoreCabModel::Bass8x10, dual)
            .map_err(|e| format!("switch procedural ir: {e}"))?;
        if report.mode != CabIrSwitchMode::Procedural || !report.hot_swapped {
            return Err(format!("unexpected procedural ir report: {report:?}"));
        }
        if report.active_partitions == 0 {
            return Err("procedural ir active_partitions should be > 0".to_string());
        }
        let updated_curve = bridge.cab_freq_response_db();
        let diff_sum: f32 = initial_curve
            .iter()
            .zip(updated_curve.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        if diff_sum < 1.0 {
            return Err(format!(
                "expected frequency response change after cab switch, diff={diff_sum}"
            ));
        }

        // 热切换后立即跑一帧音频，确保无 NaN/Inf 且有正常能量输出
        let (in_l, in_r) = make_guitar_test_signal(256, 48_000.0);
        let mut out_l = vec![0.0_f32; 256];
        let mut out_r = vec![0.0_f32; 256];
        bridge
            .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .map_err(|e| format!("process after hot swap: {e}"))?;
        if !out_l.iter().all(|s| s.is_finite()) || !out_r.iter().all(|s| s.is_finite()) {
            return Err("non-finite output after procedural IR hot swap".to_string());
        }
        Ok(())
    }

    #[test]
    fn test_custom_wav_ir_hot_swap_and_restore_to_procedural() -> Result<(), String> {
        let (mut project, track_id) = make_test_project()?;
        let mut bridge =
            AmpPedalboardStudioBridge::from_project(&project, track_id, 48_000, ThemeKind::Dark)
                .map_err(|e| format!("bridge init: {e}"))?;

        let wav_bytes = build_synthetic_wav_ir_bytes(48_000, 2, 1024)?;
        let report = bridge
            .load_custom_wav_ir_bytes(
                &mut project,
                "assets/ir/custom_4x12_stereo.wav",
                "自定义四十二立体声脉冲",
                &wav_bytes,
                true,
                true,
            )
            .map_err(|e| format!("load custom wav ir: {e}"))?;

        if report.mode != CabIrSwitchMode::CustomWav || !report.hot_swapped {
            return Err(format!(
                "expected CustomWav hot swap report, got {report:?}"
            ));
        }
        if bridge.lock_free().cab_ir_mode() != CabIrSwitchMode::CustomWav {
            return Err("lock-free bridge mode did not switch to CustomWav".to_string());
        }
        if bridge.ui_state().custom_impulse_name.as_deref() != Some("自定义四十二立体声脉冲")
        {
            return Err("ui state did not reflect custom IR name".to_string());
        }

        // 通过 UI Action 清除自定义 IR，回退至程序化双麦合成
        bridge
            .apply_ui_action(&mut project, AmpStudioAction::ClearCustomImpulse)
            .map_err(|e| format!("clear custom ir: {e}"))?;
        if bridge.cab_ir_report().mode != CabIrSwitchMode::Procedural {
            return Err("expected Procedural mode after ClearCustomImpulse".to_string());
        }
        if bridge.ui_state().custom_impulse_name.is_some() {
            return Err("expected custom_impulse_name to be None after clear".to_string());
        }
        Ok(())
    }

    #[test]
    fn test_undo_redo_synchronizes_core_ui_and_dsp_chain() -> Result<(), String> {
        let (mut project, track_id) = make_test_project()?;
        let mut bridge =
            AmpPedalboardStudioBridge::from_project(&project, track_id, 48_000, ThemeKind::Dark)
                .map_err(|e| format!("bridge init: {e}"))?;

        bridge
            .apply_ui_action(
                &mut project,
                AmpStudioAction::SelectTopology(AmpTopologyKind::ModernLead),
            )
            .map_err(|e| format!("select topology: {e}"))?;
        bridge
            .apply_ui_action(
                &mut project,
                AmpStudioAction::SetAmpKnob {
                    kind: AmpKnobKind::Gain,
                    value: 0.91,
                },
            )
            .map_err(|e| format!("set gain: {e}"))?;

        if !bridge.can_undo() {
            return Err("expected can_undo() == true".to_string());
        }
        let did_undo = bridge
            .undo(&mut project)
            .map_err(|e| format!("undo gain: {e}"))?;
        if !did_undo {
            return Err("undo should return true".to_string());
        }
        if (bridge.amp_head().config().gain - 0.91).abs() < 0.01 {
            return Err("dsp gain was not rolled back by undo".to_string());
        }

        let did_redo = bridge
            .redo(&mut project)
            .map_err(|e| format!("redo gain: {e}"))?;
        if !did_redo || !bridge.can_undo() {
            return Err("redo failed".to_string());
        }
        if (bridge.amp_head().config().gain - 0.91).abs() > 1e-4 {
            return Err(format!(
                "dsp gain not restored on redo: {}",
                bridge.amp_head().config().gain
            ));
        }
        Ok(())
    }

    #[test]
    fn test_factory_preset_loading_and_full_stereo_chain_audio_rendering() -> Result<(), String> {
        let (mut project, track_id) = make_test_project()?;
        let mut bridge =
            AmpPedalboardStudioBridge::from_project(&project, track_id, 48_000, ThemeKind::Dark)
                .map_err(|e| format!("bridge init: {e}"))?;

        let presets = build_factory_amp_presets();
        let target_preset = presets
            .iter()
            .find(|p| p.id == "modern_tight_lead")
            .ok_or_else(|| "missing modern_tight_lead preset".to_string())?;
        validate_amp_rig(&target_preset.rig).map_err(|e| format!("preset invalid: {e}"))?;

        bridge
            .load_factory_preset(&mut project, &target_preset.id)
            .map_err(|e| format!("load preset: {e}"))?;
        if bridge.rig().amp_head.topology != CoreAmpTopology::ModernLead {
            return Err("preset topology mismatch".to_string());
        }
        if bridge.pedalboard().active_slot_count() != target_preset.rig.pedalboard.len() {
            return Err("dsp pedalboard slot count mismatch after preset load".to_string());
        }

        let (in_l, in_r) = make_guitar_test_signal(512, 48_000.0);
        let mut out_l = vec![0.0_f32; 512];
        let mut out_r = vec![0.0_f32; 512];
        bridge
            .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .map_err(|e| format!("process preset audio: {e}"))?;

        let rms_l = (out_l.iter().map(|s| s * s).sum::<f32>() / 512.0).sqrt();
        if !rms_l.is_finite() || rms_l < 1e-4 {
            return Err(format!(
                "expected audible non-zero stereo output, rms_l={rms_l}"
            ));
        }
        Ok(())
    }

    #[test]
    fn test_lock_free_bridge_atomic_publish_and_telemetry_roundtrip() -> Result<(), String> {
        let (mut project, track_id) = make_test_project()?;
        let mut bridge =
            AmpPedalboardStudioBridge::from_project(&project, track_id, 48_000, ThemeKind::Light)
                .map_err(|e| format!("bridge init: {e}"))?;

        let gen_before = bridge.lock_free().param_generation();
        bridge
            .apply_ui_action(&mut project, AmpStudioAction::ToggleBrightSwitch)
            .map_err(|e| format!("toggle bright: {e}"))?;
        let gen_after = bridge.lock_free().param_generation();
        if gen_after <= gen_before || bridge.lock_free().applied_generation() != gen_after {
            return Err("lock-free generation did not advance cleanly".to_string());
        }

        let (in_l, in_r) = make_guitar_test_signal(128, 48_000.0);
        let mut out_l = vec![0.0_f32; 128];
        let mut out_r = vec![0.0_f32; 128];
        bridge
            .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .map_err(|e| format!("process telemetry block: {e}"))?;

        let tel = bridge.lock_free().read_telemetry();
        if tel.generation == 0 || !tel.sag_rail_voltage.is_finite() || tel.output_peak_l <= 0.0 {
            return Err(format!("unexpected telemetry snapshot: {tel:?}"));
        }
        Ok(())
    }

    #[test]
    fn test_invalid_custom_wav_ir_rejected_without_corrupting_active_cab() -> Result<(), String> {
        let (mut project, track_id) = make_test_project()?;
        let mut bridge =
            AmpPedalboardStudioBridge::from_project(&project, track_id, 48_000, ThemeKind::Dark)
                .map_err(|e| format!("bridge init: {e}"))?;

        let before_report = bridge.cab_ir_report().clone();
        let bad_wav = b"NOT_A_VALID_WAV_HEADER";
        let res = bridge.load_custom_wav_ir_bytes(
            &mut project,
            "broken.wav",
            "损坏脉冲",
            bad_wav,
            false,
            true,
        );
        if res.is_ok() {
            return Err("expected malformed wav IR to be rejected".to_string());
        }
        if bridge.cab_ir_report() != &before_report {
            return Err("active cab IR report mutated after failed custom WAV load".to_string());
        }
        if bridge.rig().cab_rig.ir_source != CabIrSource::Procedural {
            return Err("core cab ir_source corrupted after failed custom WAV load".to_string());
        }
        Ok(())
    }

    #[test]
    fn test_rig_disabled_and_cab_bypass_pass_dry_signal_cleanly() -> Result<(), String> {
        let (mut project, track_id) = make_test_project()?;
        let mut bridge =
            AmpPedalboardStudioBridge::from_project(&project, track_id, 48_000, ThemeKind::Dark)
                .map_err(|e| format!("bridge init: {e}"))?;

        bridge
            .apply_core_command(
                &mut project,
                &AmpPedalboardCommand::SetRigEnabled {
                    track_id,
                    enabled: false,
                },
            )
            .map_err(|e| format!("disable rig: {e}"))?;

        let (in_l, in_r) = make_guitar_test_signal(192, 48_000.0);
        let mut out_l = vec![0.0_f32; 192];
        let mut out_r = vec![0.0_f32; 192];
        bridge
            .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .map_err(|e| format!("process disabled rig: {e}"))?;
        if out_l != in_l || out_r != in_r {
            return Err("disabled rig should pass dry signal bit-identically".to_string());
        }

        // 重新启用 Rig，同时旁通 Amp 与 Cab，验证 100% 干通
        bridge
            .apply_core_command(
                &mut project,
                &AmpPedalboardCommand::SetRigEnabled {
                    track_id,
                    enabled: true,
                },
            )
            .map_err(|e| format!("enable rig: {e}"))?;
        bridge
            .apply_core_command(
                &mut project,
                &AmpPedalboardCommand::SetAmpHeadBypass {
                    track_id,
                    bypassed: true,
                },
            )
            .map_err(|e| format!("bypass amp: {e}"))?;
        bridge
            .apply_core_command(
                &mut project,
                &AmpPedalboardCommand::SetCabBypass {
                    track_id,
                    bypassed: true,
                },
            )
            .map_err(|e| format!("bypass cab: {e}"))?;
        bridge
            .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .map_err(|e| format!("process bypassed amp+cab: {e}"))?;
        let max_err = out_l
            .iter()
            .zip(in_l.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        if max_err > 1e-6 {
            return Err(format!(
                "expected unity pass when amp+cab bypassed, max_err={max_err}"
            ));
        }
        Ok(())
    }
}
