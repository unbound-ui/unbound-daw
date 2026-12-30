use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use super::geometry::rpm_value;
use super::types::{
    CapacityWarningKind, DiscGeometrySpec, DiscSide, GrooveBandAllocation, SideLayoutReport,
    TestPressingCueSheet, VinylLayoutError, VinylTrackEntry,
};

const MM_PER_INCH: f64 = 25.4;
const NEAR_OPTIMAL_UTILIZATION: f64 = 0.85;

fn validate_tracks(tracks: &[VinylTrackEntry]) -> Result<(), VinylLayoutError> {
    let mut seen_ids = BTreeSet::new();
    for track in tracks {
        if track.track_id.trim().is_empty() {
            return Err(VinylLayoutError::EmptyTrackId);
        }
        if !seen_ids.insert(track.track_id.as_str()) {
            return Err(VinylLayoutError::DuplicateTrackId(track.track_id.clone()));
        }
        if !track.duration_sec.is_finite() || track.duration_sec <= 0.0 {
            return Err(VinylLayoutError::NonPositiveDuration(track.track_id.clone()));
        }
    }
    Ok(())
}

fn estimate_groove_pitch_mm(geometry: &DiscGeometrySpec, track: &VinylTrackEntry) -> f64 {
    let base_pitch_um = geometry.nominal_groove_width_um + geometry.min_land_um;
    let rms = if track.program_rms_dbfs.is_finite() {
        track.program_rms_dbfs
    } else {
        -18.0
    };
    let low_crest = if track.low_end_crest_db.is_finite() {
        track.low_end_crest_db
    } else {
        0.0
    };
    let side_ratio = if track.side_energy_ratio.is_finite() {
        track.side_energy_ratio
    } else {
        0.0
    };
    let level_factor = ((rms + 18.0) / 12.0).clamp(0.0, 1.5);
    let low_factor = (low_crest / 16.0).clamp(0.0, 1.0);
    let side_factor = side_ratio.clamp(0.0, 1.0);
    let dynamic_extra_um = 28.0 * level_factor + 18.0 * low_factor + 14.0 * side_factor;
    (base_pitch_um + dynamic_extra_um) * 0.001
}

fn compute_inner_groove_risk(
    start_r: f64,
    usable_span: f64,
    end_r: f64,
    linear_velocity_mm_per_sec: f64,
) -> f32 {
    let span = usable_span.max(1.0);
    let radial_depth = ((start_r - end_r) / span).clamp(0.0, 1.5);
    let depth_risk = (radial_depth * radial_depth).min(1.0);
    let velocity_risk = ((260.0 - linear_velocity_mm_per_sec) / 180.0).clamp(0.0, 1.0);
    (0.65 * depth_risk + 0.35 * velocity_risk).clamp(0.0, 1.0) as f32
}

pub fn compute_side_layout(
    geometry: &DiscGeometrySpec,
    side: DiscSide,
    tracks: &[VinylTrackEntry],
) -> Result<SideLayoutReport, VinylLayoutError> {
    geometry.validate()?;
    let mut side_tracks: Vec<&VinylTrackEntry> =
        tracks.iter().filter(|t| t.side == side).collect();

    let mut seen_ids = BTreeSet::new();
    for track in &side_tracks {
        if track.track_id.trim().is_empty() {
            return Err(VinylLayoutError::EmptyTrackId);
        }
        if !seen_ids.insert(track.track_id.as_str()) {
            return Err(VinylLayoutError::DuplicateTrackId(track.track_id.clone()));
        }
        if !track.duration_sec.is_finite() || track.duration_sec <= 0.0 {
            return Err(VinylLayoutError::NonPositiveDuration(track.track_id.clone()));
        }
    }

    let mut has_order_issue = false;
    let mut seen_orders = BTreeSet::new();
    let mut prev_order: Option<usize> = None;
    for track in &side_tracks {
        if !seen_orders.insert(track.order_index) {
            has_order_issue = true;
        }
        if let Some(prev) = prev_order
            && track.order_index <= prev
        {
            has_order_issue = true;
        }
        prev_order = Some(track.order_index);
    }

    side_tracks.sort_by(|a, b| {
        a.order_index
            .cmp(&b.order_index)
            .then_with(|| a.track_id.cmp(&b.track_id))
    });

    let start_r = geometry.outer_groove_radius_mm - geometry.lead_in_margin_mm;
    let min_r = geometry.inner_groove_radius_mm + geometry.lead_out_margin_mm;
    let usable_span = geometry.usable_radial_span_mm();
    let rps = rpm_value(geometry.speed) / 60.0;
    let omega = geometry.angular_velocity_rad_per_sec();

    let mut cursor_r = start_r;
    let mut total_duration_sec = 0.0;
    let mut bands = Vec::with_capacity(side_tracks.len());

    for track in side_tracks {
        let pitch_mm = estimate_groove_pitch_mm(geometry, track);
        let revolutions = track.duration_sec * rps;
        let radial_step_mm = revolutions * pitch_mm;
        let band_start = cursor_r;
        let band_end = cursor_r - radial_step_mm;
        cursor_r = band_end;
        total_duration_sec += track.duration_sec;

        let mean_radius_mm = ((band_start + band_end) * 0.5).max(0.0);
        let mean_linear_velocity = omega * mean_radius_mm;
        let mean_pitch_lpi = MM_PER_INCH / pitch_mm;
        let risk = compute_inner_groove_risk(start_r, usable_span, band_end, mean_linear_velocity);

        bands.push(GrooveBandAllocation {
            track_id: track.track_id.clone(),
            side,
            start_radius_mm: band_start,
            end_radius_mm: band_end,
            mean_pitch_lines_per_inch: mean_pitch_lpi,
            mean_linear_velocity_mm_per_sec: mean_linear_velocity,
            inner_groove_risk_score: risk,
        });
    }

    let recommended_max_duration_sec = geometry.recommended_max_duration_sec();
    let utilization_ratio = if recommended_max_duration_sec > 0.0 {
        total_duration_sec / recommended_max_duration_sec
    } else {
        0.0
    };
    let remaining_radius_mm = cursor_r - min_r;

    let capacity_warning = if has_order_issue {
        Some(CapacityWarningKind::TrackOrderInvalid)
    } else if remaining_radius_mm < 0.0 {
        Some(CapacityWarningKind::InnerRadiusBreached)
    } else if total_duration_sec > recommended_max_duration_sec {
        Some(CapacityWarningKind::OverRecommendedTime)
    } else if utilization_ratio >= NEAR_OPTIMAL_UTILIZATION {
        Some(CapacityWarningKind::NearOptimalLimit)
    } else {
        None
    };

    Ok(SideLayoutReport {
        side,
        total_duration_sec,
        recommended_max_duration_sec,
        utilization_ratio,
        remaining_radius_mm,
        capacity_warning,
        bands,
    })
}

pub fn build_test_pressing_cue_sheet(
    catalog_code: &str,
    project_title: &str,
    geometry: DiscGeometrySpec,
    tracks: &[VinylTrackEntry],
) -> Result<TestPressingCueSheet, VinylLayoutError> {
    geometry.validate()?;
    validate_tracks(tracks)?;

    let report_a = compute_side_layout(&geometry, DiscSide::SideA, tracks)?;
    let report_b = compute_side_layout(&geometry, DiscSide::SideB, tracks)?;

    let mut side_reports = BTreeMap::new();
    side_reports.insert(DiscSide::SideA, report_a);
    side_reports.insert(DiscSide::SideB, report_b);

    Ok(TestPressingCueSheet {
        catalog_code: catalog_code.to_string(),
        project_title: project_title.to_string(),
        geometry,
        side_reports,
    })
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_json_f64(out: &mut String, v: f64) -> Result<(), VinylLayoutError> {
    if !v.is_finite() {
        return Err(VinylLayoutError::SerializationFailed("场记单包含非有限浮点数"));
    }
    let normalized = if v == 0.0 { 0.0 } else { v };
    write!(out, "{normalized:.6}")
        .map_err(|_| VinylLayoutError::SerializationFailed("浮点数格式化失败"))
}

pub fn export_cue_sheet_json(sheet: &TestPressingCueSheet) -> Result<String, VinylLayoutError> {
    let mut out = String::with_capacity(512);
    out.push_str("{\"catalog_code\":");
    push_json_str(&mut out, &sheet.catalog_code);
    out.push_str(",\"project_title\":");
    push_json_str(&mut out, &sheet.project_title);

    out.push_str(",\"geometry\":{\"format\":");
    push_json_str(&mut out, sheet.geometry.format.as_str());
    out.push_str(",\"speed\":");
    push_json_str(&mut out, sheet.geometry.speed.as_str());
    out.push_str(",\"outer_groove_radius_mm\":");
    push_json_f64(&mut out, sheet.geometry.outer_groove_radius_mm)?;
    out.push_str(",\"inner_groove_radius_mm\":");
    push_json_f64(&mut out, sheet.geometry.inner_groove_radius_mm)?;
    out.push_str(",\"lead_in_margin_mm\":");
    push_json_f64(&mut out, sheet.geometry.lead_in_margin_mm)?;
    out.push_str(",\"lead_out_margin_mm\":");
    push_json_f64(&mut out, sheet.geometry.lead_out_margin_mm)?;
    out.push_str(",\"min_land_um\":");
    push_json_f64(&mut out, sheet.geometry.min_land_um)?;
    out.push_str(",\"nominal_groove_width_um\":");
    push_json_f64(&mut out, sheet.geometry.nominal_groove_width_um)?;
    out.push('}');

    out.push_str(",\"side_reports\":{");
    for (idx, (side, report)) in sheet.side_reports.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_json_str(&mut out, side.as_str());
        out.push_str(":{\"side\":");
        push_json_str(&mut out, report.side.as_str());
        out.push_str(",\"total_duration_sec\":");
        push_json_f64(&mut out, report.total_duration_sec)?;
        out.push_str(",\"recommended_max_duration_sec\":");
        push_json_f64(&mut out, report.recommended_max_duration_sec)?;
        out.push_str(",\"utilization_ratio\":");
        push_json_f64(&mut out, report.utilization_ratio)?;
        out.push_str(",\"remaining_radius_mm\":");
        push_json_f64(&mut out, report.remaining_radius_mm)?;
        out.push_str(",\"capacity_warning\":");
        match report.capacity_warning {
            Some(warn) => push_json_str(&mut out, warn.as_str()),
            None => out.push_str("null"),
        }
        out.push_str(",\"bands\":[");
        for (b_idx, band) in report.bands.iter().enumerate() {
            if b_idx > 0 {
                out.push(',');
            }
            out.push_str("{\"track_id\":");
            push_json_str(&mut out, &band.track_id);
            out.push_str(",\"side\":");
            push_json_str(&mut out, band.side.as_str());
            out.push_str(",\"start_radius_mm\":");
            push_json_f64(&mut out, band.start_radius_mm)?;
            out.push_str(",\"end_radius_mm\":");
            push_json_f64(&mut out, band.end_radius_mm)?;
            out.push_str(",\"mean_pitch_lines_per_inch\":");
            push_json_f64(&mut out, band.mean_pitch_lines_per_inch)?;
            out.push_str(",\"mean_linear_velocity_mm_per_sec\":");
            push_json_f64(&mut out, band.mean_linear_velocity_mm_per_sec)?;
            out.push_str(",\"inner_groove_risk_score\":");
            push_json_f64(&mut out, f64::from(band.inner_groove_risk_score))?;
            out.push('}');
        }
        out.push_str("]}");
    }
    out.push_str("}}");
    Ok(out)
}
