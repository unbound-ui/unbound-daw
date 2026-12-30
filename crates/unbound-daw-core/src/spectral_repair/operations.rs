use std::collections::BTreeSet;

use crate::spectral_repair::error::SpectralRepairError;
use crate::spectral_repair::selection::{selection_bounding_box, validate_selection};
use crate::spectral_repair::types::{
    MAX_FREQ_HZ, MAX_REPAIR_OPERATIONS, MIN_FREQ_HZ, RepairOpId, RestorationQualityMetrics,
    SPECTRAL_REPAIR_SCHEMA_VERSION, SpectralRepairDocument, SpectralRepairOpKind,
    SpectralRepairOperation,
};

fn validate_kind(kind: &SpectralRepairOpKind) -> Result<(), SpectralRepairError> {
    match kind {
        SpectralRepairOpKind::Attenuate {
            gain_db,
            feather_ms,
        } => {
            if !gain_db.is_finite() || !(-120.0..=24.0).contains(gain_db) {
                return Err(SpectralRepairError::InvalidOperationParameter {
                    field: "attenuate.gain_db".to_owned(),
                });
            }
            if !feather_ms.is_finite() || !(0.0..=5_000.0).contains(feather_ms) {
                return Err(SpectralRepairError::InvalidOperationParameter {
                    field: "attenuate.feather_ms".to_owned(),
                });
            }
            Ok(())
        }
        SpectralRepairOpKind::ReplaceInterpolate { feather_ms, .. } => {
            if !feather_ms.is_finite() || !(0.0..=5_000.0).contains(feather_ms) {
                return Err(SpectralRepairError::InvalidOperationParameter {
                    field: "replace_interpolate.feather_ms".to_owned(),
                });
            }
            Ok(())
        }
        SpectralRepairOpKind::NeighborhoodFill {
            radius_bins,
            radius_frames,
            blend,
        } => {
            if *radius_bins == 0 || *radius_frames == 0 {
                return Err(SpectralRepairError::InvalidOperationParameter {
                    field: "neighborhood_fill.radius".to_owned(),
                });
            }
            if !blend.is_finite() || !(0.0..=1.0).contains(blend) {
                return Err(SpectralRepairError::InvalidOperationParameter {
                    field: "neighborhood_fill.blend".to_owned(),
                });
            }
            Ok(())
        }
        SpectralRepairOpKind::PatternCloneStamp {
            source_time_ms,
            source_freq_hz,
            blend,
        } => {
            if !source_time_ms.is_finite() || *source_time_ms < 0.0 {
                return Err(SpectralRepairError::InvalidOperationParameter {
                    field: "pattern_clone_stamp.source_time_ms".to_owned(),
                });
            }
            if !source_freq_hz.is_finite() || !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(source_freq_hz)
            {
                return Err(SpectralRepairError::InvalidOperationParameter {
                    field: "pattern_clone_stamp.source_freq_hz".to_owned(),
                });
            }
            if !blend.is_finite() || !(0.0..=1.0).contains(blend) {
                return Err(SpectralRepairError::InvalidOperationParameter {
                    field: "pattern_clone_stamp.blend".to_owned(),
                });
            }
            Ok(())
        }
    }
}

pub fn validate_operation(op: &SpectralRepairOperation) -> Result<(), SpectralRepairError> {
    if op.label.trim().is_empty() {
        return Err(SpectralRepairError::InvalidOperationParameter {
            field: "operation.label".to_owned(),
        });
    }
    validate_selection(&op.selection)?;
    validate_kind(&op.kind)
}

pub fn validate_document(doc: &SpectralRepairDocument) -> Result<(), SpectralRepairError> {
    if doc.schema_version != SPECTRAL_REPAIR_SCHEMA_VERSION {
        return Err(SpectralRepairError::UnsupportedSchemaVersion {
            found: doc.schema_version,
            expected: SPECTRAL_REPAIR_SCHEMA_VERSION,
        });
    }
    if !doc.duration_ms.is_finite() || doc.duration_ms <= 0.0 {
        return Err(SpectralRepairError::NonFiniteValue {
            field: "document.duration_ms".to_owned(),
        });
    }
    if doc.sample_rate_hz == 0 {
        return Err(SpectralRepairError::InvalidOperationParameter {
            field: "document.sample_rate_hz".to_owned(),
        });
    }
    if doc.fft_size == 0 || !doc.fft_size.is_power_of_two() {
        return Err(SpectralRepairError::InvalidOperationParameter {
            field: "document.fft_size".to_owned(),
        });
    }
    if doc.hop_size == 0 || doc.hop_size > doc.fft_size {
        return Err(SpectralRepairError::InvalidOperationParameter {
            field: "document.hop_size".to_owned(),
        });
    }
    if doc.operations.len() > MAX_REPAIR_OPERATIONS {
        return Err(SpectralRepairError::OperationCapacityExceeded {
            max: MAX_REPAIR_OPERATIONS,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for op in &doc.operations {
        if !seen_ids.insert(op.id) {
            return Err(SpectralRepairError::DuplicateOperationId(op.id));
        }
        validate_operation(op)?;
    }
    Ok(())
}

pub fn append_operation(
    doc: &mut SpectralRepairDocument,
    op: SpectralRepairOperation,
) -> Result<RepairOpId, SpectralRepairError> {
    if doc.operations.len() >= MAX_REPAIR_OPERATIONS {
        return Err(SpectralRepairError::OperationCapacityExceeded {
            max: MAX_REPAIR_OPERATIONS,
        });
    }
    if doc.operations.iter().any(|existing| existing.id == op.id) {
        return Err(SpectralRepairError::DuplicateOperationId(op.id));
    }
    validate_operation(&op)?;
    let id = op.id;
    doc.operations.push(op);
    if id.0 >= doc.next_op_id {
        doc.next_op_id = id.0.saturating_add(1);
    }
    Ok(id)
}

pub fn set_operation_enabled(
    doc: &mut SpectralRepairDocument,
    id: RepairOpId,
    enabled: bool,
) -> Result<(), SpectralRepairError> {
    let Some(op) = doc.operations.iter_mut().find(|existing| existing.id == id) else {
        return Err(SpectralRepairError::OperationNotFound(id));
    };
    op.enabled = enabled;
    Ok(())
}

pub fn remove_operation(
    doc: &mut SpectralRepairDocument,
    id: RepairOpId,
) -> Result<SpectralRepairOperation, SpectralRepairError> {
    let Some(index) = doc.operations.iter().position(|existing| existing.id == id) else {
        return Err(SpectralRepairError::OperationNotFound(id));
    };
    Ok(doc.operations.remove(index))
}

pub fn reorder_operation(
    doc: &mut SpectralRepairDocument,
    id: RepairOpId,
    target_index: usize,
) -> Result<(), SpectralRepairError> {
    let len = doc.operations.len();
    if target_index >= len {
        return Err(SpectralRepairError::InvalidReorderIndex {
            index: target_index,
            len,
        });
    }
    let Some(current_index) = doc.operations.iter().position(|existing| existing.id == id) else {
        return Err(SpectralRepairError::OperationNotFound(id));
    };
    let op = doc.operations.remove(current_index);
    doc.operations.insert(target_index, op);
    Ok(())
}

#[must_use]
pub fn active_operations(doc: &SpectralRepairDocument) -> Vec<&SpectralRepairOperation> {
    doc.operations.iter().filter(|op| op.enabled).collect()
}

pub fn evaluate_restoration_quality(
    doc: &SpectralRepairDocument,
    reference_signal: &[f64],
    noisy_input: &[f64],
    restored_output: &[f64],
) -> Result<RestorationQualityMetrics, SpectralRepairError> {
    validate_document(doc)?;
    if reference_signal.is_empty()
        || reference_signal.len() != noisy_input.len()
        || reference_signal.len() != restored_output.len()
    {
        return Err(SpectralRepairError::InvalidOperationParameter {
            field: "evaluation_signals.length".to_owned(),
        });
    }
    let mut signal_power = 0.0_f64;
    let mut noise_before_power = 0.0_f64;
    let mut noise_after_power = 0.0_f64;
    let mut ref_transient_energy = 0.0_f64;
    let mut out_transient_energy = 0.0_f64;

    let mut prev_ref = reference_signal[0];
    let mut prev_out = restored_output[0];
    for idx in 0..reference_signal.len() {
        let r = reference_signal[idx];
        let n = noisy_input[idx];
        let o = restored_output[idx];
        if !r.is_finite() || !n.is_finite() || !o.is_finite() {
            return Err(SpectralRepairError::NonFiniteValue {
                field: "evaluation_signals.sample".to_owned(),
            });
        }
        signal_power += r * r;
        let err_before = n - r;
        let err_after = o - r;
        noise_before_power += err_before * err_before;
        noise_after_power += err_after * err_after;
        if idx > 0 {
            let dr = (r - prev_ref).abs();
            let do_val = (o - prev_out).abs();
            ref_transient_energy += dr;
            out_transient_energy += do_val.min(dr);
        }
        prev_ref = r;
        prev_out = o;
    }

    let floor = 1e-12_f64;
    let snr_before_db = 10.0 * (signal_power.max(floor) / noise_before_power.max(floor)).log10();
    let snr_after_db = 10.0 * (signal_power.max(floor) / noise_after_power.max(floor)).log10();
    let snr_improvement_db = snr_after_db - snr_before_db;
    let transient_preservation_ratio = if ref_transient_energy <= floor {
        1.0
    } else {
        (out_transient_energy / ref_transient_energy).clamp(0.0, 1.0)
    };

    let total_area = (doc.duration_ms * (MAX_FREQ_HZ - MIN_FREQ_HZ)).max(floor);
    let mut modified_area = 0.0_f64;
    let mut active_operation_count = 0_usize;
    for op in active_operations(doc) {
        active_operation_count += 1;
        let (start_ms, end_ms, low_hz, high_hz) = selection_bounding_box(&op.selection)?;
        let clamped_t = (end_ms.min(doc.duration_ms) - start_ms.max(0.0)).max(0.0);
        let clamped_f = (high_hz.min(MAX_FREQ_HZ) - low_hz.max(MIN_FREQ_HZ)).max(0.0);
        modified_area += clamped_t * clamped_f;
    }
    let modified_tf_area_ratio = (modified_area / total_area).clamp(0.0, 1.0);

    Ok(RestorationQualityMetrics {
        snr_before_db,
        snr_after_db,
        snr_improvement_db,
        transient_preservation_ratio,
        modified_tf_area_ratio,
        active_operation_count,
    })
}

impl SpectralRepairDocument {
    pub fn validate(&self) -> Result<(), SpectralRepairError> {
        validate_document(self)
    }

    pub fn append_operation(
        &mut self,
        op: SpectralRepairOperation,
    ) -> Result<RepairOpId, SpectralRepairError> {
        append_operation(self, op)
    }

    pub fn set_operation_enabled(
        &mut self,
        id: RepairOpId,
        enabled: bool,
    ) -> Result<(), SpectralRepairError> {
        set_operation_enabled(self, id, enabled)
    }

    pub fn remove_operation(
        &mut self,
        id: RepairOpId,
    ) -> Result<SpectralRepairOperation, SpectralRepairError> {
        remove_operation(self, id)
    }

    pub fn reorder_operation(
        &mut self,
        id: RepairOpId,
        target_index: usize,
    ) -> Result<(), SpectralRepairError> {
        reorder_operation(self, id, target_index)
    }

    #[must_use]
    pub fn active_operations(&self) -> Vec<&SpectralRepairOperation> {
        active_operations(self)
    }

    pub fn evaluate_restoration_quality(
        &self,
        reference_signal: &[f64],
        noisy_input: &[f64],
        restored_output: &[f64],
    ) -> Result<RestorationQualityMetrics, SpectralRepairError> {
        evaluate_restoration_quality(self, reference_signal, noisy_input, restored_output)
    }
}
