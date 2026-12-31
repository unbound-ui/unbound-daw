use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

pub const PORT_MATRIX_SCHEMA_VERSION_V1: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortMatrixError {
    EmptyField {
        field: &'static str,
    },
    InvalidControlCharacter {
        field: &'static str,
    },
    UnsupportedSchemaVersion {
        version: u32,
    },
    InvalidLayoutBindingCount {
        bus_id: String,
        expected: usize,
        actual: usize,
    },
    LayoutRoleMismatch {
        bus_id: String,
        expected_role: &'static str,
        actual_role: &'static str,
        slot: usize,
    },
    DuplicateBusId {
        bus_id: String,
    },
    DuplicatePhysicalPortClaim {
        device_id: String,
        direction: PortDirection,
        hardware_index: u32,
    },
    PortDirectionMismatch {
        bus_id: String,
        bus_direction: PortDirection,
        port_direction: PortDirection,
    },
    PortNotFound {
        device_id: String,
        direction: PortDirection,
        hardware_index: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    JsonSyntax {
        position: usize,
        detail: String,
    },
    JsonSchema {
        field: &'static str,
        detail: String,
    },
    DigestMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for PortMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => {
                write!(f, "字段 `{field}` 不能为空")
            }
            Self::InvalidControlCharacter { field } => {
                write!(f, "字段 `{field}` 包含非法控制字符")
            }
            Self::UnsupportedSchemaVersion { version } => {
                write!(f, "不支持的端口矩阵规格版本：{version}")
            }
            Self::InvalidLayoutBindingCount {
                bus_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "总线 `{bus_id}` 通道绑定数量不匹配：期望 {expected}，实际 {actual}"
                )
            }
            Self::LayoutRoleMismatch {
                bus_id,
                expected_role,
                actual_role,
                slot,
            } => {
                write!(
                    f,
                    "总线 `{bus_id}` 第 {slot} 个槽位声道角色不匹配：期望 `{expected_role}`，实际 `{actual_role}`"
                )
            }
            Self::DuplicateBusId { bus_id } => {
                write!(f, "存在重复的总线标识：`{bus_id}`")
            }
            Self::DuplicatePhysicalPortClaim {
                device_id,
                direction,
                hardware_index,
            } => {
                write!(
                    f,
                    "物理端口被重复占用：设备 `{device_id}`，方向 `{}`，索引 {hardware_index}",
                    direction.as_zh()
                )
            }
            Self::PortDirectionMismatch {
                bus_id,
                bus_direction,
                port_direction,
            } => {
                write!(
                    f,
                    "总线 `{bus_id}` 方向不一致：总线为 `{}`，端口为 `{}`",
                    bus_direction.as_zh(),
                    port_direction.as_zh()
                )
            }
            Self::PortNotFound {
                device_id,
                direction,
                hardware_index,
            } => {
                write!(
                    f,
                    "未找到指定物理端口：设备 `{device_id}`，方向 `{}`，索引 {hardware_index}",
                    direction.as_zh()
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "非法采样率：{sample_rate_hz} Hz")
            }
            Self::JsonSyntax { position, detail } => {
                write!(f, "JSON 语法错误（位置 {position}）：{detail}")
            }
            Self::JsonSchema { field, detail } => {
                write!(f, "JSON 结构校验失败（字段 `{field}`）：{detail}")
            }
            Self::DigestMismatch { expected, actual } => {
                write!(
                    f,
                    "端口矩阵摘要校验失败：期望 `{expected}`，实际 `{actual}`"
                )
            }
        }
    }
}

impl std::error::Error for PortMatrixError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortDirection {
    Input,
    Output,
}

impl PortDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Output => "output",
        }
    }

    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }

    pub fn parse_str(raw: &str) -> Result<Self, PortMatrixError> {
        match raw {
            "input" => Ok(Self::Input),
            "output" => Ok(Self::Output),
            _ => Err(PortMatrixError::JsonSchema {
                field: "direction",
                detail: format!("未知端口方向 `{raw}`"),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusLayout {
    Mono,
    Stereo,
    Surround51,
    Atmos714,
}

impl BusLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::Surround51 => "5.1",
            Self::Atmos714 => "7.1.4",
        }
    }

    pub fn parse_str(raw: &str) -> Result<Self, PortMatrixError> {
        match raw {
            "mono" => Ok(Self::Mono),
            "stereo" => Ok(Self::Stereo),
            "5.1" => Ok(Self::Surround51),
            "7.1.4" => Ok(Self::Atmos714),
            _ => Err(PortMatrixError::JsonSchema {
                field: "layout",
                detail: format!("未知总线声道布局 `{raw}`"),
            }),
        }
    }

    pub fn canonical_roles(self) -> &'static [ChannelRole] {
        match self {
            Self::Mono => &[ChannelRole::Mono],
            Self::Stereo => &[ChannelRole::Left, ChannelRole::Right],
            Self::Surround51 => &[
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
            ],
            Self::Atmos714 => &[
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
                ChannelRole::TopFrontLeft,
                ChannelRole::TopFrontRight,
                ChannelRole::TopRearLeft,
                ChannelRole::TopRearRight,
            ],
        }
    }

    pub fn channel_count(self) -> usize {
        self.canonical_roles().len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    Mono,
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
}

impl ChannelRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mono => "M",
            Self::Left => "L",
            Self::Right => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::LeftSurround => "Ls",
            Self::RightSurround => "Rs",
            Self::LeftRear => "Lrs",
            Self::RightRear => "Rrs",
            Self::TopFrontLeft => "Tfl",
            Self::TopFrontRight => "Tfr",
            Self::TopRearLeft => "Trl",
            Self::TopRearRight => "Trr",
        }
    }

    pub fn parse_str(raw: &str) -> Result<Self, PortMatrixError> {
        match raw {
            "M" => Ok(Self::Mono),
            "L" => Ok(Self::Left),
            "R" => Ok(Self::Right),
            "C" => Ok(Self::Center),
            "LFE" => Ok(Self::Lfe),
            "Ls" => Ok(Self::LeftSurround),
            "Rs" => Ok(Self::RightSurround),
            "Lrs" => Ok(Self::LeftRear),
            "Rrs" => Ok(Self::RightRear),
            "Tfl" => Ok(Self::TopFrontLeft),
            "Tfr" => Ok(Self::TopFrontRight),
            "Trl" => Ok(Self::TopRearLeft),
            "Trr" => Ok(Self::TopRearRight),
            _ => Err(PortMatrixError::JsonSchema {
                field: "role",
                detail: format!("未知声道角色 `{raw}`"),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhysicalPort {
    pub device_id: String,
    pub device_fingerprint: String,
    pub direction: PortDirection,
    pub hardware_index: u32,
    pub hardware_name: String,
    pub custom_label: Option<String>,
    pub sample_rate_hz: u32,
    pub is_available: bool,
}

impl PhysicalPort {
    pub fn effective_name(&self) -> &str {
        match self.custom_label.as_deref() {
            Some(label) if !label.trim().is_empty() => label,
            _ => &self.hardware_name,
        }
    }

    pub fn selector(&self) -> PortSelector {
        PortSelector {
            device_id: self.device_id.clone(),
            device_fingerprint: self.device_fingerprint.clone(),
            direction: self.direction,
            hardware_index: self.hardware_index,
            hardware_name: self.hardware_name.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortSelector {
    pub device_id: String,
    pub device_fingerprint: String,
    pub direction: PortDirection,
    pub hardware_index: u32,
    pub hardware_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusChannelBinding {
    pub role: ChannelRole,
    pub port: Option<PortSelector>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicalBus {
    pub bus_id: String,
    pub display_name: String,
    pub direction: PortDirection,
    pub layout: BusLayout,
    pub bindings: Vec<BusChannelBinding>,
    pub is_active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenameEntry {
    pub device_id: String,
    pub direction: PortDirection,
    pub hardware_index: u32,
    pub hardware_name: String,
    pub custom_label: String,
    pub updated_seq: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioPortMatrix {
    pub profile_name: String,
    pub sample_rate_hz: u32,
    pub auto_fallback: bool,
    pub ports: Vec<PhysicalPort>,
    pub buses: Vec<LogicalBus>,
    pub renames: Vec<RenameEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingResolutionKind {
    Exact,
    ReindexedByName,
    AliasByFingerprint,
    DegradedRemappedFallback,
    DegradedUnassigned,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedBinding {
    pub bus_id: String,
    pub role: ChannelRole,
    pub target_device_id: Option<String>,
    pub target_hardware_index: Option<u32>,
    pub target_label: Option<String>,
    pub resolution: BindingResolutionKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolutionReport {
    pub resolved: Vec<ResolvedBinding>,
    pub missing_devices: Vec<String>,
    pub degraded_count: usize,
    pub recovered_count: usize,
    pub active_bus_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoverySummary {
    pub matched_device_id: Option<String>,
    pub rebound_channels: usize,
    pub renamed_ports_restored: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioPortMatrixEnvelope {
    pub schema_version: u32,
    pub digest_hex: String,
    pub matrix: AudioPortMatrix,
}

fn validate_non_empty(field: &'static str, value: &str) -> Result<(), PortMatrixError> {
    if value.trim().is_empty() {
        return Err(PortMatrixError::EmptyField { field });
    }
    if value.chars().any(char::is_control) {
        return Err(PortMatrixError::InvalidControlCharacter { field });
    }
    Ok(())
}

pub fn pair_bus_sequentially(
    bus_id: &str,
    display_name: &str,
    direction: PortDirection,
    layout: BusLayout,
    ports: &[PhysicalPort],
    start_hardware_index: u32,
    device_id: &str,
) -> Result<LogicalBus, PortMatrixError> {
    validate_non_empty("bus_id", bus_id)?;
    validate_non_empty("display_name", display_name)?;
    validate_non_empty("device_id", device_id)?;

    let roles = layout.canonical_roles();
    let mut bindings = Vec::with_capacity(roles.len());
    for (offset, &role) in roles.iter().enumerate() {
        let target_idx = start_hardware_index.saturating_add(offset as u32);
        let found = ports.iter().find(|p| {
            p.device_id == device_id
                && p.direction == direction
                && p.hardware_index == target_idx
                && p.is_available
        });
        match found {
            Some(port) => bindings.push(BusChannelBinding {
                role,
                port: Some(port.selector()),
            }),
            None => {
                return Err(PortMatrixError::PortNotFound {
                    device_id: device_id.to_string(),
                    direction,
                    hardware_index: target_idx,
                });
            }
        }
    }

    Ok(LogicalBus {
        bus_id: bus_id.to_string(),
        display_name: display_name.to_string(),
        direction,
        layout,
        bindings,
        is_active: true,
    })
}

pub fn validate_matrix(matrix: &AudioPortMatrix) -> Result<(), PortMatrixError> {
    validate_non_empty("profile_name", &matrix.profile_name)?;
    if matrix.sample_rate_hz == 0 {
        return Err(PortMatrixError::InvalidSampleRate {
            sample_rate_hz: matrix.sample_rate_hz,
        });
    }

    for port in &matrix.ports {
        validate_non_empty("device_id", &port.device_id)?;
        validate_non_empty("device_fingerprint", &port.device_fingerprint)?;
        validate_non_empty("hardware_name", &port.hardware_name)?;
        if let Some(label) = port.custom_label.as_deref() {
            validate_non_empty("custom_label", label)?;
        }
        if port.sample_rate_hz == 0 {
            return Err(PortMatrixError::InvalidSampleRate {
                sample_rate_hz: port.sample_rate_hz,
            });
        }
    }

    for entry in &matrix.renames {
        validate_non_empty("device_id", &entry.device_id)?;
        validate_non_empty("hardware_name", &entry.hardware_name)?;
        validate_non_empty("custom_label", &entry.custom_label)?;
    }

    let mut bus_ids = BTreeSet::new();
    let mut claimed_ports = BTreeSet::new();

    for bus in &matrix.buses {
        validate_non_empty("bus_id", &bus.bus_id)?;
        validate_non_empty("display_name", &bus.display_name)?;
        if !bus_ids.insert(bus.bus_id.as_str()) {
            return Err(PortMatrixError::DuplicateBusId {
                bus_id: bus.bus_id.clone(),
            });
        }

        let expected_roles = bus.layout.canonical_roles();
        if bus.bindings.len() != expected_roles.len() {
            return Err(PortMatrixError::InvalidLayoutBindingCount {
                bus_id: bus.bus_id.clone(),
                expected: expected_roles.len(),
                actual: bus.bindings.len(),
            });
        }

        for (slot, (binding, &expected_role)) in
            bus.bindings.iter().zip(expected_roles.iter()).enumerate()
        {
            if binding.role != expected_role {
                return Err(PortMatrixError::LayoutRoleMismatch {
                    bus_id: bus.bus_id.clone(),
                    expected_role: expected_role.as_str(),
                    actual_role: binding.role.as_str(),
                    slot,
                });
            }

            if let Some(selector) = &binding.port {
                validate_non_empty("device_id", &selector.device_id)?;
                validate_non_empty("device_fingerprint", &selector.device_fingerprint)?;
                validate_non_empty("hardware_name", &selector.hardware_name)?;
                if selector.direction != bus.direction {
                    return Err(PortMatrixError::PortDirectionMismatch {
                        bus_id: bus.bus_id.clone(),
                        bus_direction: bus.direction,
                        port_direction: selector.direction,
                    });
                }
                if bus.is_active {
                    let key = (
                        selector.device_id.as_str(),
                        selector.direction,
                        selector.hardware_index,
                    );
                    if !claimed_ports.insert(key) {
                        return Err(PortMatrixError::DuplicatePhysicalPortClaim {
                            device_id: selector.device_id.clone(),
                            direction: selector.direction,
                            hardware_index: selector.hardware_index,
                        });
                    }
                }
            }
        }
    }

    Ok(())
}

pub fn rename_port(
    matrix: &mut AudioPortMatrix,
    device_id: &str,
    direction: PortDirection,
    hardware_index: u32,
    new_label: &str,
    updated_seq: u64,
) -> Result<(), PortMatrixError> {
    validate_non_empty("device_id", device_id)?;
    validate_non_empty("custom_label", new_label)?;

    let hardware_name = match matrix.ports.iter_mut().find(|p| {
        p.device_id == device_id && p.direction == direction && p.hardware_index == hardware_index
    }) {
        Some(port) => {
            port.custom_label = Some(new_label.to_string());
            port.hardware_name.clone()
        }
        None => {
            return Err(PortMatrixError::PortNotFound {
                device_id: device_id.to_string(),
                direction,
                hardware_index,
            });
        }
    };

    if let Some(existing) = matrix.renames.iter_mut().find(|r| {
        r.device_id == device_id && r.direction == direction && r.hardware_index == hardware_index
    }) {
        existing.hardware_name = hardware_name;
        existing.custom_label = new_label.to_string();
        existing.updated_seq = updated_seq;
    } else {
        matrix.renames.push(RenameEntry {
            device_id: device_id.to_string(),
            direction,
            hardware_index,
            hardware_name,
            custom_label: new_label.to_string(),
            updated_seq,
        });
    }

    sort_renames(&mut matrix.renames);
    Ok(())
}

pub fn clear_port_rename(
    matrix: &mut AudioPortMatrix,
    device_id: &str,
    direction: PortDirection,
    hardware_index: u32,
) -> Result<(), PortMatrixError> {
    validate_non_empty("device_id", device_id)?;

    let found = matrix.ports.iter_mut().find(|p| {
        p.device_id == device_id && p.direction == direction && p.hardware_index == hardware_index
    });
    match found {
        Some(port) => port.custom_label = None,
        None => {
            return Err(PortMatrixError::PortNotFound {
                device_id: device_id.to_string(),
                direction,
                hardware_index,
            });
        }
    }

    matrix.renames.retain(|r| {
        !(r.device_id == device_id
            && r.direction == direction
            && r.hardware_index == hardware_index)
    });
    Ok(())
}

fn sort_renames(renames: &mut [RenameEntry]) {
    renames.sort_by(|a, b| {
        a.device_id
            .cmp(&b.device_id)
            .then_with(|| a.direction.cmp(&b.direction))
            .then_with(|| a.hardware_index.cmp(&b.hardware_index))
    });
}

pub fn apply_persisted_renames(inventory: &mut [PhysicalPort], renames: &[RenameEntry]) -> usize {
    let mut restored = 0usize;
    for port in inventory.iter_mut() {
        let exact = renames.iter().find(|r| {
            r.device_id == port.device_id
                && r.direction == port.direction
                && r.hardware_index == port.hardware_index
        });
        if let Some(entry) = exact {
            port.custom_label = Some(entry.custom_label.clone());
            restored = restored.saturating_add(1);
            continue;
        }
        let by_name = renames.iter().find(|r| {
            r.device_id == port.device_id
                && r.direction == port.direction
                && r.hardware_name == port.hardware_name
        });
        if let Some(entry) = by_name {
            port.custom_label = Some(entry.custom_label.clone());
            restored = restored.saturating_add(1);
        }
    }
    restored
}

pub fn resolve_matrix(matrix: &AudioPortMatrix, inventory: &[PhysicalPort]) -> ResolutionReport {
    let mut resolved = Vec::new();
    let mut missing_set = BTreeSet::new();
    let mut used_fallback = BTreeSet::new();
    let mut degraded_count = 0usize;
    let mut recovered_count = 0usize;
    let mut active_bus_ids = Vec::new();

    for bus in &matrix.buses {
        if !bus.is_active {
            continue;
        }
        active_bus_ids.push(bus.bus_id.clone());

        for binding in &bus.bindings {
            let Some(selector) = &binding.port else {
                degraded_count = degraded_count.saturating_add(1);
                resolved.push(ResolvedBinding {
                    bus_id: bus.bus_id.clone(),
                    role: binding.role,
                    target_device_id: None,
                    target_hardware_index: None,
                    target_label: None,
                    resolution: BindingResolutionKind::DegradedUnassigned,
                });
                continue;
            };

            if let Some(port) = inventory.iter().find(|p| {
                p.is_available
                    && p.device_id == selector.device_id
                    && p.direction == selector.direction
                    && p.hardware_index == selector.hardware_index
            }) {
                used_fallback.insert((port.device_id.clone(), port.direction, port.hardware_index));
                resolved.push(ResolvedBinding {
                    bus_id: bus.bus_id.clone(),
                    role: binding.role,
                    target_device_id: Some(port.device_id.clone()),
                    target_hardware_index: Some(port.hardware_index),
                    target_label: Some(port.effective_name().to_string()),
                    resolution: BindingResolutionKind::Exact,
                });
                continue;
            }

            if let Some(port) = inventory.iter().find(|p| {
                p.is_available
                    && p.device_id == selector.device_id
                    && p.direction == selector.direction
                    && p.hardware_name == selector.hardware_name
                    && !used_fallback.contains(&(
                        p.device_id.clone(),
                        p.direction,
                        p.hardware_index,
                    ))
            }) {
                used_fallback.insert((port.device_id.clone(), port.direction, port.hardware_index));
                recovered_count = recovered_count.saturating_add(1);
                resolved.push(ResolvedBinding {
                    bus_id: bus.bus_id.clone(),
                    role: binding.role,
                    target_device_id: Some(port.device_id.clone()),
                    target_hardware_index: Some(port.hardware_index),
                    target_label: Some(port.effective_name().to_string()),
                    resolution: BindingResolutionKind::ReindexedByName,
                });
                continue;
            }

            if let Some(port) = inventory.iter().find(|p| {
                p.is_available
                    && p.device_fingerprint == selector.device_fingerprint
                    && p.direction == selector.direction
                    && p.hardware_index == selector.hardware_index
                    && !used_fallback.contains(&(
                        p.device_id.clone(),
                        p.direction,
                        p.hardware_index,
                    ))
            }) {
                used_fallback.insert((port.device_id.clone(), port.direction, port.hardware_index));
                recovered_count = recovered_count.saturating_add(1);
                resolved.push(ResolvedBinding {
                    bus_id: bus.bus_id.clone(),
                    role: binding.role,
                    target_device_id: Some(port.device_id.clone()),
                    target_hardware_index: Some(port.hardware_index),
                    target_label: Some(port.effective_name().to_string()),
                    resolution: BindingResolutionKind::AliasByFingerprint,
                });
                continue;
            }

            missing_set.insert(selector.device_id.clone());

            if matrix.auto_fallback
                && let Some(port) = inventory.iter().find(|p| {
                    p.is_available
                        && p.direction == selector.direction
                        && !used_fallback.contains(&(
                            p.device_id.clone(),
                            p.direction,
                            p.hardware_index,
                        ))
                })
            {
                used_fallback.insert((port.device_id.clone(), port.direction, port.hardware_index));
                degraded_count = degraded_count.saturating_add(1);
                resolved.push(ResolvedBinding {
                    bus_id: bus.bus_id.clone(),
                    role: binding.role,
                    target_device_id: Some(port.device_id.clone()),
                    target_hardware_index: Some(port.hardware_index),
                    target_label: Some(port.effective_name().to_string()),
                    resolution: BindingResolutionKind::DegradedRemappedFallback,
                });
                continue;
            }

            degraded_count = degraded_count.saturating_add(1);
            resolved.push(ResolvedBinding {
                bus_id: bus.bus_id.clone(),
                role: binding.role,
                target_device_id: None,
                target_hardware_index: None,
                target_label: None,
                resolution: BindingResolutionKind::DegradedUnassigned,
            });
        }
    }

    ResolutionReport {
        resolved,
        missing_devices: missing_set.into_iter().collect(),
        degraded_count,
        recovered_count,
        active_bus_ids,
    }
}

pub fn recover_missing_device(
    matrix: &mut AudioPortMatrix,
    original_device_id: &str,
    inventory: &[PhysicalPort],
) -> RecoverySummary {
    let original_fp = matrix
        .ports
        .iter()
        .find(|p| p.device_id == original_device_id)
        .map(|p| p.device_fingerprint.clone())
        .or_else(|| {
            matrix
                .buses
                .iter()
                .flat_map(|b| b.bindings.iter())
                .filter_map(|b| b.port.as_ref())
                .find(|s| s.device_id == original_device_id)
                .map(|s| s.device_fingerprint.clone())
        });

    let matched = inventory
        .iter()
        .find(|p| p.is_available && p.device_id == original_device_id)
        .or_else(|| {
            original_fp.as_deref().and_then(|fp| {
                inventory
                    .iter()
                    .find(|p| p.is_available && p.device_fingerprint == fp)
            })
        });

    let Some(sample_match) = matched else {
        return RecoverySummary {
            matched_device_id: None,
            rebound_channels: 0,
            renamed_ports_restored: 0,
        };
    };

    let matched_id = sample_match.device_id.clone();
    let matched_fp = sample_match.device_fingerprint.clone();

    let mut rebound_channels = 0usize;
    for bus in &mut matrix.buses {
        for binding in &mut bus.bindings {
            if let Some(selector) = &mut binding.port
                && selector.device_id == original_device_id
                && let Some(target) = inventory.iter().find(|p| {
                    p.is_available
                        && p.device_id == matched_id
                        && p.direction == selector.direction
                        && (p.hardware_index == selector.hardware_index
                            || p.hardware_name == selector.hardware_name)
                })
            {
                selector.device_id = matched_id.clone();
                selector.device_fingerprint = matched_fp.clone();
                selector.hardware_index = target.hardware_index;
                selector.hardware_name = target.hardware_name.clone();
                rebound_channels = rebound_channels.saturating_add(1);
            }
        }
    }

    let mut updated_ports = inventory.to_vec();
    let renamed_ports_restored = apply_persisted_renames(&mut updated_ports, &matrix.renames);

    for port in updated_ports {
        if port.device_id == matched_id {
            if let Some(existing) = matrix.ports.iter_mut().find(|p| {
                p.device_id == port.device_id
                    && p.direction == port.direction
                    && p.hardware_index == port.hardware_index
            }) {
                *existing = port;
            } else {
                matrix.ports.push(port);
            }
        }
    }

    matrix.ports.sort_by(|a, b| {
        a.device_id
            .cmp(&b.device_id)
            .then_with(|| a.direction.cmp(&b.direction))
            .then_with(|| a.hardware_index.cmp(&b.hardware_index))
    });

    RecoverySummary {
        matched_device_id: Some(matched_id),
        rebound_channels,
        renamed_ports_restored,
    }
}

fn push_json_str(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_opt_str(out: &mut String, value: Option<&str>) {
    match value {
        Some(text) => push_json_str(out, text),
        None => out.push_str("null"),
    }
}

fn write_selector_json(out: &mut String, selector: &PortSelector) {
    out.push('{');
    out.push_str("\"device_fingerprint\":");
    push_json_str(out, &selector.device_fingerprint);
    out.push_str(",\"device_id\":");
    push_json_str(out, &selector.device_id);
    out.push_str(",\"direction\":");
    push_json_str(out, selector.direction.as_str());
    out.push_str(",\"hardware_index\":");
    out.push_str(&selector.hardware_index.to_string());
    out.push_str(",\"hardware_name\":");
    push_json_str(out, &selector.hardware_name);
    out.push('}');
}

pub fn matrix_canonical_json(matrix: &AudioPortMatrix) -> String {
    let mut ports = matrix.ports.clone();
    ports.sort_by(|a, b| {
        a.device_id
            .cmp(&b.device_id)
            .then_with(|| a.direction.cmp(&b.direction))
            .then_with(|| a.hardware_index.cmp(&b.hardware_index))
    });

    let mut buses = matrix.buses.clone();
    buses.sort_by(|a, b| a.bus_id.cmp(&b.bus_id));

    let mut renames = matrix.renames.clone();
    sort_renames(&mut renames);

    let mut out = String::new();
    out.push('{');
    out.push_str("\"auto_fallback\":");
    out.push_str(if matrix.auto_fallback {
        "true"
    } else {
        "false"
    });
    out.push_str(",\"buses\":[");
    for (idx, bus) in buses.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push('{');
        out.push_str("\"bindings\":[");
        for (b_idx, binding) in bus.bindings.iter().enumerate() {
            if b_idx > 0 {
                out.push(',');
            }
            out.push('{');
            out.push_str("\"port\":");
            match &binding.port {
                Some(selector) => write_selector_json(&mut out, selector),
                None => out.push_str("null"),
            }
            out.push_str(",\"role\":");
            push_json_str(&mut out, binding.role.as_str());
            out.push('}');
        }
        out.push_str("],\"bus_id\":");
        push_json_str(&mut out, &bus.bus_id);
        out.push_str(",\"direction\":");
        push_json_str(&mut out, bus.direction.as_str());
        out.push_str(",\"display_name\":");
        push_json_str(&mut out, &bus.display_name);
        out.push_str(",\"is_active\":");
        out.push_str(if bus.is_active { "true" } else { "false" });
        out.push_str(",\"layout\":");
        push_json_str(&mut out, bus.layout.as_str());
        out.push('}');
    }
    out.push_str("],\"ports\":[");
    for (idx, port) in ports.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push('{');
        out.push_str("\"custom_label\":");
        push_opt_str(&mut out, port.custom_label.as_deref());
        out.push_str(",\"device_fingerprint\":");
        push_json_str(&mut out, &port.device_fingerprint);
        out.push_str(",\"device_id\":");
        push_json_str(&mut out, &port.device_id);
        out.push_str(",\"direction\":");
        push_json_str(&mut out, port.direction.as_str());
        out.push_str(",\"hardware_index\":");
        out.push_str(&port.hardware_index.to_string());
        out.push_str(",\"hardware_name\":");
        push_json_str(&mut out, &port.hardware_name);
        out.push_str(",\"is_available\":");
        out.push_str(if port.is_available { "true" } else { "false" });
        out.push_str(",\"sample_rate_hz\":");
        out.push_str(&port.sample_rate_hz.to_string());
        out.push('}');
    }
    out.push_str("],\"profile_name\":");
    push_json_str(&mut out, &matrix.profile_name);
    out.push_str(",\"renames\":[");
    for (idx, entry) in renames.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push('{');
        out.push_str("\"custom_label\":");
        push_json_str(&mut out, &entry.custom_label);
        out.push_str(",\"device_id\":");
        push_json_str(&mut out, &entry.device_id);
        out.push_str(",\"direction\":");
        push_json_str(&mut out, entry.direction.as_str());
        out.push_str(",\"hardware_index\":");
        out.push_str(&entry.hardware_index.to_string());
        out.push_str(",\"hardware_name\":");
        push_json_str(&mut out, &entry.hardware_name);
        out.push_str(",\"updated_seq\":");
        out.push_str(&entry.updated_seq.to_string());
        out.push('}');
    }
    out.push_str("],\"sample_rate_hz\":");
    out.push_str(&matrix.sample_rate_hz.to_string());
    out.push('}');
    out
}

pub fn compute_matrix_digest_hex(matrix: &AudioPortMatrix) -> String {
    sha256_hex(matrix_canonical_json(matrix).as_bytes())
}

pub fn encode_envelope(matrix: &AudioPortMatrix) -> Result<String, PortMatrixError> {
    validate_matrix(matrix)?;
    let payload = matrix_canonical_json(matrix);
    let digest = sha256_hex(payload.as_bytes());
    let mut out = String::new();
    out.push('{');
    out.push_str("\"digest_hex\":");
    push_json_str(&mut out, &digest);
    out.push_str(",\"matrix\":");
    out.push_str(&payload);
    out.push_str(",\"schema_version\":");
    out.push_str(&PORT_MATRIX_SCHEMA_VERSION_V1.to_string());
    out.push('}');
    Ok(out)
}

pub fn decode_and_verify_envelope(json: &str) -> Result<AudioPortMatrixEnvelope, PortMatrixError> {
    let mut parser = JsonParser::new(json);
    let root = parser.parse_value()?;
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(PortMatrixError::JsonSyntax {
            position: parser.pos,
            detail: "文档末尾存在多余内容".to_string(),
        });
    }

    let obj = expect_object(&root, "root")?;
    let schema_version = expect_u32(obj, "schema_version")?;
    if schema_version != PORT_MATRIX_SCHEMA_VERSION_V1 {
        return Err(PortMatrixError::UnsupportedSchemaVersion {
            version: schema_version,
        });
    }
    let expected_digest = expect_string(obj, "digest_hex")?;
    let matrix_val = obj
        .get("matrix")
        .ok_or_else(|| PortMatrixError::JsonSchema {
            field: "matrix",
            detail: "缺少必填字段".to_string(),
        })?;
    let matrix = parse_matrix(matrix_val)?;
    validate_matrix(&matrix)?;
    let actual_digest = compute_matrix_digest_hex(&matrix);
    if actual_digest != expected_digest {
        return Err(PortMatrixError::DigestMismatch {
            expected: expected_digest,
            actual: actual_digest,
        });
    }

    Ok(AudioPortMatrixEnvelope {
        schema_version,
        digest_hex: actual_digest,
        matrix,
    })
}

enum JsonValue {
    Null,
    Bool(bool),
    Number(u64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos = self.pos.saturating_add(1);
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, PortMatrixError> {
        self.skip_ws();
        let Some(b) = self.peek() else {
            return Err(PortMatrixError::JsonSyntax {
                position: self.pos,
                detail: "意外的输入结束".to_string(),
            });
        };
        match b {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(JsonValue::String),
            b't' => self.parse_literal(b"true", JsonValue::Bool(true)),
            b'f' => self.parse_literal(b"false", JsonValue::Bool(false)),
            b'n' => self.parse_literal(b"null", JsonValue::Null),
            b'0'..=b'9' => self.parse_u64().map(JsonValue::Number),
            _ => Err(PortMatrixError::JsonSyntax {
                position: self.pos,
                detail: format!("非法起始字节 0x{b:02x}"),
            }),
        }
    }

    fn parse_literal(
        &mut self,
        expected: &[u8],
        value: JsonValue,
    ) -> Result<JsonValue, PortMatrixError> {
        let end = self.pos.saturating_add(expected.len());
        if self.bytes.get(self.pos..end) == Some(expected) {
            self.pos = end;
            Ok(value)
        } else {
            Err(PortMatrixError::JsonSyntax {
                position: self.pos,
                detail: "无效字面量".to_string(),
            })
        }
    }

    fn parse_u64(&mut self) -> Result<u64, PortMatrixError> {
        let start = self.pos;
        let mut val: u64 = 0;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                let digit = (b - b'0') as u64;
                val = val
                    .checked_mul(10)
                    .and_then(|v| v.checked_add(digit))
                    .ok_or_else(|| PortMatrixError::JsonSyntax {
                        position: self.pos,
                        detail: "整数溢出".to_string(),
                    })?;
                self.pos = self.pos.saturating_add(1);
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(PortMatrixError::JsonSyntax {
                position: start,
                detail: "缺少数字".to_string(),
            });
        }
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, PortMatrixError> {
        if self.peek() != Some(b'"') {
            return Err(PortMatrixError::JsonSyntax {
                position: self.pos,
                detail: "期望双引号".to_string(),
            });
        }
        self.pos = self.pos.saturating_add(1);
        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                self.pos = self.pos.saturating_add(1);
                return Ok(out);
            }
            if b == b'\\' {
                self.pos = self.pos.saturating_add(1);
                let Some(esc) = self.peek() else {
                    return Err(PortMatrixError::JsonSyntax {
                        position: self.pos,
                        detail: "转义序列未结束".to_string(),
                    });
                };
                self.pos = self.pos.saturating_add(1);
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let end = self.pos.saturating_add(4);
                        let Some(hex_slice) = self.bytes.get(self.pos..end) else {
                            return Err(PortMatrixError::JsonSyntax {
                                position: self.pos,
                                detail: "Unicode 转义长度不足".to_string(),
                            });
                        };
                        let hex_str = std::str::from_utf8(hex_slice).map_err(|_| {
                            PortMatrixError::JsonSyntax {
                                position: self.pos,
                                detail: "Unicode 转义包含非 UTF-8 字节".to_string(),
                            }
                        })?;
                        let code = u32::from_str_radix(hex_str, 16).map_err(|_| {
                            PortMatrixError::JsonSyntax {
                                position: self.pos,
                                detail: "Unicode 转义非十六进制".to_string(),
                            }
                        })?;
                        let ch =
                            char::from_u32(code).ok_or_else(|| PortMatrixError::JsonSyntax {
                                position: self.pos,
                                detail: "无效 Unicode 码位".to_string(),
                            })?;
                        out.push(ch);
                        self.pos = end;
                    }
                    _ => {
                        return Err(PortMatrixError::JsonSyntax {
                            position: self.pos,
                            detail: "不支持的转义字符".to_string(),
                        });
                    }
                }
            } else {
                let start = self.pos;
                let rest = &self.bytes[start..];
                let end_rel = rest
                    .iter()
                    .position(|&c| c == b'"' || c == b'\\')
                    .ok_or_else(|| PortMatrixError::JsonSyntax {
                        position: self.pos,
                        detail: "字符串未闭合".to_string(),
                    })?;
                let chunk = std::str::from_utf8(&rest[..end_rel]).map_err(|_| {
                    PortMatrixError::JsonSyntax {
                        position: start,
                        detail: "字符串包含非法 UTF-8 序列".to_string(),
                    }
                })?;
                out.push_str(chunk);
                self.pos = start.saturating_add(end_rel);
            }
        }
        Err(PortMatrixError::JsonSyntax {
            position: self.pos,
            detail: "字符串未闭合".to_string(),
        })
    }

    fn parse_array(&mut self) -> Result<JsonValue, PortMatrixError> {
        self.pos = self.pos.saturating_add(1);
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos = self.pos.saturating_add(1);
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos = self.pos.saturating_add(1);
                }
                Some(b']') => {
                    self.pos = self.pos.saturating_add(1);
                    return Ok(JsonValue::Array(items));
                }
                _ => {
                    return Err(PortMatrixError::JsonSyntax {
                        position: self.pos,
                        detail: "数组分隔符非法".to_string(),
                    });
                }
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, PortMatrixError> {
        self.pos = self.pos.saturating_add(1);
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos = self.pos.saturating_add(1);
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(PortMatrixError::JsonSyntax {
                    position: self.pos,
                    detail: "对象键值缺少冒号".to_string(),
                });
            }
            self.pos = self.pos.saturating_add(1);
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos = self.pos.saturating_add(1);
                }
                Some(b'}') => {
                    self.pos = self.pos.saturating_add(1);
                    return Ok(JsonValue::Object(map));
                }
                _ => {
                    return Err(PortMatrixError::JsonSyntax {
                        position: self.pos,
                        detail: "对象分隔符非法".to_string(),
                    });
                }
            }
        }
    }
}

fn expect_object<'a>(
    val: &'a JsonValue,
    field: &'static str,
) -> Result<&'a BTreeMap<String, JsonValue>, PortMatrixError> {
    match val {
        JsonValue::Object(map) => Ok(map),
        _ => Err(PortMatrixError::JsonSchema {
            field,
            detail: "期望对象类型".to_string(),
        }),
    }
}

fn expect_array<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<&'a [JsonValue], PortMatrixError> {
    match obj.get(field) {
        Some(JsonValue::Array(items)) => Ok(items.as_slice()),
        Some(_) => Err(PortMatrixError::JsonSchema {
            field,
            detail: "期望数组类型".to_string(),
        }),
        None => Err(PortMatrixError::JsonSchema {
            field,
            detail: "缺少必填字段".to_string(),
        }),
    }
}

fn expect_string(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<String, PortMatrixError> {
    match obj.get(field) {
        Some(JsonValue::String(text)) => Ok(text.clone()),
        Some(_) => Err(PortMatrixError::JsonSchema {
            field,
            detail: "期望字符串类型".to_string(),
        }),
        None => Err(PortMatrixError::JsonSchema {
            field,
            detail: "缺少必填字段".to_string(),
        }),
    }
}

fn expect_opt_string(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<Option<String>, PortMatrixError> {
    match obj.get(field) {
        Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(PortMatrixError::JsonSchema {
            field,
            detail: "期望字符串或空值".to_string(),
        }),
        None => Err(PortMatrixError::JsonSchema {
            field,
            detail: "缺少必填字段".to_string(),
        }),
    }
}

fn expect_bool(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<bool, PortMatrixError> {
    match obj.get(field) {
        Some(JsonValue::Bool(flag)) => Ok(*flag),
        Some(_) => Err(PortMatrixError::JsonSchema {
            field,
            detail: "期望布尔类型".to_string(),
        }),
        None => Err(PortMatrixError::JsonSchema {
            field,
            detail: "缺少必填字段".to_string(),
        }),
    }
}

fn expect_u64(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u64, PortMatrixError> {
    match obj.get(field) {
        Some(JsonValue::Number(num)) => Ok(*num),
        Some(_) => Err(PortMatrixError::JsonSchema {
            field,
            detail: "期望非负整数类型".to_string(),
        }),
        None => Err(PortMatrixError::JsonSchema {
            field,
            detail: "缺少必填字段".to_string(),
        }),
    }
}

fn expect_u32(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u32, PortMatrixError> {
    let raw = expect_u64(obj, field)?;
    u32::try_from(raw).map_err(|_| PortMatrixError::JsonSchema {
        field,
        detail: "超出 u32 取值范围".to_string(),
    })
}

fn parse_matrix(val: &JsonValue) -> Result<AudioPortMatrix, PortMatrixError> {
    let obj = expect_object(val, "matrix")?;
    let profile_name = expect_string(obj, "profile_name")?;
    let sample_rate_hz = expect_u32(obj, "sample_rate_hz")?;
    let auto_fallback = expect_bool(obj, "auto_fallback")?;

    let mut ports = Vec::new();
    for item in expect_array(obj, "ports")? {
        let p = expect_object(item, "ports")?;
        ports.push(PhysicalPort {
            device_id: expect_string(p, "device_id")?,
            device_fingerprint: expect_string(p, "device_fingerprint")?,
            direction: PortDirection::parse_str(&expect_string(p, "direction")?)?,
            hardware_index: expect_u32(p, "hardware_index")?,
            hardware_name: expect_string(p, "hardware_name")?,
            custom_label: expect_opt_string(p, "custom_label")?,
            sample_rate_hz: expect_u32(p, "sample_rate_hz")?,
            is_available: expect_bool(p, "is_available")?,
        });
    }

    let mut buses = Vec::new();
    for item in expect_array(obj, "buses")? {
        let b = expect_object(item, "buses")?;
        let mut bindings = Vec::new();
        for b_item in expect_array(b, "bindings")? {
            let bo = expect_object(b_item, "bindings")?;
            let role = ChannelRole::parse_str(&expect_string(bo, "role")?)?;
            let port = match bo.get("port") {
                Some(JsonValue::Null) => None,
                Some(JsonValue::Object(po)) => Some(PortSelector {
                    device_id: expect_string(po, "device_id")?,
                    device_fingerprint: expect_string(po, "device_fingerprint")?,
                    direction: PortDirection::parse_str(&expect_string(po, "direction")?)?,
                    hardware_index: expect_u32(po, "hardware_index")?,
                    hardware_name: expect_string(po, "hardware_name")?,
                }),
                Some(_) => {
                    return Err(PortMatrixError::JsonSchema {
                        field: "port",
                        detail: "期望对象或空值".to_string(),
                    });
                }
                None => {
                    return Err(PortMatrixError::JsonSchema {
                        field: "port",
                        detail: "缺少必填字段".to_string(),
                    });
                }
            };
            bindings.push(BusChannelBinding { role, port });
        }

        buses.push(LogicalBus {
            bus_id: expect_string(b, "bus_id")?,
            display_name: expect_string(b, "display_name")?,
            direction: PortDirection::parse_str(&expect_string(b, "direction")?)?,
            layout: BusLayout::parse_str(&expect_string(b, "layout")?)?,
            bindings,
            is_active: expect_bool(b, "is_active")?,
        });
    }

    let mut renames = Vec::new();
    for item in expect_array(obj, "renames")? {
        let r = expect_object(item, "renames")?;
        renames.push(RenameEntry {
            device_id: expect_string(r, "device_id")?,
            direction: PortDirection::parse_str(&expect_string(r, "direction")?)?,
            hardware_index: expect_u32(r, "hardware_index")?,
            hardware_name: expect_string(r, "hardware_name")?,
            custom_label: expect_string(r, "custom_label")?,
            updated_seq: expect_u64(r, "updated_seq")?,
        });
    }

    Ok(AudioPortMatrix {
        profile_name,
        sample_rate_hz,
        auto_fallback,
        ports,
        buses,
        renames,
    })
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}
