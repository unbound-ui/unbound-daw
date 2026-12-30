use super::kinematics::{compute_fault_frequencies, validate_asset};
use super::types::{
    BearingFaultKind, DetectedSpectralPeak, FaultPeakMatch, IndustrialMachineFaultModel,
    MAX_SPECTRUM_PEAKS, MachineFaultModelError,
};

impl IndustrialMachineFaultModel {
    pub fn match_spectral_peaks(
        &self,
        asset_id: &str,
        peaks: &[DetectedSpectralPeak],
        max_harmonics: u8,
    ) -> Result<Vec<FaultPeakMatch>, MachineFaultModelError> {
        if peaks.len() > MAX_SPECTRUM_PEAKS {
            return Err(MachineFaultModelError::PeakCapacityExceeded);
        }
        let Some(asset) = self.assets.get(asset_id) else {
            return Err(MachineFaultModelError::AssetNotFound(asset_id.to_string()));
        };
        validate_asset(asset)?;
        if max_harmonics == 0 || peaks.is_empty() {
            return Ok(Vec::new());
        }
        let freqs =
            compute_fault_frequencies(asset.rated_rpm, &asset.bearing, asset.gear_tooth_count)?;
        let mut candidates = vec![
            (
                BearingFaultKind::OuterRaceBpfo,
                freqs.bpfo_hz,
                max_harmonics,
            ),
            (
                BearingFaultKind::InnerRaceBpfi,
                freqs.bpfi_hz,
                max_harmonics,
            ),
            (BearingFaultKind::BallSpinBsf, freqs.bsf_hz, max_harmonics),
            (BearingFaultKind::CageTrainFtf, freqs.ftf_hz, max_harmonics),
            (BearingFaultKind::ShaftUnbalance1x, freqs.shaft_hz, 1),
            (
                BearingFaultKind::ShaftMisalignment2x,
                freqs.shaft_hz * 2.0,
                1,
            ),
        ];
        if let Some(gmf_hz) = freqs.gmf_hz {
            candidates.push((BearingFaultKind::GearMeshGmf, gmf_hz, max_harmonics));
        }

        let mut matches = Vec::new();
        for (fault_kind, base_hz, order_limit) in candidates {
            for order in 1..=order_limit {
                let expected_hz = base_hz * f64::from(order);
                if !expected_hz.is_finite() || expected_hz <= 0.0 {
                    continue;
                }
                for peak in peaks {
                    if !peak.frequency_hz.is_finite()
                        || peak.frequency_hz <= 0.0
                        || !peak.amplitude_dbfs.is_finite()
                    {
                        continue;
                    }
                    let error_pct = ((peak.frequency_hz - expected_hz).abs() / expected_hz) * 100.0;
                    if error_pct <= asset.harmonic_tolerance_pct {
                        matches.push(FaultPeakMatch {
                            asset_id: asset.asset_id.clone(),
                            fault_kind,
                            harmonic_order: order,
                            expected_hz,
                            observed_hz: peak.frequency_hz,
                            error_pct,
                            amplitude_dbfs: peak.amplitude_dbfs,
                        });
                    }
                }
            }
        }

        matches.sort_by(|left, right| {
            left.fault_kind
                .cmp(&right.fault_kind)
                .then_with(|| left.harmonic_order.cmp(&right.harmonic_order))
                .then_with(|| left.error_pct.total_cmp(&right.error_pct))
                .then_with(|| left.observed_hz.total_cmp(&right.observed_hz))
        });
        Ok(matches)
    }
}
