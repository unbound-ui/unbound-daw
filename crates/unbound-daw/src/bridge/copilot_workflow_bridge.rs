use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const MAX_UNDO_STACK_DEPTH: usize = 32;
pub const MAX_AUDIT_LOG_ENTRIES: usize = 64;
pub const DEFAULT_CONFIRM_PHRASE_ZH: &str = "确认执行高风险操作";
pub const HARD_PEAK_CEILING_DBTP: f64 = -0.1;
pub const SOFT_LUFS_CEILING_DB: f64 = -9.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActionRiskLevel {
    Low,
    Medium,
    High,
}

impl ActionRiskLevel {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低风险",
            Self::Medium => "中风险",
            Self::High => "高风险",
        }
    }

    #[must_use]
    pub const fn requires_confirmation(self) -> bool {
        matches!(self, Self::High)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CopilotIntent {
    MixDeMask,
    LoudnessBalance,
    PanAndPhase,
    DynamicsCompress,
    GenerateAccompaniment,
    TrackCleanup,
    ProjectReset,
    BatchOverwriteExport,
}

impl CopilotIntent {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::MixDeMask => "频谱去掩蔽与均衡优化",
            Self::LoudnessBalance => "响度与角色平衡",
            Self::PanAndPhase => "声像分布与低频相位校准",
            Self::DynamicsCompress => "动态控制与压限优化",
            Self::GenerateAccompaniment => "多轨协同伴奏生成",
            Self::TrackCleanup => "轨道清理与删除",
            Self::ProjectReset => "工程重置与清空",
            Self::BatchOverwriteExport => "批量覆盖导出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SandboxSlot {
    Baseline,
    ProposalA,
    ProposalB,
    ProposalC,
}

impl SandboxSlot {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Baseline => "原曲基线",
            Self::ProposalA => "方案 A",
            Self::ProposalB => "方案 B",
            Self::ProposalC => "方案 C",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanDraftState {
    Draft,
    Previewed,
    AwaitingConfirmation,
    Confirmed,
    Applied,
    RolledBack,
    Discarded,
}

impl PlanDraftState {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::Previewed => "已预览",
            Self::AwaitingConfirmation => "待二次确认",
            Self::Confirmed => "已确认",
            Self::Applied => "已应用",
            Self::RolledBack => "已回滚",
            Self::Discarded => "已丢弃",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxParamDiff {
    pub param_key: String,
    pub track_name: String,
    pub parameter_label_zh: String,
    pub before_value_zh: String,
    pub after_value_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopilotPlanStep {
    pub step_id: u64,
    pub track_name: String,
    pub action_label_zh: String,
    pub detail_zh: String,
    pub risk_level: ActionRiskLevel,
    pub depends_on_steps: Vec<u64>,
    pub param_diffs: Vec<SandboxParamDiff>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CopilotPlanDraft {
    pub plan_id: u64,
    pub instruction: String,
    pub intent: CopilotIntent,
    pub summary_zh: String,
    pub steps: Vec<CopilotPlanStep>,
    pub overall_risk: ActionRiskLevel,
    pub requires_confirmation: bool,
    pub confirmation_prompt_zh: Option<String>,
    pub estimated_lufs_delta_db: f64,
    pub estimated_true_peak_dbtp: f64,
    pub estimated_masking_reduction_pct: f64,
    pub state: PlanDraftState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxDiffEntry {
    pub step_id: u64,
    pub track_name: String,
    pub param_key: String,
    pub parameter_label_zh: String,
    pub before_value_zh: String,
    pub after_value_zh: String,
    pub risk_level: ActionRiskLevel,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SandboxPreviewSnapshot {
    pub plan_id: u64,
    pub slot: SandboxSlot,
    pub selected_step_ids: BTreeSet<u64>,
    pub diffs: Vec<SandboxDiffEntry>,
    pub hard_gate_blocked: bool,
    pub hard_gate_reason_zh: Option<String>,
    pub soft_warning_zh: Option<String>,
    pub acoustic_summary_zh: String,
    pub confirmed_high_risk: bool,
    pub confirmation_phrase_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionSyncReport {
    pub step_id: u64,
    pub selected: bool,
    pub auto_selected_deps: Vec<u64>,
    pub auto_deselected_dependents: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoCheckpoint {
    pub checkpoint_id: u64,
    pub plan_id: u64,
    pub label_zh: String,
    pub previous_params: BTreeMap<String, String>,
    pub applied_step_ids: Vec<u64>,
    pub applied_revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyOutcome {
    pub plan_id: u64,
    pub checkpoint_id: u64,
    pub new_revision: u64,
    pub applied_step_count: usize,
    pub applied_diff_count: usize,
    pub gate_warning_acknowledged: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackOutcome {
    pub checkpoint_id: u64,
    pub plan_id: u64,
    pub restored_revision: u64,
    pub restored_param_count: usize,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLogEntry {
    pub sequence: u64,
    pub action_zh: String,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopilotBridgeError {
    EmptyInstruction,
    UnrecognizedInstruction(String),
    NoActivePreview,
    StepNotFound(u64),
    NoStepsSelected,
    HardGateBlocked(String),
    SoftWarningUnacknowledged(String),
    ConfirmationRequired(String),
    ConfirmationMismatch,
    NothingToUndo,
}

impl CopilotBridgeError {
    #[must_use]
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyInstruction => {
                "指令内容不能为空，请输入具体的音乐制作操作需求。".to_string()
            }
            Self::UnrecognizedInstruction(text) => {
                format!(
                    "暂未识别指令“{text}”，请描述混音、去掩蔽、伴奏生成、声像、压缩或轨道管理需求。"
                )
            }
            Self::NoActivePreview => "当前没有待处理的变更沙盒预览。".to_string(),
            Self::StepNotFound(id) => format!("未找到编号为 {id} 的计划步骤。"),
            Self::NoStepsSelected => "至少需要勾选一项计划步骤后再应用变更。".to_string(),
            Self::HardGateBlocked(reason) => format!("触发声学硬安全门禁，已阻止应用：{reason}"),
            Self::SoftWarningUnacknowledged(reason) => {
                format!("存在声学软告警，需要显式确认后方可应用：{reason}")
            }
            Self::ConfirmationRequired(prompt) => {
                format!("包含高风险操作，请先完成二次确认：{prompt}")
            }
            Self::ConfirmationMismatch => "确认口令不匹配，高风险操作门禁保持锁定。".to_string(),
            Self::NothingToUndo => "撤销回滚栈为空，没有可撤销的已应用变更。".to_string(),
        }
    }
}

pub struct CopilotWorkflowBridge {
    next_plan_id: u64,
    next_checkpoint_id: u64,
    next_audit_seq: u64,
    project_revision: u64,
    current_params: BTreeMap<String, String>,
    active_draft: Option<CopilotPlanDraft>,
    active_preview: Option<SandboxPreviewSnapshot>,
    undo_stack: Vec<UndoCheckpoint>,
    audit_log: VecDeque<AuditLogEntry>,
}

impl Default for CopilotWorkflowBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl CopilotWorkflowBridge {
    #[must_use]
    pub fn new() -> Self {
        let mut current_params = BTreeMap::new();
        current_params.insert("bass.eq_80hz_db".to_string(), "0.0 dB".to_string());
        current_params.insert("bass.eq_node".to_string(), "未挂载".to_string());
        current_params.insert("vocal.comp_ratio".to_string(), "1.0:1".to_string());
        current_params.insert("vocal.comp_threshold_db".to_string(), "0.0 dB".to_string());
        current_params.insert("guitar.pan".to_string(), "居中".to_string());
        current_params.insert("keys.pan".to_string(), "居中".to_string());
        current_params.insert("master.target_lufs".to_string(), "-18.0 LUFS".to_string());
        current_params.insert("accomp.drums".to_string(), "未生成".to_string());
        current_params.insert("accomp.bass".to_string(), "未生成".to_string());
        current_params.insert("accomp.harmony".to_string(), "未生成".to_string());
        current_params.insert("track.spare_audio.state".to_string(), "保留".to_string());
        current_params.insert("project.state".to_string(), "正常".to_string());
        current_params.insert("export.target_mode".to_string(), "另存副本".to_string());

        Self {
            next_plan_id: 1,
            next_checkpoint_id: 1,
            next_audit_seq: 1,
            project_revision: 1,
            current_params,
            active_draft: None,
            active_preview: None,
            undo_stack: Vec::new(),
            audit_log: VecDeque::new(),
        }
    }

    #[must_use]
    pub fn project_revision(&self) -> u64 {
        self.project_revision
    }

    #[must_use]
    pub fn param_value(&self, key: &str) -> Option<&str> {
        self.current_params.get(key).map(String::as_str)
    }

    #[must_use]
    pub fn current_params(&self) -> &BTreeMap<String, String> {
        &self.current_params
    }

    #[must_use]
    pub fn active_draft(&self) -> Option<&CopilotPlanDraft> {
        self.active_draft.as_ref()
    }

    #[must_use]
    pub fn active_preview(&self) -> Option<&SandboxPreviewSnapshot> {
        self.active_preview.as_ref()
    }

    #[must_use]
    pub fn undo_stack_len(&self) -> usize {
        self.undo_stack.len()
    }

    #[must_use]
    pub fn audit_log(&self) -> &VecDeque<AuditLogEntry> {
        &self.audit_log
    }

    pub fn parse_instruction(
        &mut self,
        raw_instruction: &str,
    ) -> Result<CopilotPlanDraft, CopilotBridgeError> {
        let instruction = raw_instruction.trim();
        if instruction.is_empty() {
            return Err(CopilotBridgeError::EmptyInstruction);
        }

        let intent = classify_intent(instruction)?;
        let plan_id = self.next_plan_id;
        self.next_plan_id = self.next_plan_id.saturating_add(1);

        let draft = build_draft_for_intent(plan_id, instruction, intent, &self.current_params);
        self.record_audit(
            "解析指令计划",
            format!(
                "计划 #{plan_id}：{}（{}）",
                draft.intent.label_zh(),
                draft.overall_risk.label_zh()
            ),
        );
        self.active_draft = Some(draft.clone());
        Ok(draft)
    }

    pub fn stage_plan_preview(
        &mut self,
        slot: SandboxSlot,
    ) -> Result<SandboxPreviewSnapshot, CopilotBridgeError> {
        let draft = self
            .active_draft
            .as_mut()
            .ok_or(CopilotBridgeError::NoActivePreview)?;

        let mut selected_step_ids = BTreeSet::new();
        let mut diffs = Vec::new();
        let mut has_high_risk = false;

        for step in &draft.steps {
            selected_step_ids.insert(step.step_id);
            if step.risk_level.requires_confirmation() {
                has_high_risk = true;
            }
            for item in &step.param_diffs {
                diffs.push(SandboxDiffEntry {
                    step_id: step.step_id,
                    track_name: item.track_name.clone(),
                    param_key: item.param_key.clone(),
                    parameter_label_zh: item.parameter_label_zh.clone(),
                    before_value_zh: item.before_value_zh.clone(),
                    after_value_zh: item.after_value_zh.clone(),
                    risk_level: step.risk_level,
                    selected: true,
                });
            }
        }

        let hard_gate_reason_zh = if !draft.estimated_true_peak_dbtp.is_finite()
            || !draft.estimated_lufs_delta_db.is_finite()
        {
            Some("检测到无效声学数值，禁止写入工程。".to_string())
        } else if draft.estimated_true_peak_dbtp > HARD_PEAK_CEILING_DBTP {
            Some(format!(
                "预估真峰值 {:.1} dBTP 高于安全上限 {:.1} dBTP，存在削波爆音风险。",
                draft.estimated_true_peak_dbtp, HARD_PEAK_CEILING_DBTP
            ))
        } else {
            None
        };

        let projected_lufs = parse_lufs_value(
            self.current_params
                .get("master.target_lufs")
                .map(String::as_str)
                .unwrap_or("-18.0 LUFS"),
        ) + draft.estimated_lufs_delta_db;

        let soft_warning_zh =
            if hard_gate_reason_zh.is_none() && projected_lufs > SOFT_LUFS_CEILING_DB {
                Some(format!(
                    "预估目标响度为 {:.1} LUFS，略高于流媒体常见建议值，请人工复核。",
                    projected_lufs
                ))
            } else {
                None
            };

        let hard_gate_blocked = hard_gate_reason_zh.is_some();
        let acoustic_summary_zh = format!(
            "槽位：{} | 预估响度变化：{:+.1} dB | 预估真峰值：{:.1} dBTP | 掩蔽改善：{:.0}%",
            slot.label_zh(),
            draft.estimated_lufs_delta_db,
            draft.estimated_true_peak_dbtp,
            draft.estimated_masking_reduction_pct
        );

        let confirmation_phrase_zh = if has_high_risk {
            draft.state = PlanDraftState::AwaitingConfirmation;
            Some(DEFAULT_CONFIRM_PHRASE_ZH.to_string())
        } else {
            draft.state = PlanDraftState::Previewed;
            None
        };

        let preview = SandboxPreviewSnapshot {
            plan_id: draft.plan_id,
            slot,
            selected_step_ids,
            diffs,
            hard_gate_blocked,
            hard_gate_reason_zh,
            soft_warning_zh,
            acoustic_summary_zh,
            confirmed_high_risk: false,
            confirmation_phrase_zh,
        };

        self.record_audit(
            "生成沙盒预览",
            format!("计划 #{} 已挂载至{}", preview.plan_id, slot.label_zh()),
        );
        self.active_preview = Some(preview.clone());
        Ok(preview)
    }

    pub fn plan_and_preview(
        &mut self,
        raw_instruction: &str,
        slot: SandboxSlot,
    ) -> Result<SandboxPreviewSnapshot, CopilotBridgeError> {
        let _ = self.parse_instruction(raw_instruction)?;
        self.stage_plan_preview(slot)
    }

    pub fn select_audition_slot(
        &mut self,
        slot: SandboxSlot,
    ) -> Result<SandboxSlot, CopilotBridgeError> {
        let preview = self
            .active_preview
            .as_mut()
            .ok_or(CopilotBridgeError::NoActivePreview)?;
        preview.slot = slot;
        self.record_audit("切换试听槽位", format!("已切换至{}", slot.label_zh()));
        Ok(slot)
    }

    pub fn set_step_selected(
        &mut self,
        step_id: u64,
        selected: bool,
    ) -> Result<SelectionSyncReport, CopilotBridgeError> {
        let draft = self
            .active_draft
            .as_ref()
            .ok_or(CopilotBridgeError::NoActivePreview)?;
        let preview = self
            .active_preview
            .as_mut()
            .ok_or(CopilotBridgeError::NoActivePreview)?;

        if !draft.steps.iter().any(|s| s.step_id == step_id) {
            return Err(CopilotBridgeError::StepNotFound(step_id));
        }

        let mut auto_selected_deps = Vec::new();
        let mut auto_deselected_dependents = Vec::new();

        if selected {
            preview.selected_step_ids.insert(step_id);
            let mut queue = VecDeque::new();
            queue.push_back(step_id);
            while let Some(current) = queue.pop_front() {
                if let Some(step) = draft.steps.iter().find(|s| s.step_id == current) {
                    for &dep in &step.depends_on_steps {
                        if preview.selected_step_ids.insert(dep) {
                            auto_selected_deps.push(dep);
                            queue.push_back(dep);
                        }
                    }
                }
            }
        } else {
            preview.selected_step_ids.remove(&step_id);
            let mut queue = VecDeque::new();
            queue.push_back(step_id);
            while let Some(current) = queue.pop_front() {
                for step in &draft.steps {
                    if step.depends_on_steps.contains(&current)
                        && preview.selected_step_ids.remove(&step.step_id)
                    {
                        auto_deselected_dependents.push(step.step_id);
                        queue.push_back(step.step_id);
                    }
                }
            }
        }

        for diff in &mut preview.diffs {
            diff.selected = preview.selected_step_ids.contains(&diff.step_id);
        }

        self.record_audit(
            "更新局部勾选",
            format!(
                "步骤 #{step_id} 设为{}，自动连选 {} 项，自动取消 {} 项",
                if selected { "勾选" } else { "取消" },
                auto_selected_deps.len(),
                auto_deselected_dependents.len()
            ),
        );

        Ok(SelectionSyncReport {
            step_id,
            selected,
            auto_selected_deps,
            auto_deselected_dependents,
        })
    }

    pub fn inject_acoustic_gate_override(
        &mut self,
        estimated_true_peak_dbtp: f64,
        projected_lufs: f64,
    ) -> Result<(), CopilotBridgeError> {
        let preview = self
            .active_preview
            .as_mut()
            .ok_or(CopilotBridgeError::NoActivePreview)?;

        if !estimated_true_peak_dbtp.is_finite() || !projected_lufs.is_finite() {
            preview.hard_gate_blocked = true;
            preview.hard_gate_reason_zh = Some("检测到非有限声学指标，已硬拦截。".to_string());
            preview.soft_warning_zh = None;
            return Ok(());
        }

        if estimated_true_peak_dbtp > HARD_PEAK_CEILING_DBTP {
            preview.hard_gate_blocked = true;
            preview.hard_gate_reason_zh = Some(format!(
                "预估真峰值 {:.1} dBTP 超过安全上限 {:.1} dBTP，存在爆音风险。",
                estimated_true_peak_dbtp, HARD_PEAK_CEILING_DBTP
            ));
            preview.soft_warning_zh = None;
        } else {
            preview.hard_gate_blocked = false;
            preview.hard_gate_reason_zh = None;
            preview.soft_warning_zh = if projected_lufs > SOFT_LUFS_CEILING_DB {
                Some(format!(
                    "预估目标响度 {:.1} LUFS 高于建议上限 {:.1} LUFS，请确认是否继续。",
                    projected_lufs, SOFT_LUFS_CEILING_DB
                ))
            } else {
                None
            };
        }

        Ok(())
    }

    pub fn confirm_high_risk(&mut self, phrase: &str) -> Result<(), CopilotBridgeError> {
        let preview = self
            .active_preview
            .as_mut()
            .ok_or(CopilotBridgeError::NoActivePreview)?;
        let expected = preview
            .confirmation_phrase_zh
            .as_deref()
            .unwrap_or(DEFAULT_CONFIRM_PHRASE_ZH);
        if phrase.trim() != expected {
            return Err(CopilotBridgeError::ConfirmationMismatch);
        }
        let plan_id = preview.plan_id;
        preview.confirmed_high_risk = true;
        if let Some(draft) = self.active_draft.as_mut() {
            draft.state = PlanDraftState::Confirmed;
        }
        self.record_audit(
            "高风险二次确认",
            format!("计划 #{plan_id} 已通过二次确认门禁"),
        );
        Ok(())
    }

    pub fn apply_active_plan(
        &mut self,
        allow_soft_warning: bool,
    ) -> Result<ApplyOutcome, CopilotBridgeError> {
        let preview = self
            .active_preview
            .as_ref()
            .ok_or(CopilotBridgeError::NoActivePreview)?;

        if preview.selected_step_ids.is_empty() {
            return Err(CopilotBridgeError::NoStepsSelected);
        }

        if let Some(reason) = preview.hard_gate_reason_zh.as_deref()
            && preview.hard_gate_blocked
        {
            return Err(CopilotBridgeError::HardGateBlocked(reason.to_string()));
        }

        let selected_has_high_risk = preview
            .diffs
            .iter()
            .any(|d| d.selected && d.risk_level.requires_confirmation());

        if selected_has_high_risk && !preview.confirmed_high_risk {
            let prompt = self
                .active_draft
                .as_ref()
                .and_then(|d| d.confirmation_prompt_zh.clone())
                .unwrap_or_else(|| format!("请输入“{DEFAULT_CONFIRM_PHRASE_ZH}”以解锁高风险操作"));
            return Err(CopilotBridgeError::ConfirmationRequired(prompt));
        }

        let mut gate_warning_acknowledged = false;
        if let Some(warning) = preview.soft_warning_zh.as_deref() {
            if !allow_soft_warning {
                return Err(CopilotBridgeError::SoftWarningUnacknowledged(
                    warning.to_string(),
                ));
            }
            gate_warning_acknowledged = true;
        }

        let plan_id = preview.plan_id;
        let selected_step_ids: Vec<u64> = preview.selected_step_ids.iter().copied().collect();
        let selected_diffs: Vec<SandboxDiffEntry> = preview
            .diffs
            .iter()
            .filter(|d| d.selected)
            .cloned()
            .collect();

        let previous_params = self.current_params.clone();
        let label_zh = self
            .active_draft
            .as_ref()
            .map(|d| d.intent.label_zh().to_string())
            .unwrap_or_else(|| "副驾驶变更".to_string());

        for diff in &selected_diffs {
            self.current_params
                .insert(diff.param_key.clone(), diff.after_value_zh.clone());
        }

        self.project_revision = self.project_revision.saturating_add(1);
        let checkpoint_id = self.next_checkpoint_id;
        self.next_checkpoint_id = self.next_checkpoint_id.saturating_add(1);

        self.undo_stack.push(UndoCheckpoint {
            checkpoint_id,
            plan_id,
            label_zh: label_zh.clone(),
            previous_params,
            applied_step_ids: selected_step_ids.clone(),
            applied_revision: self.project_revision,
        });

        while self.undo_stack.len() > MAX_UNDO_STACK_DEPTH {
            self.undo_stack.remove(0);
        }

        if let Some(draft) = self.active_draft.as_mut() {
            draft.state = PlanDraftState::Applied;
        }
        self.active_preview = None;

        let summary_zh = format!(
            "已应用计划 #{plan_id}（{label_zh}），共 {} 项步骤、{} 项参数变更，当前工程版本 v{}。",
            selected_step_ids.len(),
            selected_diffs.len(),
            self.project_revision
        );
        self.record_audit("应用沙盒变更", summary_zh.clone());

        Ok(ApplyOutcome {
            plan_id,
            checkpoint_id,
            new_revision: self.project_revision,
            applied_step_count: selected_step_ids.len(),
            applied_diff_count: selected_diffs.len(),
            gate_warning_acknowledged,
            summary_zh,
        })
    }

    pub fn undo_last_apply(&mut self) -> Result<RollbackOutcome, CopilotBridgeError> {
        let checkpoint = self
            .undo_stack
            .pop()
            .ok_or(CopilotBridgeError::NothingToUndo)?;

        let restored_param_count = checkpoint.previous_params.len();
        self.current_params = checkpoint.previous_params;
        self.project_revision = self.project_revision.saturating_add(1);

        if let Some(draft) = self.active_draft.as_mut()
            && draft.plan_id == checkpoint.plan_id
        {
            draft.state = PlanDraftState::RolledBack;
        }

        let summary_zh = format!(
            "已单步撤销计划 #{}（{}），恢复 {} 项参数至基线快照，当前版本 v{}。",
            checkpoint.plan_id, checkpoint.label_zh, restored_param_count, self.project_revision
        );
        self.record_audit("单步撤销回滚", summary_zh.clone());

        Ok(RollbackOutcome {
            checkpoint_id: checkpoint.checkpoint_id,
            plan_id: checkpoint.plan_id,
            restored_revision: self.project_revision,
            restored_param_count,
            summary_zh,
        })
    }

    pub fn discard_preview(&mut self) -> Result<(), CopilotBridgeError> {
        if self.active_preview.is_none() && self.active_draft.is_none() {
            return Err(CopilotBridgeError::NoActivePreview);
        }
        let plan_id = self
            .active_preview
            .as_ref()
            .map(|p| p.plan_id)
            .or_else(|| self.active_draft.as_ref().map(|d| d.plan_id))
            .unwrap_or(0);
        self.active_preview = None;
        if let Some(draft) = self.active_draft.as_mut() {
            draft.state = PlanDraftState::Discarded;
        }
        self.record_audit(
            "丢弃沙盒预览",
            format!("已丢弃计划 #{plan_id}，工程保持不变"),
        );
        Ok(())
    }

    fn record_audit(&mut self, action_zh: &str, detail_zh: String) {
        let sequence = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push_back(AuditLogEntry {
            sequence,
            action_zh: action_zh.to_string(),
            detail_zh,
        });
        while self.audit_log.len() > MAX_AUDIT_LOG_ENTRIES {
            let _ = self.audit_log.pop_front();
        }
    }
}

fn classify_intent(instruction: &str) -> Result<CopilotIntent, CopilotBridgeError> {
    let lower = instruction.to_lowercase();
    if contains_any(
        instruction,
        &["清空工程", "重置工程", "恢复默认工程", "删除全部轨道"],
    ) || contains_any(&lower, &["reset project", "clear project"])
    {
        return Ok(CopilotIntent::ProjectReset);
    }
    if contains_any(instruction, &["覆盖导出", "批量覆盖", "强制覆盖"])
        || contains_any(&lower, &["overwrite export"])
    {
        return Ok(CopilotIntent::BatchOverwriteExport);
    }
    if contains_any(
        instruction,
        &["删除轨道", "清理轨道", "移除冗余轨道", "删掉轨道"],
    ) || contains_any(&lower, &["delete track", "remove track"])
    {
        return Ok(CopilotIntent::TrackCleanup);
    }
    if contains_any(
        instruction,
        &[
            "伴奏",
            "欧几里得",
            "鼓组",
            "写一段贝斯",
            "和弦进行",
            "生成节奏",
        ],
    ) || contains_any(&lower, &["accompaniment", "euclidean", "drum groove"])
    {
        return Ok(CopilotIntent::GenerateAccompaniment);
    }
    if contains_any(instruction, &["去掩蔽", "掩蔽", "均衡", "切槽", "混音医生"])
        || contains_any(&lower, &["de-mask", "demask", "masking", "eq"])
    {
        return Ok(CopilotIntent::MixDeMask);
    }
    if contains_any(instruction, &["声像", "相位", "居中", "拉宽", "低频单声道"])
        || contains_any(&lower, &["pan", "phase", "stereo"])
    {
        return Ok(CopilotIntent::PanAndPhase);
    }
    if contains_any(instruction, &["压缩", "压限", "动态", "波峰因数", "限制器"])
        || contains_any(&lower, &["compress", "limiter", "dynamics"])
    {
        return Ok(CopilotIntent::DynamicsCompress);
    }
    if contains_any(instruction, &["响度", "平衡", "母带", "lufs", "音量"])
        || contains_any(&lower, &["loudness", "balance", "master"])
    {
        return Ok(CopilotIntent::LoudnessBalance);
    }
    Err(CopilotBridgeError::UnrecognizedInstruction(
        instruction.to_string(),
    ))
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

fn current_param_or(params: &BTreeMap<String, String>, key: &str, fallback: &str) -> String {
    params
        .get(key)
        .cloned()
        .unwrap_or_else(|| fallback.to_string())
}

fn parse_lufs_value(text: &str) -> f64 {
    let trimmed = text
        .trim()
        .trim_end_matches("LUFS")
        .trim_end_matches("lufs")
        .trim();
    trimmed.parse::<f64>().unwrap_or(-18.0)
}

fn build_draft_for_intent(
    plan_id: u64,
    instruction: &str,
    intent: CopilotIntent,
    current_params: &BTreeMap<String, String>,
) -> CopilotPlanDraft {
    let (steps, estimated_lufs_delta_db, estimated_true_peak_dbtp, estimated_masking_reduction_pct) =
        match intent {
            CopilotIntent::MixDeMask => (
                vec![
                    CopilotPlanStep {
                        step_id: 1,
                        track_name: "贝斯".to_string(),
                        action_label_zh: "串联插入参数均衡器".to_string(),
                        detail_zh: "贝斯轨当前未挂载均衡器，先安全串联插入以支持精确切槽。"
                            .to_string(),
                        risk_level: ActionRiskLevel::Low,
                        depends_on_steps: Vec::new(),
                        param_diffs: vec![SandboxParamDiff {
                            param_key: "bass.eq_node".to_string(),
                            track_name: "贝斯".to_string(),
                            parameter_label_zh: "均衡器节点".to_string(),
                            before_value_zh: current_param_or(
                                current_params,
                                "bass.eq_node",
                                "未挂载",
                            ),
                            after_value_zh: "已挂载（参数均衡器）".to_string(),
                        }],
                    },
                    CopilotPlanStep {
                        step_id: 2,
                        track_name: "贝斯".to_string(),
                        action_label_zh: "80Hz 去掩蔽切槽".to_string(),
                        detail_zh: "在 80Hz 位置衰减 2.5 dB，缓解与底鼓的低频能量重叠。"
                            .to_string(),
                        risk_level: ActionRiskLevel::Low,
                        depends_on_steps: vec![1],
                        param_diffs: vec![SandboxParamDiff {
                            param_key: "bass.eq_80hz_db".to_string(),
                            track_name: "贝斯".to_string(),
                            parameter_label_zh: "80Hz 增益".to_string(),
                            before_value_zh: current_param_or(
                                current_params,
                                "bass.eq_80hz_db",
                                "0.0 dB",
                            ),
                            after_value_zh: "-2.5 dB".to_string(),
                        }],
                    },
                ],
                -0.4,
                -1.2,
                32.0,
            ),
            CopilotIntent::GenerateAccompaniment => (
                vec![
                    CopilotPlanStep {
                        step_id: 1,
                        track_name: "鼓组".to_string(),
                        action_label_zh: "生成欧几里得鼓组".to_string(),
                        detail_zh: "按 4/4 拍号生成确定性底鼓、军鼓与踩镲律动骨架。".to_string(),
                        risk_level: ActionRiskLevel::Low,
                        depends_on_steps: Vec::new(),
                        param_diffs: vec![SandboxParamDiff {
                            param_key: "accomp.drums".to_string(),
                            track_name: "鼓组".to_string(),
                            parameter_label_zh: "伴奏状态".to_string(),
                            before_value_zh: current_param_or(
                                current_params,
                                "accomp.drums",
                                "未生成",
                            ),
                            after_value_zh: "欧几里得律动（E(5,16)）".to_string(),
                        }],
                    },
                    CopilotPlanStep {
                        step_id: 2,
                        track_name: "贝斯".to_string(),
                        action_label_zh: "生成锁拍贝斯线".to_string(),
                        detail_zh: "对齐鼓组底鼓重拍，避免低频冲突与平行五八度违规。".to_string(),
                        risk_level: ActionRiskLevel::Low,
                        depends_on_steps: vec![1],
                        param_diffs: vec![SandboxParamDiff {
                            param_key: "accomp.bass".to_string(),
                            track_name: "贝斯".to_string(),
                            parameter_label_zh: "伴奏状态".to_string(),
                            before_value_zh: current_param_or(
                                current_params,
                                "accomp.bass",
                                "未生成",
                            ),
                            after_value_zh: "锁拍贝斯（对齐率 90%）".to_string(),
                        }],
                    },
                    CopilotPlanStep {
                        step_id: 3,
                        track_name: "和声".to_string(),
                        action_label_zh: "生成织体化和声铺底".to_string(),
                        detail_zh: "按平稳导音连接生成中高频切分和声织体。".to_string(),
                        risk_level: ActionRiskLevel::Low,
                        depends_on_steps: vec![2],
                        param_diffs: vec![SandboxParamDiff {
                            param_key: "accomp.harmony".to_string(),
                            track_name: "和声".to_string(),
                            parameter_label_zh: "伴奏状态".to_string(),
                            before_value_zh: current_param_or(
                                current_params,
                                "accomp.harmony",
                                "未生成",
                            ),
                            after_value_zh: "切分和声织体（C3 以上）".to_string(),
                        }],
                    },
                ],
                0.8,
                -1.4,
                14.0,
            ),
            CopilotIntent::PanAndPhase => (
                vec![CopilotPlanStep {
                    step_id: 1,
                    track_name: "吉他 / 键盘".to_string(),
                    action_label_zh: "镜像错位声像分布".to_string(),
                    detail_zh: "将吉他左偏 35%、键盘右偏 35%，释放中央人声声场。".to_string(),
                    risk_level: ActionRiskLevel::Medium,
                    depends_on_steps: Vec::new(),
                    param_diffs: vec![
                        SandboxParamDiff {
                            param_key: "guitar.pan".to_string(),
                            track_name: "吉他".to_string(),
                            parameter_label_zh: "声像位置".to_string(),
                            before_value_zh: current_param_or(current_params, "guitar.pan", "居中"),
                            after_value_zh: "左偏 35%".to_string(),
                        },
                        SandboxParamDiff {
                            param_key: "keys.pan".to_string(),
                            track_name: "键盘".to_string(),
                            parameter_label_zh: "声像位置".to_string(),
                            before_value_zh: current_param_or(current_params, "keys.pan", "居中"),
                            after_value_zh: "右偏 35%".to_string(),
                        },
                    ],
                }],
                0.0,
                -1.5,
                28.0,
            ),
            CopilotIntent::DynamicsCompress => (
                vec![CopilotPlanStep {
                    step_id: 1,
                    track_name: "人声".to_string(),
                    action_label_zh: "收敛人声动态起伏".to_string(),
                    detail_zh: "设置压缩比 3.0:1、阈值 -18.0 dB，提升人声清晰度。".to_string(),
                    risk_level: ActionRiskLevel::Medium,
                    depends_on_steps: Vec::new(),
                    param_diffs: vec![
                        SandboxParamDiff {
                            param_key: "vocal.comp_ratio".to_string(),
                            track_name: "人声".to_string(),
                            parameter_label_zh: "压缩比".to_string(),
                            before_value_zh: current_param_or(
                                current_params,
                                "vocal.comp_ratio",
                                "1.0:1",
                            ),
                            after_value_zh: "3.0:1".to_string(),
                        },
                        SandboxParamDiff {
                            param_key: "vocal.comp_threshold_db".to_string(),
                            track_name: "人声".to_string(),
                            parameter_label_zh: "压缩阈值".to_string(),
                            before_value_zh: current_param_or(
                                current_params,
                                "vocal.comp_threshold_db",
                                "0.0 dB",
                            ),
                            after_value_zh: "-18.0 dB".to_string(),
                        },
                    ],
                }],
                0.6,
                -1.1,
                18.0,
            ),
            CopilotIntent::LoudnessBalance => (
                vec![CopilotPlanStep {
                    step_id: 1,
                    track_name: "总输出母线".to_string(),
                    action_label_zh: "校准目标综合响度".to_string(),
                    detail_zh: "将母线目标响度调整至流媒体推荐标准 -14.0 LUFS。".to_string(),
                    risk_level: ActionRiskLevel::Low,
                    depends_on_steps: Vec::new(),
                    param_diffs: vec![SandboxParamDiff {
                        param_key: "master.target_lufs".to_string(),
                        track_name: "总输出母线".to_string(),
                        parameter_label_zh: "目标响度".to_string(),
                        before_value_zh: current_param_or(
                            current_params,
                            "master.target_lufs",
                            "-18.0 LUFS",
                        ),
                        after_value_zh: "-14.0 LUFS".to_string(),
                    }],
                }],
                4.0,
                -1.0,
                6.0,
            ),
            CopilotIntent::TrackCleanup => (
                vec![CopilotPlanStep {
                    step_id: 1,
                    track_name: "备用音频轨".to_string(),
                    action_label_zh: "删除备用音频轨道".to_string(),
                    detail_zh: "将移除备用音频轨上的全部片段与效果器链，属于高风险操作。"
                        .to_string(),
                    risk_level: ActionRiskLevel::High,
                    depends_on_steps: Vec::new(),
                    param_diffs: vec![SandboxParamDiff {
                        param_key: "track.spare_audio.state".to_string(),
                        track_name: "备用音频轨".to_string(),
                        parameter_label_zh: "轨道状态".to_string(),
                        before_value_zh: current_param_or(
                            current_params,
                            "track.spare_audio.state",
                            "保留",
                        ),
                        after_value_zh: "已删除".to_string(),
                    }],
                }],
                0.0,
                -1.6,
                0.0,
            ),
            CopilotIntent::ProjectReset => (
                vec![CopilotPlanStep {
                    step_id: 1,
                    track_name: "当前工程".to_string(),
                    action_label_zh: "清空并重置工程状态".to_string(),
                    detail_zh: "清空现有编曲与混音调整并恢复初始空白模板，需二次确认。".to_string(),
                    risk_level: ActionRiskLevel::High,
                    depends_on_steps: Vec::new(),
                    param_diffs: vec![SandboxParamDiff {
                        param_key: "project.state".to_string(),
                        track_name: "当前工程".to_string(),
                        parameter_label_zh: "工程状态".to_string(),
                        before_value_zh: current_param_or(current_params, "project.state", "正常"),
                        after_value_zh: "已重置".to_string(),
                    }],
                }],
                0.0,
                -2.0,
                0.0,
            ),
            CopilotIntent::BatchOverwriteExport => (
                vec![CopilotPlanStep {
                    step_id: 1,
                    track_name: "导出管线".to_string(),
                    action_label_zh: "启用覆盖导出模式".to_string(),
                    detail_zh: "将直接覆盖目标目录中已有的同名音频成品文件，需二次确认。"
                        .to_string(),
                    risk_level: ActionRiskLevel::High,
                    depends_on_steps: Vec::new(),
                    param_diffs: vec![SandboxParamDiff {
                        param_key: "export.target_mode".to_string(),
                        track_name: "导出管线".to_string(),
                        parameter_label_zh: "导出写入策略".to_string(),
                        before_value_zh: current_param_or(
                            current_params,
                            "export.target_mode",
                            "另存副本",
                        ),
                        after_value_zh: "覆盖原文件".to_string(),
                    }],
                }],
                0.0,
                -1.0,
                0.0,
            ),
        };

    let overall_risk = steps
        .iter()
        .map(|s| s.risk_level)
        .max()
        .unwrap_or(ActionRiskLevel::Low);
    let requires_confirmation = overall_risk.requires_confirmation();
    let confirmation_prompt_zh = if requires_confirmation {
        Some(format!(
            "该操作涉及{}，请输入“{DEFAULT_CONFIRM_PHRASE_ZH}”完成二次确认。",
            intent.label_zh()
        ))
    } else {
        None
    };

    let summary_zh = format!(
        "已解析为“{}”，共生成 {} 个步骤，风险等级：{}。",
        intent.label_zh(),
        steps.len(),
        overall_risk.label_zh()
    );

    CopilotPlanDraft {
        plan_id,
        instruction: instruction.to_string(),
        intent,
        summary_zh,
        steps,
        overall_risk,
        requires_confirmation,
        confirmation_prompt_zh,
        estimated_lufs_delta_db,
        estimated_true_peak_dbtp,
        estimated_masking_reduction_pct,
        state: PlanDraftState::Draft,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mix_demask_instruction_builds_low_risk_draft() {
        let mut bridge = CopilotWorkflowBridge::new();
        let draft = bridge.parse_instruction("请帮我做底鼓和贝斯的低频去掩蔽优化");
        assert!(draft.is_ok());
        if let Ok(draft) = draft {
            assert_eq!(draft.intent, CopilotIntent::MixDeMask);
            assert_eq!(draft.overall_risk, ActionRiskLevel::Low);
            assert!(!draft.requires_confirmation);
            assert_eq!(draft.steps.len(), 2);
            assert_eq!(draft.steps[1].depends_on_steps, vec![1]);
            assert!(draft.summary_zh.contains("频谱去掩蔽与均衡优化"));
        }
    }

    #[test]
    fn parse_accompaniment_instruction_builds_three_step_ensemble() {
        let mut bridge = CopilotWorkflowBridge::new();
        let draft = bridge.parse_instruction("生成一段欧几里得鼓组、贝斯与和声伴奏");
        assert!(draft.is_ok());
        if let Ok(draft) = draft {
            assert_eq!(draft.intent, CopilotIntent::GenerateAccompaniment);
            assert_eq!(draft.steps.len(), 3);
            assert_eq!(draft.steps[0].track_name, "鼓组");
            assert_eq!(draft.steps[1].track_name, "贝斯");
            assert_eq!(draft.steps[2].track_name, "和声");
            assert_eq!(draft.steps[2].depends_on_steps, vec![2]);
        }
    }

    #[test]
    fn parse_empty_and_unknown_instruction_rejected() {
        let mut bridge = CopilotWorkflowBridge::new();
        assert_eq!(
            bridge.parse_instruction("   "),
            Err(CopilotBridgeError::EmptyInstruction)
        );
        let unknown = bridge.parse_instruction("帮我订一杯热咖啡");
        assert!(matches!(
            unknown,
            Err(CopilotBridgeError::UnrecognizedInstruction(_))
        ));
    }

    #[test]
    fn high_risk_instruction_triggers_confirmation_gate() {
        let mut bridge = CopilotWorkflowBridge::new();
        let preview = bridge.plan_and_preview("删除轨道上的备用音频轨", SandboxSlot::ProposalA);
        assert!(preview.is_ok());
        if let Ok(preview) = preview {
            assert!(!preview.confirmed_high_risk);
            assert_eq!(
                preview.confirmation_phrase_zh.as_deref(),
                Some(DEFAULT_CONFIRM_PHRASE_ZH)
            );
        }
        let blocked = bridge.apply_active_plan(false);
        assert!(matches!(
            blocked,
            Err(CopilotBridgeError::ConfirmationRequired(_))
        ));
        assert_eq!(bridge.param_value("track.spare_audio.state"), Some("保留"));
    }

    #[test]
    fn wrong_confirmation_phrase_keeps_gate_locked() {
        let mut bridge = CopilotWorkflowBridge::new();
        assert!(
            bridge
                .plan_and_preview("清空工程并恢复默认", SandboxSlot::ProposalB)
                .is_ok()
        );
        assert_eq!(
            bridge.confirm_high_risk("随便确认一下"),
            Err(CopilotBridgeError::ConfirmationMismatch)
        );
        assert!(matches!(
            bridge.apply_active_plan(false),
            Err(CopilotBridgeError::ConfirmationRequired(_))
        ));
        assert!(bridge.confirm_high_risk(DEFAULT_CONFIRM_PHRASE_ZH).is_ok());
        assert!(bridge.apply_active_plan(false).is_ok());
        assert_eq!(bridge.param_value("project.state"), Some("已重置"));
    }

    #[test]
    fn partial_selection_auto_syncs_dependencies() {
        let mut bridge = CopilotWorkflowBridge::new();
        assert!(
            bridge
                .plan_and_preview("生成一段欧几里得伴奏", SandboxSlot::ProposalA)
                .is_ok()
        );

        let deselect = bridge.set_step_selected(1, false);
        assert!(deselect.is_ok());
        if let Ok(report) = deselect {
            assert_eq!(report.auto_deselected_dependents, vec![2, 3]);
        }
        if let Some(preview) = bridge.active_preview() {
            assert!(preview.selected_step_ids.is_empty());
        }

        let reselect = bridge.set_step_selected(3, true);
        assert!(reselect.is_ok());
        if let Ok(report) = reselect {
            assert_eq!(report.auto_selected_deps, vec![2, 1]);
        }
        if let Some(preview) = bridge.active_preview() {
            assert_eq!(preview.selected_step_ids.len(), 3);
        }
    }

    #[test]
    fn sandbox_diff_preview_tracks_before_and_after_values() {
        let mut bridge = CopilotWorkflowBridge::new();
        let preview = bridge.plan_and_preview("优化吉他与键盘声像分布", SandboxSlot::ProposalA);
        assert!(preview.is_ok());
        if let Ok(preview) = preview {
            assert_eq!(preview.slot, SandboxSlot::ProposalA);
            assert_eq!(preview.diffs.len(), 2);
            assert_eq!(preview.diffs[0].before_value_zh, "居中");
            assert_eq!(preview.diffs[0].after_value_zh, "左偏 35%");
            assert!(preview.acoustic_summary_zh.contains("方案 A"));
        }
        let switched = bridge.select_audition_slot(SandboxSlot::ProposalC);
        assert_eq!(switched, Ok(SandboxSlot::ProposalC));
    }

    #[test]
    fn hard_acoustic_gate_blocks_apply_even_after_confirmation() {
        let mut bridge = CopilotWorkflowBridge::new();
        assert!(
            bridge
                .plan_and_preview("批量覆盖导出音频", SandboxSlot::ProposalA)
                .is_ok()
        );
        assert!(bridge.confirm_high_risk(DEFAULT_CONFIRM_PHRASE_ZH).is_ok());
        assert!(bridge.inject_acoustic_gate_override(0.8, -12.0).is_ok());

        let result = bridge.apply_active_plan(true);
        assert!(matches!(
            result,
            Err(CopilotBridgeError::HardGateBlocked(_))
        ));
        assert_eq!(bridge.param_value("export.target_mode"), Some("另存副本"));
    }

    #[test]
    fn soft_warning_requires_explicit_acknowledgement() {
        let mut bridge = CopilotWorkflowBridge::new();
        assert!(
            bridge
                .plan_and_preview("调整总输出响度平衡", SandboxSlot::ProposalB)
                .is_ok()
        );
        assert!(bridge.inject_acoustic_gate_override(-1.0, -7.5).is_ok());

        assert!(matches!(
            bridge.apply_active_plan(false),
            Err(CopilotBridgeError::SoftWarningUnacknowledged(_))
        ));
        let applied = bridge.apply_active_plan(true);
        assert!(applied.is_ok());
        if let Ok(outcome) = applied {
            assert!(outcome.gate_warning_acknowledged);
        }
        assert_eq!(bridge.param_value("master.target_lufs"), Some("-14.0 LUFS"));
    }

    #[test]
    fn apply_and_single_step_undo_restores_exact_baseline() {
        let mut bridge = CopilotWorkflowBridge::new();
        let baseline = bridge.current_params().clone();

        assert!(
            bridge
                .plan_and_preview("贝斯低频去掩蔽均衡优化", SandboxSlot::ProposalA)
                .is_ok()
        );
        let apply = bridge.apply_active_plan(false);
        assert!(apply.is_ok());
        assert_eq!(
            bridge.param_value("bass.eq_node"),
            Some("已挂载（参数均衡器）")
        );
        assert_eq!(bridge.param_value("bass.eq_80hz_db"), Some("-2.5 dB"));
        assert_eq!(bridge.undo_stack_len(), 1);

        let rollback = bridge.undo_last_apply();
        assert!(rollback.is_ok());
        assert_eq!(bridge.current_params(), &baseline);
        assert_eq!(bridge.undo_stack_len(), 0);
        assert_eq!(
            bridge.undo_last_apply(),
            Err(CopilotBridgeError::NothingToUndo)
        );
    }

    #[test]
    fn multi_step_apply_and_lifo_undo_order() {
        let mut bridge = CopilotWorkflowBridge::new();
        let baseline = bridge.current_params().clone();

        assert!(
            bridge
                .plan_and_preview("人声动态压缩优化", SandboxSlot::ProposalA)
                .is_ok()
        );
        assert!(bridge.apply_active_plan(false).is_ok());
        let after_first = bridge.current_params().clone();

        assert!(
            bridge
                .plan_and_preview("调整吉他和键盘声像", SandboxSlot::ProposalB)
                .is_ok()
        );
        assert!(bridge.apply_active_plan(false).is_ok());
        assert_eq!(bridge.undo_stack_len(), 2);

        assert!(bridge.undo_last_apply().is_ok());
        assert_eq!(bridge.current_params(), &after_first);

        assert!(bridge.undo_last_apply().is_ok());
        assert_eq!(bridge.current_params(), &baseline);
    }

    #[test]
    fn discard_preview_leaves_project_state_untouched() {
        let mut bridge = CopilotWorkflowBridge::new();
        let baseline = bridge.current_params().clone();
        let start_rev = bridge.project_revision();

        assert!(
            bridge
                .plan_and_preview("删除轨道清理工程", SandboxSlot::ProposalC)
                .is_ok()
        );
        assert!(bridge.discard_preview().is_ok());
        assert!(bridge.active_preview().is_none());
        assert_eq!(bridge.current_params(), &baseline);
        assert_eq!(bridge.project_revision(), start_rev);
        assert_eq!(bridge.undo_stack_len(), 0);
    }
}
