use crate::podcast_studio::error::PodcastStudioError;
use crate::podcast_studio::types::{
    DialogueCutSegment, NonDestructiveEditList, PodcastStudioDocument, SilenceCutWindow,
};

impl NonDestructiveEditList {
    pub fn identity(source_duration_ms: u64) -> Self {
        if source_duration_ms == 0 {
            return Self::default();
        }
        Self {
            source_duration_ms,
            edited_duration_ms: source_duration_ms,
            segments: vec![DialogueCutSegment {
                source_start_ms: 0,
                source_end_ms: source_duration_ms,
                edited_start_ms: 0,
                edited_end_ms: source_duration_ms,
                fade_in_ms: 0,
                fade_out_ms: 0,
            }],
        }
    }

    pub const fn saved_duration_ms(&self) -> u64 {
        self.source_duration_ms
            .saturating_sub(self.edited_duration_ms)
    }

    pub fn validate(&self) -> Result<(), PodcastStudioError> {
        if self.edited_duration_ms > self.source_duration_ms {
            return Err(PodcastStudioError::InvalidEditList {
                reason: format!(
                    "剪辑后时长 {}ms 不能大于源时长 {}ms",
                    self.edited_duration_ms, self.source_duration_ms
                ),
            });
        }
        if self.segments.is_empty() {
            if self.edited_duration_ms != 0 {
                return Err(PodcastStudioError::InvalidEditList {
                    reason: "空分段列表对应的剪辑后时长必须为 0 毫秒".to_string(),
                });
            }
            return Ok(());
        }

        let mut expected_edited_start = 0_u64;
        let mut prev_source_end = 0_u64;

        for (index, seg) in self.segments.iter().enumerate() {
            if seg.source_start_ms >= seg.source_end_ms {
                return Err(PodcastStudioError::InvalidEditList {
                    reason: format!("分段 #{index} 源起止时间无效"),
                });
            }
            if seg.source_end_ms > self.source_duration_ms {
                return Err(PodcastStudioError::InvalidEditList {
                    reason: format!("分段 #{index} 超出源总时长"),
                });
            }
            if index > 0 && seg.source_start_ms < prev_source_end {
                return Err(PodcastStudioError::InvalidEditList {
                    reason: format!("分段 #{index} 源时间与前一段重叠或乱序"),
                });
            }
            let src_len = seg.source_end_ms - seg.source_start_ms;
            let edited_len = seg.edited_end_ms.saturating_sub(seg.edited_start_ms);
            if seg.edited_start_ms != expected_edited_start || edited_len != src_len {
                return Err(PodcastStudioError::InvalidEditList {
                    reason: format!("分段 #{index} 剪辑时间轴不连续或长度不匹配"),
                });
            }
            prev_source_end = seg.source_end_ms;
            expected_edited_start = seg.edited_end_ms;
        }

        if expected_edited_start != self.edited_duration_ms {
            return Err(PodcastStudioError::InvalidEditList {
                reason: format!(
                    "分段累计时长 {expected_edited_start}ms 与声明剪辑时长 {}ms 不一致",
                    self.edited_duration_ms
                ),
            });
        }
        Ok(())
    }

    pub fn map_source_to_edited_ms(&self, source_ms: u64) -> u64 {
        if self.segments.is_empty() {
            return 0;
        }
        for seg in &self.segments {
            if source_ms <= seg.source_start_ms {
                return seg.edited_start_ms;
            }
            if source_ms <= seg.source_end_ms {
                return seg
                    .edited_start_ms
                    .saturating_add(source_ms - seg.source_start_ms);
            }
        }
        self.edited_duration_ms
    }

    pub fn map_edited_to_source_ms(&self, edited_ms: u64) -> u64 {
        let Some(last) = self.segments.last() else {
            return 0;
        };
        for seg in &self.segments {
            if edited_ms < seg.edited_end_ms {
                return seg
                    .source_start_ms
                    .saturating_add(edited_ms.saturating_sub(seg.edited_start_ms));
            }
        }
        last.source_end_ms
    }
}

pub fn build_edit_list_from_cuts(
    source_duration_ms: u64,
    cuts: &[SilenceCutWindow],
    crossfade_ms: u16,
) -> Result<NonDestructiveEditList, PodcastStudioError> {
    let mut prev_end = 0_u64;
    for (index, cut) in cuts.iter().enumerate() {
        if cut.start_ms >= cut.end_ms || cut.end_ms > source_duration_ms {
            return Err(PodcastStudioError::InvalidSilenceCutWindow {
                index,
                start_ms: cut.start_ms,
                end_ms: cut.end_ms,
                source_duration_ms,
            });
        }
        if index > 0 && cut.start_ms < prev_end {
            return Err(PodcastStudioError::OverlappingSilenceCutWindows {
                prev_end_ms: prev_end,
                next_start_ms: cut.start_ms,
            });
        }
        prev_end = cut.end_ms;
    }

    if source_duration_ms == 0 {
        return Ok(NonDestructiveEditList::default());
    }

    let mut segments = Vec::new();
    let mut src_cursor = 0_u64;
    let mut edited_cursor = 0_u64;

    for cut in cuts.iter().filter(|window| !window.exempt) {
        if cut.start_ms > src_cursor {
            let len = cut.start_ms - src_cursor;
            segments.push(DialogueCutSegment {
                source_start_ms: src_cursor,
                source_end_ms: cut.start_ms,
                edited_start_ms: edited_cursor,
                edited_end_ms: edited_cursor.saturating_add(len),
                fade_in_ms: 0,
                fade_out_ms: 0,
            });
            edited_cursor = edited_cursor.saturating_add(len);
        }
        src_cursor = cut.end_ms;
    }

    if src_cursor < source_duration_ms {
        let len = source_duration_ms - src_cursor;
        segments.push(DialogueCutSegment {
            source_start_ms: src_cursor,
            source_end_ms: source_duration_ms,
            edited_start_ms: edited_cursor,
            edited_end_ms: edited_cursor.saturating_add(len),
            fade_in_ms: 0,
            fade_out_ms: 0,
        });
        edited_cursor = edited_cursor.saturating_add(len);
    }

    let seg_count = segments.len();
    for (idx, seg) in segments.iter_mut().enumerate() {
        let half_len = (seg.duration_ms() / 2).min(u64::from(u16::MAX)) as u16;
        let clamped_fade = crossfade_ms.min(half_len);
        if idx > 0 {
            seg.fade_in_ms = clamped_fade;
        }
        if idx + 1 < seg_count {
            seg.fade_out_ms = clamped_fade;
        }
    }

    let edit_list = NonDestructiveEditList {
        source_duration_ms,
        edited_duration_ms: edited_cursor,
        segments,
    };
    edit_list.validate()?;
    Ok(edit_list)
}

impl PodcastStudioDocument {
    pub fn apply_silence_trim_plan(
        &mut self,
        cuts: &[SilenceCutWindow],
    ) -> Result<NonDestructiveEditList, PodcastStudioError> {
        self.trim_rule.validate()?;
        let source_duration_ms = if self.edit_list.source_duration_ms > 0 {
            self.edit_list.source_duration_ms
        } else {
            self.chapters
                .iter()
                .map(|chapter| chapter.end_ms)
                .max()
                .unwrap_or(0)
        };
        let edit_list =
            build_edit_list_from_cuts(source_duration_ms, cuts, self.trim_rule.crossfade_ms)?;
        self.edit_list = edit_list.clone();
        Ok(edit_list)
    }
}
