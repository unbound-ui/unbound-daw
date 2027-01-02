use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const EPS: f64 = 1e-12;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MIN_CROSSOVER_HZ: f64 = 60.0;
const MAX_CROSSOVER_HZ: f64 = 18_000.0;
const MIN_BANDS: usize = 2;
const MAX_BANDS: usize = 6;
const MAX_ALLPASS_STAGES: usize = 12;
const MAX_VELVET_TAPS: usize = 64;
const MAX_DELAY_MS: f64 = 120.0;
const MAX_ELEVATION_DEG: f64 = 90.0;
const MIN_ELEVATION_DEG: f64 = 0.0;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const PRIME_BASE_DELAYS: [usize; 12] = [17, 29, 43, 61, 79, 101, 127, 157, 191, 229, 269, 313];
const VELVET_PRIME_STEPS: [usize; 8] = [11, 19, 31, 47, 71, 97, 131, 173];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ErrorSeverity {
    Warning,
    Recoverable,
    Fatal,
}

impl ErrorSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Warning => "警告",
            Self::Recoverable => "可恢复错误",
            Self::Fatal => "致命错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpmixError {
    InvalidSampleRate {
        rate: u32,
    },
    InvalidBandCount {
        count: usize,
    },
    NonMonotonicCrossover {
        index: usize,
        prev_hz: f64,
        curr_hz: f64,
    },
    CrossoverOutOfRange {
        hz: f64,
        nyquist_hz: f64,
    },
    InvalidAllPassStageCount {
        count: usize,
    },
    InvalidAllPassCoeff {
        stage: usize,
        coeff: f64,
    },
    InvalidVelvetTapCount {
        count: usize,
    },
    InvalidDelaySpread {
        delay_ms: f64,
    },
    InvalidElevationAngle {
        angle_deg: f64,
    },
    InvalidAzimuthAngle {
        angle_deg: f64,
    },
    InvalidEnergyBudget {
        total_ratio: f64,
    },
    InvalidHeadroomCeiling {
        ceiling_db: f64,
    },
    InvalidCoherenceThreshold {
        value: f64,
    },
    InvalidGainDb {
        gain_db: f64,
    },
    EmptyInputBlock,
    SpeakerNotFound {
        id: String,
    },
    DuplicateSpeakerId {
        id: String,
    },
    AsymmetricLayout {
        detail: String,
    },
    NonFiniteSignal {
        frame_index: usize,
    },
    DelayLineOverflow {
        requested: usize,
        capacity: usize,
    },
    EnergyConservationViolation {
        input_energy: f64,
        output_energy: f64,
    },
    CorrelationExceeded {
        pair: String,
        corr: f64,
        limit: f64,
    },
    InvalidSmoothingCoeff {
        coeff: f64,
    },
    InvalidBlockSize {
        frames: usize,
    },
}

impl UpmixError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => "E1001",
            Self::InvalidBandCount { .. } => "E1002",
            Self::NonMonotonicCrossover { .. } => "E1003",
            Self::CrossoverOutOfRange { .. } => "E1004",
            Self::InvalidAllPassStageCount { .. } => "E1005",
            Self::InvalidAllPassCoeff { .. } => "E1006",
            Self::InvalidVelvetTapCount { .. } => "E1007",
            Self::InvalidDelaySpread { .. } => "E1008",
            Self::InvalidElevationAngle { .. } => "E1009",
            Self::InvalidAzimuthAngle { .. } => "E1010",
            Self::InvalidEnergyBudget { .. } => "E1011",
            Self::InvalidHeadroomCeiling { .. } => "E1012",
            Self::InvalidCoherenceThreshold { .. } => "E1013",
            Self::InvalidGainDb { .. } => "E1014",
            Self::EmptyInputBlock => "E1015",
            Self::SpeakerNotFound { .. } => "E1016",
            Self::DuplicateSpeakerId { .. } => "E1017",
            Self::AsymmetricLayout { .. } => "E1018",
            Self::NonFiniteSignal { .. } => "E1019",
            Self::DelayLineOverflow { .. } => "E1020",
            Self::EnergyConservationViolation { .. } => "E1021",
            Self::CorrelationExceeded { .. } => "E1022",
            Self::InvalidSmoothingCoeff { .. } => "E1023",
            Self::InvalidBlockSize { .. } => "E1024",
        }
    }

    pub fn severity(&self) -> ErrorSeverity {
        match self {
            Self::CorrelationExceeded { .. } => ErrorSeverity::Warning,
            Self::NonFiniteSignal { .. }
            | Self::EnergyConservationViolation { .. }
            | Self::EmptyInputBlock => ErrorSeverity::Recoverable,
            _ => ErrorSeverity::Fatal,
        }
    }

    pub fn is_recoverable(&self) -> bool {
        !matches!(self.severity(), ErrorSeverity::Fatal)
    }
}

impl fmt::Display for UpmixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate } => {
                write!(f, "采样率无效：{} Hz，允许范围为 8000 至 384000 Hz", rate)
            }
            Self::InvalidBandCount { count } => {
                write!(f, "分频段数量无效：{}，允许范围为 2 至 6 段", count)
            }
            Self::NonMonotonicCrossover {
                index,
                prev_hz,
                curr_hz,
            } => write!(
                f,
                "第 {} 处分频点未严格递增：前值为 {:.2} Hz，当前值为 {:.2} Hz",
                index, prev_hz, curr_hz
            ),
            Self::CrossoverOutOfRange { hz, nyquist_hz } => write!(
                f,
                "分频点 {:.2} Hz 超出有效范围（60 Hz 至奈奎斯特上限 {:.2} Hz）",
                hz, nyquist_hz
            ),
            Self::InvalidAllPassStageCount { count } => {
                write!(f, "全通去相关级数无效：{}，允许范围为 1 至 12 级", count)
            }
            Self::InvalidAllPassCoeff { stage, coeff } => write!(
                f,
                "第 {} 级全通系数无效：{:.4}，必须位于 (-0.98, 0.98) 稳定区间内",
                stage, coeff
            ),
            Self::InvalidVelvetTapCount { count } => {
                write!(f, "天鹅绒噪声抽头数无效：{}，允许范围为 4 至 64 个", count)
            }
            Self::InvalidDelaySpread { delay_ms } => write!(
                f,
                "去相关延迟扩展无效：{:.3} ms，允许范围为 0.0 至 120.0 ms",
                delay_ms
            ),
            Self::InvalidElevationAngle { angle_deg } => write!(
                f,
                "垂直仰角无效：{:.2} 度，允许范围为 0.0 至 90.0 度",
                angle_deg
            ),
            Self::InvalidAzimuthAngle { angle_deg } => {
                write!(f, "水平方位角无效：{:.2} 度，必须为有限数值", angle_deg)
            }
            Self::InvalidEnergyBudget { total_ratio } => write!(
                f,
                "垂直能量分配预算无效：总占比为 {:.4}，必须位于 (0.0, 1.0] 区间内",
                total_ratio
            ),
            Self::InvalidHeadroomCeiling { ceiling_db } => write!(
                f,
                "峰值净空上限无效：{:.2} dBFS，允许范围为 -24.0 至 0.0 dBFS",
                ceiling_db
            ),
            Self::InvalidCoherenceThreshold { value } => {
                write!(f, "相干度门限无效：{:.4}，允许范围为 -1.0 至 1.0", value)
            }
            Self::InvalidGainDb { gain_db } => write!(
                f,
                "增益参数无效：{:.2} dB，允许范围为 -96.0 至 +24.0 dB",
                gain_db
            ),
            Self::EmptyInputBlock => write!(f, "输入音频采样块为空，无法执行上混处理"),
            Self::SpeakerNotFound { id } => write!(f, "未找到指定天空声道扬声器标识：{}", id),
            Self::DuplicateSpeakerId { id } => write!(f, "天空声道扬声器标识重复：{}", id),
            Self::AsymmetricLayout { detail } => write!(f, "声道布局不对称：{}", detail),
            Self::NonFiniteSignal { frame_index } => {
                write!(f, "第 {} 帧检测到非有限浮点采样值", frame_index)
            }
            Self::DelayLineOverflow {
                requested,
                capacity,
            } => write!(
                f,
                "延迟线索引越界：请求偏移 {} 超过缓冲区容量 {}",
                requested, capacity
            ),
            Self::EnergyConservationViolation {
                input_energy,
                output_energy,
            } => write!(
                f,
                "能量守恒校验失败：输入能量 {:.6} 与输出能量 {:.6} 偏差超出容差",
                input_energy, output_energy
            ),
            Self::CorrelationExceeded { pair, corr, limit } => write!(
                f,
                "声道对 {} 互相关系数 {:.4} 超过上限 {:.4}",
                pair, corr, limit
            ),
            Self::InvalidSmoothingCoeff { coeff } => {
                write!(f, "平滑系数无效：{:.6}，必须位于 [0.0, 1.0) 区间内", coeff)
            }
            Self::InvalidBlockSize { frames } => {
                write!(f, "处理块长度无效：{} 帧，允许范围为 1 至 65536 帧", frames)
            }
        }
    }
}

impl std::error::Error for UpmixError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VerticalLayer {
    EarLevel,
    HeightFront,
    HeightMiddle,
    HeightRear,
    TopCenter,
}

impl VerticalLayer {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EarLevel => "听觉平面层",
            Self::HeightFront => "前天空层",
            Self::HeightMiddle => "中天空层",
            Self::HeightRear => "后天空层",
            Self::TopCenter => "正顶层",
        }
    }

    pub fn nominal_elevation_deg(self) -> f64 {
        match self {
            Self::EarLevel => 0.0,
            Self::HeightFront => 45.0,
            Self::HeightMiddle => 55.0,
            Self::HeightRear => 45.0,
            Self::TopCenter => 90.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeightLayout {
    Atmos512,
    Atmos514,
    Atmos714,
    Atmos916,
    Auro3d91,
    Auro3d101,
}

impl HeightLayout {
    pub fn name(self) -> &'static str {
        match self {
            Self::Atmos512 => "5.1.2",
            Self::Atmos514 => "5.1.4",
            Self::Atmos714 => "7.1.4",
            Self::Atmos916 => "9.1.6",
            Self::Auro3d91 => "Auro-3D 9.1",
            Self::Auro3d101 => "Auro-3D 10.1",
        }
    }

    pub fn height_channel_count(self) -> usize {
        match self {
            Self::Atmos512 => 2,
            Self::Atmos514 => 4,
            Self::Atmos714 => 4,
            Self::Atmos916 => 6,
            Self::Auro3d91 => 4,
            Self::Auro3d101 => 5,
        }
    }

    pub fn bed_channel_count(self) -> usize {
        match self {
            Self::Atmos512 | Self::Atmos514 => 5,
            Self::Atmos714 => 7,
            Self::Atmos916 => 9,
            Self::Auro3d91 | Self::Auro3d101 => 5,
        }
    }

    pub fn has_top_center(self) -> bool {
        matches!(self, Self::Auro3d101)
    }

    pub fn all_layouts() -> [HeightLayout; 6] {
        [
            Self::Atmos512,
            Self::Atmos514,
            Self::Atmos714,
            Self::Atmos916,
            Self::Auro3d91,
            Self::Auro3d101,
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerCoord {
    pub id: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub layer: VerticalLayer,
    pub is_height: bool,
    pub mirror_id: Option<String>,
}

impl SpeakerCoord {
    pub fn unit_vector(&self) -> (f64, f64, f64) {
        let az = deg_to_rad(self.azimuth_deg);
        let el = deg_to_rad(self.elevation_deg);
        let cos_el = el.cos();
        (cos_el * az.sin(), cos_el * az.cos(), el.sin())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMapSpec {
    pub layout: HeightLayout,
    pub speakers: Vec<SpeakerCoord>,
}

impl ChannelMapSpec {
    pub fn height_speakers(&self) -> Vec<&SpeakerCoord> {
        self.speakers.iter().filter(|s| s.is_height).collect()
    }

    pub fn bed_speakers(&self) -> Vec<&SpeakerCoord> {
        self.speakers.iter().filter(|s| !s.is_height).collect()
    }

    pub fn find_speaker(&self, id: &str) -> Result<&SpeakerCoord, UpmixError> {
        match self.speakers.iter().find(|s| s.id == id) {
            Some(coord) => Ok(coord),
            None => Err(UpmixError::SpeakerNotFound { id: id.to_string() }),
        }
    }

    pub fn height_ids(&self) -> BTreeSet<String> {
        self.speakers
            .iter()
            .filter(|s| s.is_height)
            .map(|s| s.id.clone())
            .collect()
    }
}

pub fn compute_layout_coords(layout: HeightLayout) -> ChannelMapSpec {
    let mut speakers = Vec::new();
    speakers.push(SpeakerCoord {
        id: "L".to_string(),
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        layer: VerticalLayer::EarLevel,
        is_height: false,
        mirror_id: Some("R".to_string()),
    });
    speakers.push(SpeakerCoord {
        id: "R".to_string(),
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        layer: VerticalLayer::EarLevel,
        is_height: false,
        mirror_id: Some("L".to_string()),
    });
    speakers.push(SpeakerCoord {
        id: "C".to_string(),
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        layer: VerticalLayer::EarLevel,
        is_height: false,
        mirror_id: None,
    });
    speakers.push(SpeakerCoord {
        id: "Ls".to_string(),
        azimuth_deg: -110.0,
        elevation_deg: 0.0,
        layer: VerticalLayer::EarLevel,
        is_height: false,
        mirror_id: Some("Rs".to_string()),
    });
    speakers.push(SpeakerCoord {
        id: "Rs".to_string(),
        azimuth_deg: 110.0,
        elevation_deg: 0.0,
        layer: VerticalLayer::EarLevel,
        is_height: false,
        mirror_id: Some("Ls".to_string()),
    });

    if matches!(layout, HeightLayout::Atmos714 | HeightLayout::Atmos916) {
        speakers.push(SpeakerCoord {
            id: "Lrs".to_string(),
            azimuth_deg: -145.0,
            elevation_deg: 0.0,
            layer: VerticalLayer::EarLevel,
            is_height: false,
            mirror_id: Some("Rrs".to_string()),
        });
        speakers.push(SpeakerCoord {
            id: "Rrs".to_string(),
            azimuth_deg: 145.0,
            elevation_deg: 0.0,
            layer: VerticalLayer::EarLevel,
            is_height: false,
            mirror_id: Some("Lrs".to_string()),
        });
    }

    if matches!(layout, HeightLayout::Atmos916) {
        speakers.push(SpeakerCoord {
            id: "Lw".to_string(),
            azimuth_deg: -60.0,
            elevation_deg: 0.0,
            layer: VerticalLayer::EarLevel,
            is_height: false,
            mirror_id: Some("Rw".to_string()),
        });
        speakers.push(SpeakerCoord {
            id: "Rw".to_string(),
            azimuth_deg: 60.0,
            elevation_deg: 0.0,
            layer: VerticalLayer::EarLevel,
            is_height: false,
            mirror_id: Some("Lw".to_string()),
        });
    }

    match layout {
        HeightLayout::Atmos512 => {
            speakers.push(SpeakerCoord {
                id: "Tml".to_string(),
                azimuth_deg: -90.0,
                elevation_deg: 55.0,
                layer: VerticalLayer::HeightMiddle,
                is_height: true,
                mirror_id: Some("Tmr".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Tmr".to_string(),
                azimuth_deg: 90.0,
                elevation_deg: 55.0,
                layer: VerticalLayer::HeightMiddle,
                is_height: true,
                mirror_id: Some("Tml".to_string()),
            });
        }
        HeightLayout::Atmos514 | HeightLayout::Atmos714 => {
            speakers.push(SpeakerCoord {
                id: "Tfl".to_string(),
                azimuth_deg: -45.0,
                elevation_deg: 45.0,
                layer: VerticalLayer::HeightFront,
                is_height: true,
                mirror_id: Some("Tfr".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Tfr".to_string(),
                azimuth_deg: 45.0,
                elevation_deg: 45.0,
                layer: VerticalLayer::HeightFront,
                is_height: true,
                mirror_id: Some("Tfl".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Trl".to_string(),
                azimuth_deg: -135.0,
                elevation_deg: 45.0,
                layer: VerticalLayer::HeightRear,
                is_height: true,
                mirror_id: Some("Trr".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Trr".to_string(),
                azimuth_deg: 135.0,
                elevation_deg: 45.0,
                layer: VerticalLayer::HeightRear,
                is_height: true,
                mirror_id: Some("Trl".to_string()),
            });
        }
        HeightLayout::Atmos916 => {
            speakers.push(SpeakerCoord {
                id: "Tfl".to_string(),
                azimuth_deg: -45.0,
                elevation_deg: 45.0,
                layer: VerticalLayer::HeightFront,
                is_height: true,
                mirror_id: Some("Tfr".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Tfr".to_string(),
                azimuth_deg: 45.0,
                elevation_deg: 45.0,
                layer: VerticalLayer::HeightFront,
                is_height: true,
                mirror_id: Some("Tfl".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Tml".to_string(),
                azimuth_deg: -90.0,
                elevation_deg: 55.0,
                layer: VerticalLayer::HeightMiddle,
                is_height: true,
                mirror_id: Some("Tmr".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Tmr".to_string(),
                azimuth_deg: 90.0,
                elevation_deg: 55.0,
                layer: VerticalLayer::HeightMiddle,
                is_height: true,
                mirror_id: Some("Tml".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Trl".to_string(),
                azimuth_deg: -135.0,
                elevation_deg: 45.0,
                layer: VerticalLayer::HeightRear,
                is_height: true,
                mirror_id: Some("Trr".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Trr".to_string(),
                azimuth_deg: 135.0,
                elevation_deg: 45.0,
                layer: VerticalLayer::HeightRear,
                is_height: true,
                mirror_id: Some("Trl".to_string()),
            });
        }
        HeightLayout::Auro3d91 => {
            speakers.push(SpeakerCoord {
                id: "Hl".to_string(),
                azimuth_deg: -30.0,
                elevation_deg: 30.0,
                layer: VerticalLayer::HeightFront,
                is_height: true,
                mirror_id: Some("Hr".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Hr".to_string(),
                azimuth_deg: 30.0,
                elevation_deg: 30.0,
                layer: VerticalLayer::HeightFront,
                is_height: true,
                mirror_id: Some("Hl".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Hls".to_string(),
                azimuth_deg: -110.0,
                elevation_deg: 30.0,
                layer: VerticalLayer::HeightRear,
                is_height: true,
                mirror_id: Some("Hrs".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Hrs".to_string(),
                azimuth_deg: 110.0,
                elevation_deg: 30.0,
                layer: VerticalLayer::HeightRear,
                is_height: true,
                mirror_id: Some("Hls".to_string()),
            });
        }
        HeightLayout::Auro3d101 => {
            speakers.push(SpeakerCoord {
                id: "Hl".to_string(),
                azimuth_deg: -30.0,
                elevation_deg: 30.0,
                layer: VerticalLayer::HeightFront,
                is_height: true,
                mirror_id: Some("Hr".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Hr".to_string(),
                azimuth_deg: 30.0,
                elevation_deg: 30.0,
                layer: VerticalLayer::HeightFront,
                is_height: true,
                mirror_id: Some("Hl".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Hls".to_string(),
                azimuth_deg: -110.0,
                elevation_deg: 30.0,
                layer: VerticalLayer::HeightRear,
                is_height: true,
                mirror_id: Some("Hrs".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Hrs".to_string(),
                azimuth_deg: 110.0,
                elevation_deg: 30.0,
                layer: VerticalLayer::HeightRear,
                is_height: true,
                mirror_id: Some("Hls".to_string()),
            });
            speakers.push(SpeakerCoord {
                id: "Ts".to_string(),
                azimuth_deg: 0.0,
                elevation_deg: 90.0,
                layer: VerticalLayer::TopCenter,
                is_height: true,
                mirror_id: None,
            });
        }
    }

    ChannelMapSpec { layout, speakers }
}

pub fn verify_layout_symmetry(map: &ChannelMapSpec) -> Result<(), UpmixError> {
    let mut seen = BTreeSet::new();
    let mut by_id = BTreeMap::new();
    for s in &map.speakers {
        if !s.elevation_deg.is_finite()
            || s.elevation_deg < MIN_ELEVATION_DEG
            || s.elevation_deg > MAX_ELEVATION_DEG
        {
            return Err(UpmixError::InvalidElevationAngle {
                angle_deg: s.elevation_deg,
            });
        }
        if !s.azimuth_deg.is_finite() {
            return Err(UpmixError::InvalidAzimuthAngle {
                angle_deg: s.azimuth_deg,
            });
        }
        if !seen.insert(s.id.clone()) {
            return Err(UpmixError::DuplicateSpeakerId { id: s.id.clone() });
        }
        by_id.insert(s.id.as_str(), s);
    }

    for s in &map.speakers {
        if let Some(mid) = &s.mirror_id {
            let mirror = match by_id.get(mid.as_str()) {
                Some(m) => *m,
                None => {
                    return Err(UpmixError::AsymmetricLayout {
                        detail: format!("扬声器 {} 的镜像节点 {} 不存在", s.id, mid),
                    });
                }
            };
            if (s.elevation_deg - mirror.elevation_deg).abs() > 0.01 {
                return Err(UpmixError::AsymmetricLayout {
                    detail: format!("扬声器 {} 与 {} 的仰角不对称", s.id, mid),
                });
            }
            let sum_az = wrap_angle_deg(s.azimuth_deg + mirror.azimuth_deg);
            if sum_az.abs() > 0.05 && (sum_az.abs() - 180.0).abs() > 0.05 {
                return Err(UpmixError::AsymmetricLayout {
                    detail: format!("扬声器 {} 与 {} 的水平方位角未镜像对称", s.id, mid),
                });
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UpmixPreset {
    NaturalHall,
    IntimateVocal,
    CinemaWide,
    ElectronicImmersion,
    BroadcastSafe,
}

impl UpmixPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NaturalHall => "自然厅堂氛围",
            Self::IntimateVocal => "贴近人声保护",
            Self::CinemaWide => "影院宽广声场",
            Self::ElectronicImmersion => "电子沉浸包裹",
            Self::BroadcastSafe => "广播单声道兼容",
        }
    }

    pub fn all_presets() -> [UpmixPreset; 5] {
        [
            Self::NaturalHall,
            Self::IntimateVocal,
            Self::CinemaWide,
            Self::ElectronicImmersion,
            Self::BroadcastSafe,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DecorrelatorTopology {
    SchroederAllPass,
    VelvetNoise,
    HybridAllPassVelvet,
}

impl DecorrelatorTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SchroederAllPass => "施罗德全通级联",
            Self::VelvetNoise => "天鹅绒稀疏卷积",
            Self::HybridAllPassVelvet => "全通与天鹅绒混合拓扑",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ElevationCurve {
    Linear,
    ConstantPowerSine,
    SmoothStep,
    ExponentialLift,
}

impl ElevationCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性仰角分配",
            Self::ConstantPowerSine => "等功率正余弦",
            Self::SmoothStep => "平滑阶跃过渡",
            Self::ExponentialLift => "指数高空抬升",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandConfig {
    pub index: usize,
    pub low_hz: f64,
    pub high_hz: f64,
    pub elevation_deg: f64,
    pub height_mix_ratio: f64,
    pub diffuse_weight: f64,
    pub decorrelation_depth: f64,
    pub delay_ms: f64,
    pub gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossoverSpec {
    pub split_hz: Vec<f64>,
    pub slope_db_per_oct: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllPassStageSpec {
    pub delay_samples: usize,
    pub coeff: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelvetTapSpec {
    pub offset_samples: usize,
    pub sign: f64,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DelaySpreadSpec {
    pub base_delay_ms: f64,
    pub front_back_offset_ms: f64,
    pub left_right_skew_ms: f64,
    pub top_center_offset_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoherenceGateSpec {
    pub diffuse_threshold: f64,
    pub transient_suppression: f64,
    pub smoothing_coeff: f64,
    pub protect_center_vocal: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnergyPolicy {
    pub max_height_energy_ratio: f64,
    pub conserve_total_energy: bool,
    pub tolerance_ratio: f64,
    pub max_pair_correlation: f64,
    pub mono_folddown_loss_limit_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadroomSpec {
    pub ceiling_db: f64,
    pub lookahead_ms: f64,
    pub soft_knee_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UpmixSpec {
    pub preset: UpmixPreset,
    pub layout: HeightLayout,
    pub sample_rate: u32,
    pub topology: DecorrelatorTopology,
    pub curve: ElevationCurve,
    pub crossover: CrossoverSpec,
    pub bands: Vec<BandConfig>,
    pub allpass_stages: usize,
    pub velvet_taps: usize,
    pub delay_spread: DelaySpreadSpec,
    pub coherence_gate: CoherenceGateSpec,
    pub energy_policy: EnergyPolicy,
    pub headroom: HeadroomSpec,
    pub block_size: usize,
    pub seed: u64,
}

pub fn build_preset_spec(preset: UpmixPreset, layout: HeightLayout, sample_rate: u32) -> UpmixSpec {
    let (splits, elevs, mixes, diffs, depths, delays, topology, curve, gate, max_ratio, ceiling) =
        match preset {
            UpmixPreset::NaturalHall => (
                vec![220.0, 900.0, 3_600.0],
                [12.0, 34.0, 52.0, 68.0],
                [0.08, 0.24, 0.36, 0.42],
                [0.65, 0.80, 0.90, 0.95],
                [0.35, 0.72, 0.86, 0.92],
                [6.0, 14.0, 20.0, 26.0],
                DecorrelatorTopology::HybridAllPassVelvet,
                ElevationCurve::ConstantPowerSine,
                CoherenceGateSpec {
                    diffuse_threshold: 0.38,
                    transient_suppression: 0.45,
                    smoothing_coeff: 0.92,
                    protect_center_vocal: true,
                },
                0.42,
                -1.0,
            ),
            UpmixPreset::IntimateVocal => (
                vec![260.0, 1_100.0, 4_200.0],
                [8.0, 22.0, 38.0, 62.0],
                [0.05, 0.14, 0.22, 0.36],
                [0.75, 0.88, 0.95, 0.98],
                [0.25, 0.55, 0.72, 0.88],
                [5.0, 11.0, 17.0, 22.0],
                DecorrelatorTopology::SchroederAllPass,
                ElevationCurve::SmoothStep,
                CoherenceGateSpec {
                    diffuse_threshold: 0.26,
                    transient_suppression: 0.65,
                    smoothing_coeff: 0.94,
                    protect_center_vocal: true,
                },
                0.30,
                -1.5,
            ),
            UpmixPreset::CinemaWide => (
                vec![180.0, 750.0, 3_200.0],
                [18.0, 42.0, 60.0, 74.0],
                [0.12, 0.30, 0.44, 0.50],
                [0.60, 0.75, 0.85, 0.92],
                [0.45, 0.80, 0.92, 0.96],
                [8.0, 18.0, 26.0, 34.0],
                DecorrelatorTopology::HybridAllPassVelvet,
                ElevationCurve::ExponentialLift,
                CoherenceGateSpec {
                    diffuse_threshold: 0.48,
                    transient_suppression: 0.35,
                    smoothing_coeff: 0.90,
                    protect_center_vocal: false,
                },
                0.52,
                -1.0,
            ),
            UpmixPreset::ElectronicImmersion => (
                vec![200.0, 850.0, 3_400.0],
                [16.0, 46.0, 64.0, 78.0],
                [0.10, 0.32, 0.48, 0.54],
                [0.55, 0.72, 0.84, 0.90],
                [0.50, 0.84, 0.94, 0.98],
                [7.0, 16.0, 24.0, 32.0],
                DecorrelatorTopology::VelvetNoise,
                ElevationCurve::ConstantPowerSine,
                CoherenceGateSpec {
                    diffuse_threshold: 0.52,
                    transient_suppression: 0.30,
                    smoothing_coeff: 0.88,
                    protect_center_vocal: false,
                },
                0.56,
                -0.8,
            ),
            UpmixPreset::BroadcastSafe => (
                vec![250.0, 1_000.0, 4_000.0],
                [6.0, 20.0, 34.0, 48.0],
                [0.04, 0.12, 0.18, 0.24],
                [0.80, 0.90, 0.96, 0.98],
                [0.20, 0.48, 0.64, 0.78],
                [4.0, 9.0, 14.0, 19.0],
                DecorrelatorTopology::SchroederAllPass,
                ElevationCurve::Linear,
                CoherenceGateSpec {
                    diffuse_threshold: 0.22,
                    transient_suppression: 0.72,
                    smoothing_coeff: 0.95,
                    protect_center_vocal: true,
                },
                0.24,
                -2.0,
            ),
        };

    let mut bounds = Vec::with_capacity(splits.len() + 2);
    bounds.push(20.0);
    for &hz in &splits {
        bounds.push(hz);
    }
    bounds.push((sample_rate as f64 * 0.45).min(20_000.0));

    let mut bands = Vec::with_capacity(4);
    for i in 0..4 {
        bands.push(BandConfig {
            index: i,
            low_hz: bounds[i],
            high_hz: bounds[i + 1],
            elevation_deg: elevs[i],
            height_mix_ratio: mixes[i],
            diffuse_weight: diffs[i],
            decorrelation_depth: depths[i],
            delay_ms: delays[i],
            gain_db: 0.0,
        });
    }

    UpmixSpec {
        preset,
        layout,
        sample_rate,
        topology,
        curve,
        crossover: CrossoverSpec {
            split_hz: splits,
            slope_db_per_oct: 24,
        },
        bands,
        allpass_stages: 6,
        velvet_taps: 24,
        delay_spread: DelaySpreadSpec {
            base_delay_ms: 8.0,
            front_back_offset_ms: 7.5,
            left_right_skew_ms: 2.3,
            top_center_offset_ms: 11.0,
        },
        coherence_gate: gate,
        energy_policy: EnergyPolicy {
            max_height_energy_ratio: max_ratio,
            conserve_total_energy: true,
            tolerance_ratio: 0.02,
            max_pair_correlation: 0.35,
            mono_folddown_loss_limit_db: 3.0,
        },
        headroom: HeadroomSpec {
            ceiling_db: ceiling,
            lookahead_ms: 2.5,
            soft_knee_db: 3.0,
        },
        block_size: 256,
        seed: 0x5105_cafe_babe_0105,
    }
}

pub fn validate_spec(spec: &UpmixSpec) -> Result<(), UpmixError> {
    if spec.sample_rate < MIN_SAMPLE_RATE || spec.sample_rate > MAX_SAMPLE_RATE {
        return Err(UpmixError::InvalidSampleRate {
            rate: spec.sample_rate,
        });
    }
    let band_count = spec.bands.len();
    if !(MIN_BANDS..=MAX_BANDS).contains(&band_count) {
        return Err(UpmixError::InvalidBandCount { count: band_count });
    }
    if spec.crossover.split_hz.len() + 1 != band_count {
        return Err(UpmixError::InvalidBandCount {
            count: spec.crossover.split_hz.len() + 1,
        });
    }
    let max_hz = (spec.sample_rate as f64 * 0.45).min(MAX_CROSSOVER_HZ);
    let mut prev = 0.0;
    for (idx, &hz) in spec.crossover.split_hz.iter().enumerate() {
        if !hz.is_finite() || hz < MIN_CROSSOVER_HZ || hz >= max_hz {
            return Err(UpmixError::CrossoverOutOfRange {
                hz,
                nyquist_hz: max_hz,
            });
        }
        if idx > 0 && hz <= prev {
            return Err(UpmixError::NonMonotonicCrossover {
                index: idx,
                prev_hz: prev,
                curr_hz: hz,
            });
        }
        prev = hz;
    }
    if spec.allpass_stages == 0 || spec.allpass_stages > MAX_ALLPASS_STAGES {
        return Err(UpmixError::InvalidAllPassStageCount {
            count: spec.allpass_stages,
        });
    }
    if spec.velvet_taps < 4 || spec.velvet_taps > MAX_VELVET_TAPS {
        return Err(UpmixError::InvalidVelvetTapCount {
            count: spec.velvet_taps,
        });
    }
    for d in [
        spec.delay_spread.base_delay_ms,
        spec.delay_spread.front_back_offset_ms,
        spec.delay_spread.left_right_skew_ms,
        spec.delay_spread.top_center_offset_ms,
    ] {
        if !d.is_finite() || !(0.0..=MAX_DELAY_MS).contains(&d) {
            return Err(UpmixError::InvalidDelaySpread { delay_ms: d });
        }
    }
    for band in &spec.bands {
        if !band.elevation_deg.is_finite()
            || band.elevation_deg < MIN_ELEVATION_DEG
            || band.elevation_deg > MAX_ELEVATION_DEG
        {
            return Err(UpmixError::InvalidElevationAngle {
                angle_deg: band.elevation_deg,
            });
        }
        if !band.delay_ms.is_finite() || !(0.0..=MAX_DELAY_MS).contains(&band.delay_ms) {
            return Err(UpmixError::InvalidDelaySpread {
                delay_ms: band.delay_ms,
            });
        }
        if !band.gain_db.is_finite() || !(-96.0..=24.0).contains(&band.gain_db) {
            return Err(UpmixError::InvalidGainDb {
                gain_db: band.gain_db,
            });
        }
        if !band.height_mix_ratio.is_finite() || !(0.0..=1.0).contains(&band.height_mix_ratio) {
            return Err(UpmixError::InvalidEnergyBudget {
                total_ratio: band.height_mix_ratio,
            });
        }
    }
    if !spec.coherence_gate.diffuse_threshold.is_finite()
        || !(-1.0..=1.0).contains(&spec.coherence_gate.diffuse_threshold)
    {
        return Err(UpmixError::InvalidCoherenceThreshold {
            value: spec.coherence_gate.diffuse_threshold,
        });
    }
    if !spec.coherence_gate.smoothing_coeff.is_finite()
        || !(0.0..1.0).contains(&spec.coherence_gate.smoothing_coeff)
    {
        return Err(UpmixError::InvalidSmoothingCoeff {
            coeff: spec.coherence_gate.smoothing_coeff,
        });
    }
    if !spec.energy_policy.max_height_energy_ratio.is_finite()
        || spec.energy_policy.max_height_energy_ratio <= 0.0
        || spec.energy_policy.max_height_energy_ratio > 1.0
    {
        return Err(UpmixError::InvalidEnergyBudget {
            total_ratio: spec.energy_policy.max_height_energy_ratio,
        });
    }
    if !spec.headroom.ceiling_db.is_finite() || !(-24.0..=0.0).contains(&spec.headroom.ceiling_db) {
        return Err(UpmixError::InvalidHeadroomCeiling {
            ceiling_db: spec.headroom.ceiling_db,
        });
    }
    if spec.block_size == 0 || spec.block_size > 65_536 {
        return Err(UpmixError::InvalidBlockSize {
            frames: spec.block_size,
        });
    }
    let map = compute_layout_coords(spec.layout);
    verify_layout_symmetry(&map)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoSample {
    pub left: f64,
    pub right: f64,
}

impl StereoSample {
    pub fn zero() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub fn energy(self) -> f64 {
        self.left * self.left + self.right * self.right
    }

    pub fn is_finite(self) -> bool {
        self.left.is_finite() && self.right.is_finite()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StereoBlock {
    pub sample_rate: u32,
    pub frames: Vec<StereoSample>,
}

impl StereoBlock {
    pub fn total_energy(&self) -> f64 {
        self.frames.iter().map(|s| s.energy()).sum()
    }

    pub fn validate(&self) -> Result<(), UpmixError> {
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(UpmixError::InvalidSampleRate {
                rate: self.sample_rate,
            });
        }
        if self.frames.is_empty() {
            return Err(UpmixError::EmptyInputBlock);
        }
        for (idx, frame) in self.frames.iter().enumerate() {
            if !frame.is_finite() {
                return Err(UpmixError::NonFiniteSignal { frame_index: idx });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidSideSample {
    pub mid: f64,
    pub side: f64,
}

pub fn mid_side_decompose(s: StereoSample) -> MidSideSample {
    let inv_sqrt2 = core::f64::consts::FRAC_1_SQRT_2;
    MidSideSample {
        mid: (s.left + s.right) * inv_sqrt2,
        side: (s.left - s.right) * inv_sqrt2,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoherenceMetrics {
    pub correlation: f64,
    pub diffuse_ratio: f64,
    pub mid_energy: f64,
    pub side_energy: f64,
    pub crest_factor: f64,
}

pub fn compute_block_coherence(frames: &[StereoSample]) -> Result<CoherenceMetrics, UpmixError> {
    if frames.is_empty() {
        return Err(UpmixError::EmptyInputBlock);
    }
    let mut sum_ll = 0.0;
    let mut sum_rr = 0.0;
    let mut sum_lr = 0.0;
    let mut sum_m2 = 0.0;
    let mut sum_s2 = 0.0;
    let mut peak = 0.0_f64;
    for (idx, &f) in frames.iter().enumerate() {
        if !f.is_finite() {
            return Err(UpmixError::NonFiniteSignal { frame_index: idx });
        }
        sum_ll += f.left * f.left;
        sum_rr += f.right * f.right;
        sum_lr += f.left * f.right;
        let ms = mid_side_decompose(f);
        sum_m2 += ms.mid * ms.mid;
        sum_s2 += ms.side * ms.side;
        peak = peak.max(f.left.abs()).max(f.right.abs());
    }
    let denom = (sum_ll * sum_rr).sqrt();
    let correlation = if denom > EPS {
        clamp_f64(sum_lr / denom, -1.0, 1.0)
    } else {
        0.0
    };
    let diffuse_ratio = compute_diffuse_ratio(sum_m2, sum_s2, correlation);
    let rms = ((sum_ll + sum_rr) / (2.0 * frames.len() as f64)).sqrt();
    let crest_factor = if rms > EPS { peak / rms } else { 1.0 };
    Ok(CoherenceMetrics {
        correlation,
        diffuse_ratio,
        mid_energy: sum_m2,
        side_energy: sum_s2,
        crest_factor,
    })
}

pub fn compute_diffuse_ratio(mid_energy: f64, side_energy: f64, correlation: f64) -> f64 {
    let total = mid_energy + side_energy;
    if total <= EPS {
        return 0.0;
    }
    let side_share = clamp_f64(side_energy / total, 0.0, 1.0);
    let icc_diffuse = clamp_f64(1.0 - correlation.abs(), 0.0, 1.0);
    clamp_f64(0.6 * side_share + 0.4 * icc_diffuse, 0.0, 1.0)
}

pub fn apply_coherence_gate(
    diffuse_ratio: f64,
    gate: &CoherenceGateSpec,
    crest_factor: f64,
) -> f64 {
    let base = clamp_f64(
        (diffuse_ratio - gate.diffuse_threshold * 0.25)
            / (1.0 - gate.diffuse_threshold * 0.25).max(0.05),
        0.0,
        1.0,
    );
    let transient = transient_suppression_gain(crest_factor, gate.transient_suppression);
    let center_guard = if gate.protect_center_vocal {
        0.88 + 0.12 * diffuse_ratio
    } else {
        1.0
    };
    clamp_f64(base * transient * center_guard, 0.0, 1.0)
}

pub fn transient_suppression_gain(crest_factor: f64, suppression: f64) -> f64 {
    let s = clamp_f64(suppression, 0.0, 1.0);
    let excess = (crest_factor - 3.0).max(0.0);
    clamp_f64(1.0 / (1.0 + excess * s * 0.25), 0.15, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeff {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadState {
    pub z1: f64,
    pub z2: f64,
}

impl BiquadState {
    pub fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    pub fn process(&mut self, coeff: BiquadCoeff, x: f64) -> f64 {
        let y = coeff.b0 * x + self.z1;
        self.z1 = coeff.b1 * x - coeff.a1 * y + self.z2;
        self.z2 = coeff.b2 * x - coeff.a2 * y;
        sanitize_sample(y)
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

pub fn compute_butterworth_lpf(cutoff_hz: f64, sample_rate: u32) -> BiquadCoeff {
    let fs = sample_rate.max(MIN_SAMPLE_RATE) as f64;
    let fc = clamp_f64(cutoff_hz, 20.0, fs * 0.45);
    let w0 = 2.0 * PI * fc / fs;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / core::f64::consts::SQRT_2;
    let a0 = 1.0 + alpha;
    BiquadCoeff {
        b0: ((1.0 - cos_w0) * 0.5) / a0,
        b1: (1.0 - cos_w0) / a0,
        b2: ((1.0 - cos_w0) * 0.5) / a0,
        a1: (-2.0 * cos_w0) / a0,
        a2: (1.0 - alpha) / a0,
    }
}

pub fn compute_butterworth_hpf(cutoff_hz: f64, sample_rate: u32) -> BiquadCoeff {
    let fs = sample_rate.max(MIN_SAMPLE_RATE) as f64;
    let fc = clamp_f64(cutoff_hz, 20.0, fs * 0.45);
    let w0 = 2.0 * PI * fc / fs;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / core::f64::consts::SQRT_2;
    let a0 = 1.0 + alpha;
    BiquadCoeff {
        b0: ((1.0 + cos_w0) * 0.5) / a0,
        b1: (-(1.0 + cos_w0)) / a0,
        b2: ((1.0 + cos_w0) * 0.5) / a0,
        a1: (-2.0 * cos_w0) / a0,
        a2: (1.0 - alpha) / a0,
    }
}

#[derive(Debug, Clone, PartialEq)]
struct CrossoverStage {
    lp_coeff: BiquadCoeff,
    hp_coeff: BiquadCoeff,
    lp_l: [BiquadState; 2],
    lp_r: [BiquadState; 2],
    hp_l: [BiquadState; 2],
    hp_r: [BiquadState; 2],
}

impl CrossoverStage {
    fn new(cutoff_hz: f64, sample_rate: u32) -> Self {
        Self {
            lp_coeff: compute_butterworth_lpf(cutoff_hz, sample_rate),
            hp_coeff: compute_butterworth_hpf(cutoff_hz, sample_rate),
            lp_l: [BiquadState::zero(); 2],
            lp_r: [BiquadState::zero(); 2],
            hp_l: [BiquadState::zero(); 2],
            hp_r: [BiquadState::zero(); 2],
        }
    }

    fn split(&mut self, s: StereoSample) -> (StereoSample, StereoSample) {
        let ll1 = self.lp_l[0].process(self.lp_coeff, s.left);
        let ll2 = self.lp_l[1].process(self.lp_coeff, ll1);
        let lr1 = self.lp_r[0].process(self.lp_coeff, s.right);
        let lr2 = self.lp_r[1].process(self.lp_coeff, lr1);

        let hl1 = self.hp_l[0].process(self.hp_coeff, s.left);
        let hl2 = self.hp_l[1].process(self.hp_coeff, hl1);
        let hr1 = self.hp_r[0].process(self.hp_coeff, s.right);
        let hr2 = self.hp_r[1].process(self.hp_coeff, hr1);

        (
            StereoSample {
                left: ll2,
                right: lr2,
            },
            StereoSample {
                left: hl2,
                right: hr2,
            },
        )
    }

    fn reset(&mut self) {
        for i in 0..2 {
            self.lp_l[i].reset();
            self.lp_r[i].reset();
            self.hp_l[i].reset();
            self.hp_r[i].reset();
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkwitzRileySplitter {
    stages: Vec<CrossoverStage>,
}

impl LinkwitzRileySplitter {
    pub fn new(split_hz: &[f64], sample_rate: u32) -> Self {
        let stages = split_hz
            .iter()
            .map(|&hz| CrossoverStage::new(hz, sample_rate))
            .collect();
        Self { stages }
    }

    pub fn band_count(&self) -> usize {
        self.stages.len() + 1
    }

    pub fn process(&mut self, input: StereoSample) -> Vec<StereoSample> {
        let mut out = Vec::with_capacity(self.stages.len() + 1);
        let mut rem = input;
        for stage in &mut self.stages {
            let (low, high) = stage.split(rem);
            out.push(low);
            rem = high;
        }
        out.push(rem);
        out
    }

    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrimeDelayLine {
    buffer: Vec<f64>,
    write_idx: usize,
}

impl PrimeDelayLine {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(4);
        Self {
            buffer: vec![0.0; cap],
            write_idx: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.buffer.len()
    }

    pub fn read(&self, delay_samples: usize) -> Result<f64, UpmixError> {
        let cap = self.buffer.len();
        if delay_samples >= cap {
            return Err(UpmixError::DelayLineOverflow {
                requested: delay_samples,
                capacity: cap,
            });
        }
        let idx = (self.write_idx + cap - delay_samples) % cap;
        Ok(self.buffer[idx])
    }

    pub fn write(&mut self, sample: f64) {
        self.buffer[self.write_idx] = sanitize_sample(sample);
        self.write_idx = (self.write_idx + 1) % self.buffer.len();
    }

    pub fn push_and_read(&mut self, sample: f64, delay_samples: usize) -> Result<f64, UpmixError> {
        self.write(sample);
        self.read(delay_samples)
    }

    pub fn reset(&mut self) {
        for slot in &mut self.buffer {
            *slot = 0.0;
        }
        self.write_idx = 0;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllPassCell {
    delay: PrimeDelayLine,
    delay_samples: usize,
    coeff: f64,
}

impl AllPassCell {
    pub fn new(stage: usize, delay_samples: usize, coeff: f64) -> Result<Self, UpmixError> {
        if !coeff.is_finite() || coeff <= -0.98 || coeff >= 0.98 {
            return Err(UpmixError::InvalidAllPassCoeff { stage, coeff });
        }
        let d = delay_samples.max(1);
        Ok(Self {
            delay: PrimeDelayLine::new(d + 2),
            delay_samples: d,
            coeff,
        })
    }

    pub fn process(&mut self, x: f64) -> f64 {
        let delayed = match self.delay.read(self.delay_samples) {
            Ok(v) => v,
            Err(_) => 0.0,
        };
        let v = sanitize_sample(x - self.coeff * delayed);
        self.delay.write(v);
        sanitize_sample(delayed + self.coeff * v)
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn reset(&mut self) {
        self.delay.reset();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelvetTapBank {
    delay: PrimeDelayLine,
    taps: Vec<VelvetTapSpec>,
    norm_factor: f64,
}

impl VelvetTapBank {
    pub fn new(tap_count: usize, max_delay_samples: usize, seed: u64) -> Result<Self, UpmixError> {
        if !(4..=MAX_VELVET_TAPS).contains(&tap_count) {
            return Err(UpmixError::InvalidVelvetTapCount { count: tap_count });
        }
        let span = max_delay_samples.max(tap_count * 4);
        let mut state = seed ^ 0x9e37_79b9_7f4a_7c15;
        let stride = (span / tap_count).max(2);
        let mut taps = Vec::with_capacity(tap_count);
        let mut energy_sum = 0.0;
        for i in 0..tap_count {
            state = deterministic_rand_u64(state);
            let jitter = (state as usize) % stride;
            let offset = (i * stride + jitter + 1).min(span - 1);
            let sign = if ((state >> 17) & 1) == 0 { 1.0 } else { -1.0 };
            let decay = 1.0 - (i as f64) / (tap_count as f64 + 1.0) * 0.35;
            let weight = decay.max(0.2);
            energy_sum += weight * weight;
            taps.push(VelvetTapSpec {
                offset_samples: offset,
                sign,
                weight,
            });
        }
        let norm_factor = if energy_sum > EPS {
            1.0 / energy_sum.sqrt()
        } else {
            1.0
        };
        Ok(Self {
            delay: PrimeDelayLine::new(span + 4),
            taps,
            norm_factor,
        })
    }

    pub fn process(&mut self, x: f64) -> f64 {
        self.delay.write(x);
        let mut acc = 0.0;
        for tap in &self.taps {
            if let Ok(v) = self.delay.read(tap.offset_samples) {
                acc += v * tap.sign * tap.weight;
            }
        }
        sanitize_sample(acc * self.norm_factor)
    }

    pub fn tap_count(&self) -> usize {
        self.taps.len()
    }

    pub fn reset(&mut self) {
        self.delay.reset();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecorrelatorChannel {
    pub speaker_id: String,
    topology: DecorrelatorTopology,
    allpass: Vec<AllPassCell>,
    velvet: Option<VelvetTapBank>,
    pre_delay: PrimeDelayLine,
    pre_delay_samples: usize,
    polarity: f64,
}

impl DecorrelatorChannel {
    pub fn process(&mut self, x: f64, depth: f64) -> f64 {
        let d = clamp_f64(depth, 0.0, 1.0);
        let delayed = match self.pre_delay.push_and_read(x, self.pre_delay_samples) {
            Ok(v) => v,
            Err(_) => x,
        };
        let wet = match self.topology {
            DecorrelatorTopology::SchroederAllPass => {
                let mut v = delayed;
                for cell in &mut self.allpass {
                    v = cell.process(v);
                }
                v
            }
            DecorrelatorTopology::VelvetNoise => match &mut self.velvet {
                Some(bank) => bank.process(delayed),
                None => delayed,
            },
            DecorrelatorTopology::HybridAllPassVelvet => {
                let mut v = delayed;
                for cell in &mut self.allpass {
                    v = cell.process(v);
                }
                match &mut self.velvet {
                    Some(bank) => 0.55 * v + 0.45 * bank.process(delayed),
                    None => v,
                }
            }
        };
        let dry_g = (1.0 - d * d * 0.5).max(0.0).sqrt();
        let wet_g = d;
        sanitize_sample((dry_g * delayed + wet_g * wet) * self.polarity)
    }

    pub fn group_delay_samples(&self) -> usize {
        let ap_sum: usize = self.allpass.iter().map(|c| c.delay_samples()).sum();
        self.pre_delay_samples + ap_sum / 2
    }

    pub fn reset(&mut self) {
        for cell in &mut self.allpass {
            cell.reset();
        }
        if let Some(bank) = &mut self.velvet {
            bank.reset();
        }
        self.pre_delay.reset();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecorrelatorBank {
    pub channels: BTreeMap<String, DecorrelatorChannel>,
    pub sample_rate: u32,
}

impl DecorrelatorBank {
    pub fn process_for(&mut self, speaker_id: &str, x: f64, depth: f64) -> Result<f64, UpmixError> {
        match self.channels.get_mut(speaker_id) {
            Some(ch) => Ok(ch.process(x, depth)),
            None => Err(UpmixError::SpeakerNotFound {
                id: speaker_id.to_string(),
            }),
        }
    }

    pub fn reset(&mut self) {
        for ch in self.channels.values_mut() {
            ch.reset();
        }
    }

    pub fn group_delay_ms(&self, speaker_id: &str) -> Result<f64, UpmixError> {
        match self.channels.get(speaker_id) {
            Some(ch) => Ok((ch.group_delay_samples() as f64) * 1000.0 / self.sample_rate as f64),
            None => Err(UpmixError::SpeakerNotFound {
                id: speaker_id.to_string(),
            }),
        }
    }
}

pub fn build_decorrelator_bank(spec: &UpmixSpec) -> Result<DecorrelatorBank, UpmixError> {
    validate_spec(spec)?;
    let map = compute_layout_coords(spec.layout);
    let height_speakers = map.height_speakers();
    let mut channels = BTreeMap::new();
    let fs = spec.sample_rate as f64;
    let scale = (fs / 48_000.0).max(0.25);

    for (idx, speaker) in height_speakers.iter().enumerate() {
        let mut ap_cells = Vec::with_capacity(spec.allpass_stages);
        for st in 0..spec.allpass_stages {
            let prime = PRIME_BASE_DELAYS[(st + idx * 2) % PRIME_BASE_DELAYS.len()];
            let step = VELVET_PRIME_STEPS[idx % VELVET_PRIME_STEPS.len()];
            let delay_s = ((prime + step) as f64 * scale).round().max(3.0) as usize;
            let sign = if (st + idx) % 2 == 0 { 1.0 } else { -1.0 };
            let mag = 0.42 + (st as f64) * 0.045;
            let coeff = sign * mag.min(0.82);
            ap_cells.push(AllPassCell::new(st, delay_s, coeff)?);
        }

        let velvet = match spec.topology {
            DecorrelatorTopology::SchroederAllPass => None,
            DecorrelatorTopology::VelvetNoise | DecorrelatorTopology::HybridAllPassVelvet => {
                let max_tap_span = ((24.0 + idx as f64 * 4.5) * fs * 0.001).round() as usize;
                let seed = fnv1a_mix_u64(spec.seed ^ ((idx as u64 + 1) * 0x517c_c1b7), idx as u64);
                Some(VelvetTapBank::new(spec.velvet_taps, max_tap_span, seed)?)
            }
        };

        let mut extra_ms = spec.delay_spread.base_delay_ms;
        match speaker.layer {
            VerticalLayer::HeightRear => extra_ms += spec.delay_spread.front_back_offset_ms,
            VerticalLayer::TopCenter => extra_ms += spec.delay_spread.top_center_offset_ms,
            VerticalLayer::HeightMiddle => extra_ms += spec.delay_spread.front_back_offset_ms * 0.5,
            _ => {}
        }
        if speaker.azimuth_deg > 0.0 {
            extra_ms += spec.delay_spread.left_right_skew_ms;
        }
        let pre_samples = (extra_ms * fs * 0.001).round() as usize;
        let polarity = if idx % 2 == 0 { 1.0 } else { -1.0 };

        channels.insert(
            speaker.id.clone(),
            DecorrelatorChannel {
                speaker_id: speaker.id.clone(),
                topology: spec.topology,
                allpass: ap_cells,
                velvet,
                pre_delay: PrimeDelayLine::new(pre_samples + 8),
                pre_delay_samples: pre_samples,
                polarity,
            },
        );
    }

    Ok(DecorrelatorBank {
        channels,
        sample_rate: spec.sample_rate,
    })
}

pub fn measure_interchannel_correlation(a: &[f64], b: &[f64]) -> Result<f64, UpmixError> {
    if a.is_empty() || b.is_empty() {
        return Err(UpmixError::EmptyInputBlock);
    }
    let n = a.len().min(b.len());
    let mut sum_aa = 0.0;
    let mut sum_bb = 0.0;
    let mut sum_ab = 0.0;
    for i in 0..n {
        if !a[i].is_finite() || !b[i].is_finite() {
            return Err(UpmixError::NonFiniteSignal { frame_index: i });
        }
        sum_aa += a[i] * a[i];
        sum_bb += b[i] * b[i];
        sum_ab += a[i] * b[i];
    }
    let denom = (sum_aa * sum_bb).sqrt();
    if denom <= EPS {
        return Ok(0.0);
    }
    Ok(clamp_f64(sum_ab / denom, -1.0, 1.0))
}

pub fn measure_pair_correlation_matrix(
    signals: &BTreeMap<String, Vec<f64>>,
) -> Result<BTreeMap<String, f64>, UpmixError> {
    let keys: Vec<&String> = signals.keys().collect();
    let mut matrix = BTreeMap::new();
    for i in 0..keys.len() {
        for j in (i + 1)..keys.len() {
            let pair_name = format!("{}:{}", keys[i], keys[j]);
            let corr = measure_interchannel_correlation(&signals[keys[i]], &signals[keys[j]])?;
            matrix.insert(pair_name, corr);
        }
    }
    Ok(matrix)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElevationPanWeights {
    pub bed_gain: f64,
    pub height_gain: f64,
    pub normalized_elevation: f64,
}

pub fn compute_elevation_weights(
    elevation_deg: f64,
    curve: ElevationCurve,
) -> Result<ElevationPanWeights, UpmixError> {
    if !elevation_deg.is_finite()
        || !(MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&elevation_deg)
    {
        return Err(UpmixError::InvalidElevationAngle {
            angle_deg: elevation_deg,
        });
    }
    let t = clamp_f64(elevation_deg / 90.0, 0.0, 1.0);
    let curved = match curve {
        ElevationCurve::Linear => t,
        ElevationCurve::ConstantPowerSine => (t * PI * 0.5).sin(),
        ElevationCurve::SmoothStep => t * t * (3.0 - 2.0 * t),
        ElevationCurve::ExponentialLift => t.powf(1.45),
    };
    let h_energy = clamp_f64(curved * curved, 0.0, 1.0);
    let b_energy = clamp_f64(1.0 - h_energy, 0.0, 1.0);
    Ok(ElevationPanWeights {
        bed_gain: b_energy.sqrt(),
        height_gain: h_energy.sqrt(),
        normalized_elevation: t,
    })
}

pub fn compute_constant_power_weights(mix_ratio: f64) -> (f64, f64) {
    let r = clamp_f64(mix_ratio, 0.0, 1.0);
    let theta = r * PI * 0.5;
    (theta.cos(), theta.sin())
}

pub fn compute_vbap_vertical_gain(
    target_elev_deg: f64,
    lower_elev_deg: f64,
    upper_elev_deg: f64,
) -> (f64, f64) {
    let span = (upper_elev_deg - lower_elev_deg).max(1.0);
    let norm = clamp_f64((target_elev_deg - lower_elev_deg) / span, 0.0, 1.0);
    compute_constant_power_weights(norm)
}

pub fn compute_mdap_spread_weights(
    speaker_az_deg: f64,
    speaker_el_deg: f64,
    target_az_deg: f64,
    target_el_deg: f64,
    spread_deg: f64,
) -> f64 {
    let dist = angular_distance_deg(speaker_az_deg, speaker_el_deg, target_az_deg, target_el_deg);
    let sigma = spread_deg.max(10.0);
    let x = dist / sigma;
    (-0.5 * x * x).exp()
}

pub fn allocate_height_speaker_gains(
    map: &ChannelMapSpec,
    target_elev_deg: f64,
    left_bias: f64,
    spread_deg: f64,
) -> BTreeMap<String, f64> {
    let height_speakers = map.height_speakers();
    let mut raw = Vec::with_capacity(height_speakers.len());
    let target_az = lerp_f64(60.0, -60.0, clamp_f64(left_bias, 0.0, 1.0));
    let mut energy_sum = 0.0;
    for spk in &height_speakers {
        let w = compute_mdap_spread_weights(
            spk.azimuth_deg,
            spk.elevation_deg,
            target_az,
            target_elev_deg,
            spread_deg,
        );
        let floor_w = w.max(0.05);
        energy_sum += floor_w * floor_w;
        raw.push((spk.id.clone(), floor_w));
    }
    let norm = if energy_sum > EPS {
        1.0 / energy_sum.sqrt()
    } else {
        1.0
    };
    let mut out = BTreeMap::new();
    for (id, w) in raw {
        out.insert(id, w * norm);
    }
    out
}

pub fn apply_headroom_protection(sample: f64, headroom: &HeadroomSpec) -> f64 {
    let ceiling_lin = db_to_lin(headroom.ceiling_db);
    let abs_x = sample.abs();
    if abs_x <= EPS {
        return 0.0;
    }
    let knee_lin = db_to_lin((headroom.ceiling_db - headroom.soft_knee_db).max(-48.0));
    if abs_x <= knee_lin {
        return sanitize_sample(sample);
    }
    let excess = abs_x - knee_lin;
    let range = (ceiling_lin - knee_lin).max(EPS);
    let compressed = knee_lin + range * (excess / range).tanh();
    sanitize_sample(compressed.copysign(sample))
}

pub fn enforce_energy_conservation(
    bed_l: f64,
    bed_r: f64,
    height_channels: &mut BTreeMap<String, f64>,
    input_energy: f64,
    tolerance_ratio: f64,
) -> (f64, f64, f64) {
    let h_energy: f64 = height_channels.values().map(|v| v * v).sum();
    let total_out = bed_l * bed_l + bed_r * bed_r + h_energy;
    if total_out <= EPS || input_energy <= EPS {
        return (bed_l, bed_r, 1.0);
    }
    let diff_ratio = ((total_out - input_energy) / input_energy).abs();
    if diff_ratio <= tolerance_ratio {
        return (bed_l, bed_r, 1.0);
    }
    let scale = (input_energy / total_out).sqrt();
    for val in height_channels.values_mut() {
        *val = sanitize_sample(*val * scale);
    }
    (
        sanitize_sample(bed_l * scale),
        sanitize_sample(bed_r * scale),
        scale,
    )
}

pub fn measure_mono_folddown_loss_db(orig_l: &[f64], orig_r: &[f64], height_sum: &[f64]) -> f64 {
    let n = orig_l.len().min(orig_r.len()).min(height_sum.len());
    if n == 0 {
        return 0.0;
    }
    let mut e_orig = 0.0;
    let mut e_fold = 0.0;
    for i in 0..n {
        let m_orig = 0.5 * (orig_l[i] + orig_r[i]);
        let m_fold = m_orig + height_sum[i] * 0.25;
        e_orig += m_orig * m_orig;
        e_fold += m_fold * m_fold;
    }
    if e_orig <= EPS || e_fold <= EPS {
        return 0.0;
    }
    (lin_to_db(e_orig.sqrt()) - lin_to_db(e_fold.sqrt())).abs()
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeightFrame {
    pub bed_left: f64,
    pub bed_right: f64,
    pub heights: BTreeMap<String, f64>,
    pub scale_applied: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandEnergySnapshot {
    pub band_index: usize,
    pub low_hz: f64,
    pub high_hz: f64,
    pub input_energy: f64,
    pub bed_energy: f64,
    pub height_energy: f64,
    pub height_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerEnergySnapshot {
    pub speaker_id: String,
    pub total_energy: f64,
    pub peak_abs: f64,
    pub rms_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineMetrics {
    pub input_energy: f64,
    pub bed_energy: f64,
    pub height_energy: f64,
    pub height_energy_ratio: f64,
    pub mono_folddown_loss_db: f64,
    pub max_pair_correlation: f64,
    pub band_snapshots: Vec<BandEnergySnapshot>,
    pub speaker_snapshots: Vec<SpeakerEnergySnapshot>,
    pub pair_correlations: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputBlock {
    pub frames: Vec<HeightFrame>,
    pub metrics: EngineMetrics,
    pub coherence: CoherenceMetrics,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyBudget {
    pub crossover_samples: usize,
    pub decorrelator_max_samples: usize,
    pub lookahead_samples: usize,
    pub total_samples: usize,
    pub total_ms: f64,
}

pub fn build_latency_budget(spec: &UpmixSpec) -> Result<LatencyBudget, UpmixError> {
    let bank = build_decorrelator_bank(spec)?;
    let crossover_samples = 16;
    let decorrelator_max_samples = bank
        .channels
        .values()
        .map(|c| c.group_delay_samples())
        .fold(0, usize::max);
    let lookahead_samples =
        (spec.headroom.lookahead_ms * spec.sample_rate as f64 * 0.001).round() as usize;
    let total_samples = crossover_samples + decorrelator_max_samples + lookahead_samples;
    let total_ms = total_samples as f64 * 1000.0 / spec.sample_rate as f64;
    Ok(LatencyBudget {
        crossover_samples,
        decorrelator_max_samples,
        lookahead_samples,
        total_samples,
        total_ms,
    })
}

pub struct HeightUpmixEngine {
    spec: UpmixSpec,
    map: ChannelMapSpec,
    splitter: LinkwitzRileySplitter,
    decorrelator: DecorrelatorBank,
    band_speaker_gains: Vec<BTreeMap<String, f64>>,
    smoothed_gate: f64,
}

impl HeightUpmixEngine {
    pub fn new(spec: UpmixSpec) -> Result<Self, UpmixError> {
        validate_spec(&spec)?;
        let map = compute_layout_coords(spec.layout);
        let splitter = LinkwitzRileySplitter::new(&spec.crossover.split_hz, spec.sample_rate);
        let decorrelator = build_decorrelator_bank(&spec)?;
        let mut band_speaker_gains = Vec::with_capacity(spec.bands.len());
        for band in &spec.bands {
            let spread = 42.0 + (band.index as f64) * 10.0;
            band_speaker_gains.push(allocate_height_speaker_gains(
                &map,
                band.elevation_deg,
                0.5,
                spread,
            ));
        }
        Ok(Self {
            spec,
            map,
            splitter,
            decorrelator,
            band_speaker_gains,
            smoothed_gate: 0.5,
        })
    }

    pub fn spec(&self) -> &UpmixSpec {
        &self.spec
    }

    pub fn channel_map(&self) -> &ChannelMapSpec {
        &self.map
    }

    pub fn reset(&mut self) {
        self.splitter.reset();
        self.decorrelator.reset();
        self.smoothed_gate = 0.5;
    }

    pub fn process_block(&mut self, block: &StereoBlock) -> Result<OutputBlock, UpmixError> {
        block.validate()?;
        let coherence = compute_block_coherence(&block.frames)?;
        let raw_gate = apply_coherence_gate(
            coherence.diffuse_ratio,
            &self.spec.coherence_gate,
            coherence.crest_factor,
        );
        let alpha = self.spec.coherence_gate.smoothing_coeff;
        self.smoothed_gate = alpha * self.smoothed_gate + (1.0 - alpha) * raw_gate;

        let height_ids: Vec<String> = self
            .map
            .height_speakers()
            .iter()
            .map(|s| s.id.clone())
            .collect();

        let n_frames = block.frames.len();
        let n_bands = self.spec.bands.len();
        let mut frames_out = Vec::with_capacity(n_frames);
        let mut band_in_e = vec![0.0_f64; n_bands];
        let mut band_bed_e = vec![0.0_f64; n_bands];
        let mut band_h_e = vec![0.0_f64; n_bands];

        let mut spk_streams: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for id in &height_ids {
            spk_streams.insert(id.clone(), Vec::with_capacity(n_frames));
        }
        let mut orig_l = Vec::with_capacity(n_frames);
        let mut orig_r = Vec::with_capacity(n_frames);
        let mut h_sum_stream = Vec::with_capacity(n_frames);

        for &sample in &block.frames {
            orig_l.push(sample.left);
            orig_r.push(sample.right);
            let split_bands = self.splitter.process(sample);

            let mut bed_l = 0.0;
            let mut bed_r = 0.0;
            let mut frame_heights: BTreeMap<String, f64> = BTreeMap::new();
            for id in &height_ids {
                frame_heights.insert(id.clone(), 0.0);
            }

            for (bi, &b_sample) in split_bands.iter().enumerate() {
                let b_cfg = &self.spec.bands[bi];
                let e_in = b_sample.energy();
                band_in_e[bi] += e_in;

                let elev_w = compute_elevation_weights(b_cfg.elevation_deg, self.spec.curve)?;
                let eff_mix = clamp_f64(
                    b_cfg.height_mix_ratio * self.smoothed_gate * elev_w.height_gain
                        / elev_w.height_gain.max(0.25),
                    0.0,
                    self.spec.energy_policy.max_height_energy_ratio,
                );
                let (bed_w, h_w) = compute_constant_power_weights(eff_mix);
                let band_gain = db_to_lin(b_cfg.gain_db);

                let bl = b_sample.left * bed_w * band_gain;
                let br = b_sample.right * bed_w * band_gain;
                bed_l += bl;
                bed_r += br;
                band_bed_e[bi] += bl * bl + br * br;

                let ms = mid_side_decompose(b_sample);
                let diffuse_src =
                    ms.side * b_cfg.diffuse_weight + ms.mid * (1.0 - b_cfg.diffuse_weight) * 0.35;
                let gains_map = &self.band_speaker_gains[bi];
                let mut h_e_step = 0.0;

                for id in &height_ids {
                    let spk_w = match gains_map.get(id) {
                        Some(&g) => g,
                        None => 0.0,
                    };
                    let decorr = self.decorrelator.process_for(
                        id,
                        diffuse_src,
                        b_cfg.decorrelation_depth,
                    )?;
                    let contribution = decorr * h_w * spk_w * band_gain;
                    if let Some(slot) = frame_heights.get_mut(id) {
                        *slot += contribution;
                    }
                    h_e_step += contribution * contribution;
                }
                band_h_e[bi] += h_e_step;
            }

            let scale_applied = if self.spec.energy_policy.conserve_total_energy {
                let (nl, nr, sc) = enforce_energy_conservation(
                    bed_l,
                    bed_r,
                    &mut frame_heights,
                    sample.energy(),
                    self.spec.energy_policy.tolerance_ratio,
                );
                bed_l = nl;
                bed_r = nr;
                sc
            } else {
                1.0
            };

            bed_l = apply_headroom_protection(bed_l, &self.spec.headroom);
            bed_r = apply_headroom_protection(bed_r, &self.spec.headroom);
            let mut h_frame_sum = 0.0;
            for id in &height_ids {
                let val = match frame_heights.get_mut(id) {
                    Some(v) => {
                        *v = apply_headroom_protection(*v, &self.spec.headroom);
                        *v
                    }
                    None => 0.0,
                };
                h_frame_sum += val;
                if let Some(vec_slot) = spk_streams.get_mut(id) {
                    vec_slot.push(val);
                }
            }
            h_sum_stream.push(h_frame_sum);

            frames_out.push(HeightFrame {
                bed_left: bed_l,
                bed_right: bed_r,
                heights: frame_heights,
                scale_applied,
            });
        }

        let input_energy = block.total_energy();
        let bed_energy: f64 = frames_out
            .iter()
            .map(|f| f.bed_left * f.bed_left + f.bed_right * f.bed_right)
            .sum();
        let height_energy: f64 = frames_out
            .iter()
            .map(|f| f.heights.values().map(|v| v * v).sum::<f64>())
            .sum();
        let total_out = bed_energy + height_energy;
        let height_energy_ratio = safe_div(height_energy, total_out);

        let pair_correlations = measure_pair_correlation_matrix(&spk_streams)?;
        let max_pair_correlation = pair_correlations
            .values()
            .map(|v| v.abs())
            .fold(0.0_f64, f64::max);

        let mono_folddown_loss_db = measure_mono_folddown_loss_db(&orig_l, &orig_r, &h_sum_stream);

        let mut band_snapshots = Vec::with_capacity(n_bands);
        for bi in 0..n_bands {
            let b_cfg = &self.spec.bands[bi];
            let denom = band_bed_e[bi] + band_h_e[bi];
            band_snapshots.push(BandEnergySnapshot {
                band_index: bi,
                low_hz: b_cfg.low_hz,
                high_hz: b_cfg.high_hz,
                input_energy: band_in_e[bi],
                bed_energy: band_bed_e[bi],
                height_energy: band_h_e[bi],
                height_ratio: safe_div(band_h_e[bi], denom),
            });
        }

        let mut speaker_snapshots = Vec::with_capacity(height_ids.len());
        for id in &height_ids {
            let stream = match spk_streams.get(id) {
                Some(s) => s.as_slice(),
                None => &[],
            };
            let total_e: f64 = stream.iter().map(|v| v * v).sum();
            let peak = peak_abs(stream);
            let rms = rms_energy(stream);
            speaker_snapshots.push(SpeakerEnergySnapshot {
                speaker_id: id.clone(),
                total_energy: total_e,
                peak_abs: peak,
                rms_db: lin_to_db(rms),
            });
        }

        Ok(OutputBlock {
            frames: frames_out,
            metrics: EngineMetrics {
                input_energy,
                bed_energy,
                height_energy,
                height_energy_ratio,
                mono_folddown_loss_db,
                max_pair_correlation,
                band_snapshots,
                speaker_snapshots,
                pair_correlations,
            },
            coherence,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanSummary {
    pub preset_name: String,
    pub layout_name: String,
    pub height_channels: usize,
    pub band_count: usize,
    pub topology_name: String,
    pub curve_name: String,
    pub total_latency_ms: f64,
    pub fingerprint: u64,
}

pub fn build_plan_summary(spec: &UpmixSpec) -> Result<PlanSummary, UpmixError> {
    let budget = build_latency_budget(spec)?;
    Ok(PlanSummary {
        preset_name: spec.preset.label_zh().to_string(),
        layout_name: spec.layout.name().to_string(),
        height_channels: spec.layout.height_channel_count(),
        band_count: spec.bands.len(),
        topology_name: spec.topology.label_zh().to_string(),
        curve_name: spec.curve.label_zh().to_string(),
        total_latency_ms: budget.total_ms,
        fingerprint: compute_spec_fingerprint(spec),
    })
}

pub fn compute_spec_fingerprint(spec: &UpmixSpec) -> u64 {
    let mut h = FNV_OFFSET;
    h = fnv1a_mix_u64(h, spec.sample_rate as u64);
    h = fnv1a_mix_u64(h, spec.layout.height_channel_count() as u64);
    h = fnv1a_mix_u64(h, spec.allpass_stages as u64);
    h = fnv1a_mix_u64(h, spec.velvet_taps as u64);
    h = fnv1a_mix_u64(h, spec.block_size as u64);
    h = fnv1a_mix_u64(h, spec.seed);
    h = fnv1a_mix_f64(h, spec.energy_policy.max_height_energy_ratio);
    h = fnv1a_mix_f64(h, spec.headroom.ceiling_db);
    for &s in &spec.crossover.split_hz {
        h = fnv1a_mix_f64(h, s);
    }
    for b in &spec.bands {
        h = fnv1a_mix_f64(h, b.elevation_deg);
        h = fnv1a_mix_f64(h, b.height_mix_ratio);
        h = fnv1a_mix_f64(h, b.diffuse_weight);
        h = fnv1a_mix_f64(h, b.decorrelation_depth);
        h = fnv1a_mix_f64(h, b.delay_ms);
        h = fnv1a_mix_f64(h, b.gain_db);
    }
    h
}

pub fn diff_specs(a: &UpmixSpec, b: &UpmixSpec) -> Vec<String> {
    let mut diffs = Vec::new();
    if a.preset != b.preset {
        diffs.push(format!(
            "预设变更：{} -> {}",
            a.preset.label_zh(),
            b.preset.label_zh()
        ));
    }
    if a.layout != b.layout {
        diffs.push(format!(
            "布局变更：{} -> {}",
            a.layout.name(),
            b.layout.name()
        ));
    }
    if a.sample_rate != b.sample_rate {
        diffs.push(format!(
            "采样率变更：{} -> {}",
            a.sample_rate, b.sample_rate
        ));
    }
    if a.topology != b.topology {
        diffs.push(format!(
            "去相关拓扑变更：{} -> {}",
            a.topology.label_zh(),
            b.topology.label_zh()
        ));
    }
    if a.curve != b.curve {
        diffs.push(format!(
            "仰角曲线变更：{} -> {}",
            a.curve.label_zh(),
            b.curve.label_zh()
        ));
    }
    if (a.energy_policy.max_height_energy_ratio - b.energy_policy.max_height_energy_ratio).abs()
        > 1e-6
    {
        diffs.push(format!(
            "天空层能量上限变更：{:.3} -> {:.3}",
            a.energy_policy.max_height_energy_ratio, b.energy_policy.max_height_energy_ratio
        ));
    }
    if (a.headroom.ceiling_db - b.headroom.ceiling_db).abs() > 1e-6 {
        diffs.push(format!(
            "净空上限变更：{:.2} -> {:.2}",
            a.headroom.ceiling_db, b.headroom.ceiling_db
        ));
    }
    diffs
}

pub fn export_spec_report(spec: &UpmixSpec) -> Result<String, UpmixError> {
    let summary = build_plan_summary(spec)?;
    let mut lines = Vec::new();
    lines.push(format!("预设：{}", summary.preset_name));
    lines.push(format!("布局：{}", summary.layout_name));
    lines.push(format!("天空声道数：{}", summary.height_channels));
    lines.push(format!("分频段数：{}", summary.band_count));
    lines.push(format!("去相关拓扑：{}", summary.topology_name));
    lines.push(format!("仰角曲线：{}", summary.curve_name));
    lines.push(format!("总延迟预算：{:.3} ms", summary.total_latency_ms));
    lines.push(format!("规范指纹：{:016x}", summary.fingerprint));
    Ok(lines.join("\n"))
}

pub fn angular_distance_deg(az1: f64, el1: f64, az2: f64, el2: f64) -> f64 {
    let a1 = deg_to_rad(az1);
    let e1 = deg_to_rad(el1);
    let a2 = deg_to_rad(az2);
    let e2 = deg_to_rad(el2);
    let dot = e1.sin() * e2.sin() + e1.cos() * e2.cos() * (a1 - a2).cos();
    rad_to_deg(clamp_f64(dot, -1.0, 1.0).acos())
}

pub fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

pub fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn db_to_lin(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn lin_to_db(lin: f64) -> f64 {
    20.0 * lin.abs().max(1e-9).log10()
}

pub fn safe_div(num: f64, den: f64) -> f64 {
    if den.abs() <= EPS { 0.0 } else { num / den }
}

pub fn deg_to_rad(deg: f64) -> f64 {
    deg * PI / 180.0
}

pub fn rad_to_deg(rad: f64) -> f64 {
    rad * 180.0 / PI
}

pub fn wrap_angle_deg(deg: f64) -> f64 {
    let mut a = deg % 360.0;
    if a > 180.0 {
        a -= 360.0;
    } else if a < -180.0 {
        a += 360.0;
    }
    a
}

pub fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() {
        clamp_f64(x, -16.0, 16.0)
    } else {
        0.0
    }
}

pub fn rms_energy(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|v| v * v).sum();
    (sum / samples.len() as f64).sqrt()
}

pub fn peak_abs(samples: &[f64]) -> f64 {
    samples.iter().map(|v| v.abs()).fold(0.0_f64, f64::max)
}

pub fn fnv1a_mix_u64(hash: u64, value: u64) -> u64 {
    let mut h = hash;
    for byte in value.to_le_bytes() {
        h ^= byte as u64;
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

pub fn fnv1a_mix_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_mix_u64(hash, normalized.to_bits())
}

pub fn deterministic_rand_u64(state: u64) -> u64 {
    let mut x = if state == 0 {
        0x9e37_79b9_7f4a_7c15
    } else {
        state
    };
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    x
}

#[cfg(test)]
mod tests;
