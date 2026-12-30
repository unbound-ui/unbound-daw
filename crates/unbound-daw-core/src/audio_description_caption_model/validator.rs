use std::collections::{BTreeMap, BTreeSet};

use super::error::AdCaptionModelError;
use super::types::{
    AudioDescriptionCaptionProject, CaptionComplianceReport, CaptionCueEntry, CaptionTrackKind,
    CueComplianceIssue, CueComplianceIssueKind,
};

pub fn compute_cue_cps(text: &str, duration_ms: u64) -> f32 {
    if duration_ms == 0 {
        return 0.0;
    }
    let char_count = text.trim().chars().count();
    let duration_sec = duration_ms as f64 / 1000.0;
    (char_count as f64 / duration_sec) as f32
}

impl AudioDescriptionCaptionProject {
    pub fn evaluate_compliance(&self) -> Result<CaptionComplianceReport, AdCaptionModelError> {
        self.policy.validate()?;

        let mut issues = Vec::new();
        let mut non_compliant_ids = BTreeSet::new();
        let mut by_track: BTreeMap<CaptionTrackKind, Vec<&CaptionCueEntry>> = BTreeMap::new();
        let mut peak_cps = 0.0_f32;

        for cue in self.cues.values() {
            let duration_ms = cue.end_ms.saturating_sub(cue.start_ms);
            let cps = compute_cue_cps(&cue.text, duration_ms);
            if cps > peak_cps {
                peak_cps = cps;
            }

            if cue.text.trim().is_empty() {
                non_compliant_ids.insert(cue.cue_id);
                issues.push(CueComplianceIssue {
                    cue_id: cue.cue_id,
                    kind: CueComplianceIssueKind::EmptyCueText,
                    measured_value: 0.0,
                    limit_value: 1.0,
                });
            }

            if self.policy.require_speaker_for_sdh
                && cue.track_kind == CaptionTrackKind::SdhCaption
                && cue.speaker_id.trim().is_empty()
            {
                non_compliant_ids.insert(cue.cue_id);
                issues.push(CueComplianceIssue {
                    cue_id: cue.cue_id,
                    kind: CueComplianceIssueKind::MissingSpeakerLabel,
                    measured_value: 0.0,
                    limit_value: 1.0,
                });
            }

            if duration_ms < u64::from(self.policy.min_duration_ms) {
                non_compliant_ids.insert(cue.cue_id);
                issues.push(CueComplianceIssue {
                    cue_id: cue.cue_id,
                    kind: CueComplianceIssueKind::DurationTooShort,
                    measured_value: duration_ms as f32,
                    limit_value: self.policy.min_duration_ms as f32,
                });
            }

            if duration_ms > u64::from(self.policy.max_duration_ms) {
                non_compliant_ids.insert(cue.cue_id);
                issues.push(CueComplianceIssue {
                    cue_id: cue.cue_id,
                    kind: CueComplianceIssueKind::DurationTooLong,
                    measured_value: duration_ms as f32,
                    limit_value: self.policy.max_duration_ms as f32,
                });
            }

            if cps > self.policy.max_chars_per_sec {
                non_compliant_ids.insert(cue.cue_id);
                issues.push(CueComplianceIssue {
                    cue_id: cue.cue_id,
                    kind: CueComplianceIssueKind::ExceedsMaxCps,
                    measured_value: cps,
                    limit_value: self.policy.max_chars_per_sec,
                });
            }

            by_track.entry(cue.track_kind).or_default().push(cue);
        }

        for entries in by_track.values_mut() {
            entries.sort_by_key(|cue| (cue.start_ms, cue.end_ms, cue.cue_id));
            for pair in entries.windows(2) {
                let prev = pair[0];
                let next = pair[1];
                if next.start_ms < prev.end_ms {
                    if !self.policy.allow_same_track_overlap {
                        non_compliant_ids.insert(prev.cue_id);
                        issues.push(CueComplianceIssue {
                            cue_id: prev.cue_id,
                            kind: CueComplianceIssueKind::OverlapWithNextCue,
                            measured_value: (prev.end_ms - next.start_ms) as f32,
                            limit_value: 0.0,
                        });
                    }
                } else {
                    let gap_ms = next.start_ms - prev.end_ms;
                    if gap_ms < u64::from(self.policy.min_gap_ms) {
                        non_compliant_ids.insert(prev.cue_id);
                        issues.push(CueComplianceIssue {
                            cue_id: prev.cue_id,
                            kind: CueComplianceIssueKind::InsufficientGap,
                            measured_value: gap_ms as f32,
                            limit_value: self.policy.min_gap_ms as f32,
                        });
                    }
                }
            }
        }

        let total_cues = self.cues.len();
        let compliant_cues = total_cues.saturating_sub(non_compliant_ids.len());

        Ok(CaptionComplianceReport {
            total_cues,
            compliant_cues,
            peak_cps,
            issues,
        })
    }
}
