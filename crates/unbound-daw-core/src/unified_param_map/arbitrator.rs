use super::curve::{flush_subnormal, sanitize_finite};
use super::types::{
    ArbitrationInput, ArbitrationOutcome, ConflictResolutionOption, ParamConflictKind,
    ParamConflictReport, ParamSourceKind, ParamTargetId, SourcePriority, UnifiedParamBinding,
    UnifiedParamMapError,
};
use std::collections::BTreeMap;

const DEFAULT_RESOLUTION_OPTIONS: [ConflictResolutionOption; 3] = [
    ConflictResolutionOption::KeepLatest,
    ConflictResolutionOption::RemoveOlder,
    ConflictResolutionOption::ConvertToRelativeOffset,
];

pub fn arbitrate_param(input: &ArbitrationInput) -> ArbitrationOutcome {
    let (min_raw, min_bad) = sanitize_finite(input.min_val, 0.0);
    let (max_raw, max_bad) = sanitize_finite(input.max_val, 1.0);
    let lo = min_raw.min(max_raw);
    let hi = min_raw.max(max_raw);

    let (static_val, static_bad) = sanitize_finite(input.static_value, lo);
    let (trim_val, trim_bad) = sanitize_finite(input.trim_offset, 0.0);

    let mut sanitized_non_finite = min_bad || max_bad || static_bad || trim_bad;

    let (winning_priority, base_value) = if input.override_active {
        let (manual_val, bad) = sanitize_finite(input.manual_smoothed, static_val);
        sanitized_non_finite |= bad;
        (SourcePriority::RealtimeOverride, manual_val)
    } else if let Some(auto_raw) = input.automation_value {
        let (auto_val, bad) = sanitize_finite(auto_raw, static_val);
        sanitized_non_finite |= bad;
        let combined = auto_val + trim_val;
        let (safe_combined, comb_bad) = sanitize_finite(combined, static_val);
        sanitized_non_finite |= comb_bad;
        (SourcePriority::AutomationEnvelope, safe_combined)
    } else if let Some(macro_raw) = input.macro_value {
        let (macro_val, bad) = sanitize_finite(macro_raw, static_val);
        sanitized_non_finite |= bad;
        (SourcePriority::MacroMapped, macro_val)
    } else {
        (SourcePriority::StaticBase, static_val)
    };

    let mut mod_sum = 0.0;
    for offset in &input.modulations {
        let (depth, d_bad) = sanitize_finite(offset.depth, 0.0);
        let (val, v_bad) = sanitize_finite(offset.value, 0.0);
        let (span, s_bad) = sanitize_finite(offset.span, 0.0);
        sanitized_non_finite |= d_bad || v_bad || s_bad;
        let contrib = depth * span * val;
        let (safe_contrib, c_bad) = sanitize_finite(contrib, 0.0);
        sanitized_non_finite |= c_bad;
        mod_sum += safe_contrib;
    }

    let (safe_mod_sum, mod_sum_bad) = sanitize_finite(mod_sum, 0.0);
    sanitized_non_finite |= mod_sum_bad;

    let raw_final = base_value + safe_mod_sum;
    let (safe_final, final_bad) = sanitize_finite(raw_final, lo);
    sanitized_non_finite |= final_bad;

    let final_value = flush_subnormal(safe_final.clamp(lo, hi));
    let clamped = (final_value - safe_final).abs() > 0.0;

    ArbitrationOutcome {
        winning_priority,
        base_value: flush_subnormal(base_value),
        modulation_sum: safe_mod_sum,
        final_value,
        clamped,
        sanitized_non_finite,
    }
}

pub fn detect_binding_conflicts(
    bindings: &BTreeMap<u32, UnifiedParamBinding>,
) -> Vec<ParamConflictReport> {
    let mut by_target: BTreeMap<ParamTargetId, Vec<u32>> = BTreeMap::new();
    let mut by_source: BTreeMap<ParamSourceKind, Vec<u32>> = BTreeMap::new();

    for (binding_id, binding) in bindings {
        if !binding.enabled {
            continue;
        }
        by_target
            .entry(binding.target)
            .or_default()
            .push(*binding_id);
        by_source
            .entry(binding.source)
            .or_default()
            .push(*binding_id);
    }

    let mut reports = Vec::new();

    for (target, ids) in &by_target {
        if ids.len() < 2 {
            continue;
        }
        for i in 0..ids.len() {
            for j in (i + 1)..ids.len() {
                reports.push(ParamConflictReport {
                    kind: ParamConflictKind::DuplicateTarget {
                        binding_a: ids[i],
                        binding_b: ids[j],
                    },
                    target: Some(*target),
                    source: None,
                    suggested_options: DEFAULT_RESOLUTION_OPTIONS,
                });
            }
        }
    }

    for (source, ids) in &by_source {
        if *source == ParamSourceKind::StaticValue || ids.len() < 2 {
            continue;
        }
        for i in 0..ids.len() {
            for j in (i + 1)..ids.len() {
                reports.push(ParamConflictReport {
                    kind: ParamConflictKind::DuplicateSource {
                        binding_a: ids[i],
                        binding_b: ids[j],
                    },
                    target: None,
                    source: Some(*source),
                    suggested_options: DEFAULT_RESOLUTION_OPTIONS,
                });
            }
        }
    }

    reports
}

pub fn resolve_conflict(
    bindings: &mut BTreeMap<u32, UnifiedParamBinding>,
    binding_a: u32,
    binding_b: u32,
    option: ConflictResolutionOption,
) -> Result<Option<u32>, UnifiedParamMapError> {
    if !bindings.contains_key(&binding_a) {
        return Err(UnifiedParamMapError::BindingNotFound {
            binding_id: binding_a,
        });
    }
    if !bindings.contains_key(&binding_b) {
        return Err(UnifiedParamMapError::BindingNotFound {
            binding_id: binding_b,
        });
    }

    let older = binding_a.min(binding_b);
    let latest = binding_a.max(binding_b);

    match option {
        ConflictResolutionOption::KeepLatest => {
            if let Some(item) = bindings.get_mut(&older) {
                item.enabled = false;
            }
            Ok(Some(latest))
        }
        ConflictResolutionOption::RemoveOlder => {
            bindings.remove(&older);
            Ok(Some(latest))
        }
        ConflictResolutionOption::ConvertToRelativeOffset => {
            if let Some(item) = bindings.get_mut(&latest) {
                item.range.norm_start = -0.5;
                item.range.norm_end = 0.5;
                item.range.clamp_min = -1.0;
                item.range.clamp_max = 1.0;
            }
            Ok(Some(latest))
        }
    }
}
