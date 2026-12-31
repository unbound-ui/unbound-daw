use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const NVH_ORDER_MODEL_EXTRA_KEY: &str = "nvh_order_tracking_model_v1";
pub const NVH_ORDER_SCHEMA_VERSION: u32 = 1;
pub const MAX_TRACKED_ORDERS: usize = 32;
pub const MAX_RESONANCE_MODES: usize = 32;
pub const MAX_RPM_SAMPLES: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DriveSweepMode {
    WideOpenRunUp,
    RegenCoastDown,
    SteadyStateCruise,
    TipInBackOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OrderExcitationKind {
    ElectromagneticTorque,
    GearMeshFundamental,
    GearMeshSideband,
    InverterCarrierSideband,
    RotorUnbalance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackedOrderSpec {
    pub order_id: u16,
    pub order_ratio: f64,
    pub label_zh: String,
    pub kind: OrderExcitationKind,
    pub whine_limit_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StructuralResonanceMode {
    pub mode_id: u16,
    pub natural_freq_hz: f64,
    pub bandwidth_hz: f64,
    pub component_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RpmOrderCrossing {
    pub order_id: u16,
    pub mode_id: u16,
    pub crossing_rpm: f64,
    pub target_freq_hz: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NvhOrderTrackingModel {
    pub schema_version: u32,
    pub vehicle_program: String,
    pub pole_pair_count: u8,
    pub gear_pinion_teeth: u16,
    pub gear_wheel_teeth: u16,
    pub sweep_mode: DriveSweepMode,
    pub min_rpm: f64,
    pub max_rpm: f64,
    pub orders: BTreeMap<u16, TrackedOrderSpec>,
    pub active_order_ids: BTreeSet<u16>,
    pub resonances: BTreeMap<u16, StructuralResonanceMode>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NvhOrderModelError {
    #[error("车型项目名称不能为空")]
    EmptyVehicleProgram,
    #[error("转速范围参数无效：必须有限且满足最小转速小于最大转速")]
    InvalidRpmRange,
    #[error("阶次倍比参数无效：必须为正有限数值")]
    InvalidOrderRatio,
    #[error("追踪阶次数量超出上限（最多 32 阶）")]
    OrderCapacityExceeded,
    #[error("结构共振模态数量超出上限（最多 32 项）")]
    ResonanceCapacityExceeded,
    #[error("极对数或齿轮齿数参数非法")]
    InvalidDrivetrainGeometry,
    #[error("阶次模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("阶次模型编解码失败：{0}")]
    CodecFailed(String),
}

impl NvhOrderTrackingModel {
    pub fn default_edrive_bench() -> Self {
        let mut orders = BTreeMap::new();
        let mut active_order_ids = BTreeSet::new();
        orders.insert(
            1,
            TrackedOrderSpec {
                order_id: 1,
                order_ratio: 24.0,
                label_zh: String::from("二十四阶电磁力波"),
                kind: OrderExcitationKind::ElectromagneticTorque,
                whine_limit_db: 58.0,
            },
        );
        orders.insert(
            2,
            TrackedOrderSpec {
                order_id: 2,
                order_ratio: 48.0,
                label_zh: String::from("四十八阶高频啸叫"),
                kind: OrderExcitationKind::ElectromagneticTorque,
                whine_limit_db: 52.0,
            },
        );
        active_order_ids.insert(1);
        active_order_ids.insert(2);
        Self {
            schema_version: NVH_ORDER_SCHEMA_VERSION,
            vehicle_program: String::from("默认纯电驱总成台架方案"),
            pole_pair_count: 4,
            gear_pinion_teeth: 21,
            gear_wheel_teeth: 89,
            sweep_mode: DriveSweepMode::WideOpenRunUp,
            min_rpm: 500.0,
            max_rpm: 16_000.0,
            orders,
            active_order_ids,
            resonances: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), NvhOrderModelError> {
        if self.vehicle_program.trim().is_empty() {
            return Err(NvhOrderModelError::EmptyVehicleProgram);
        }
        if self.pole_pair_count == 0 || self.gear_pinion_teeth == 0 || self.gear_wheel_teeth == 0 {
            return Err(NvhOrderModelError::InvalidDrivetrainGeometry);
        }
        if !self.min_rpm.is_finite()
            || !self.max_rpm.is_finite()
            || self.min_rpm < 0.0
            || self.max_rpm <= self.min_rpm
        {
            return Err(NvhOrderModelError::InvalidRpmRange);
        }
        if self.orders.len() > MAX_TRACKED_ORDERS {
            return Err(NvhOrderModelError::OrderCapacityExceeded);
        }
        if self.resonances.len() > MAX_RESONANCE_MODES {
            return Err(NvhOrderModelError::ResonanceCapacityExceeded);
        }
        for order in self.orders.values() {
            if !order.order_ratio.is_finite() || order.order_ratio <= 0.0 {
                return Err(NvhOrderModelError::InvalidOrderRatio);
            }
        }
        Ok(())
    }
}
