# 0040：参考曲目引导多轨智能编曲与母带 Agent MCP 工具族与事务化安全边界

**Status**: accepted

我们决定在 Epoch 7 Track B（Milestone `#20`，Spec Issue `#147`，覆盖候选池 `A7-4` / Epoch 6 延后项 `A6-6`）中，落地**参考曲目引导多轨智能编曲与母带 Agent MCP 工具族**。全部算法基于纯 Rust 确定性离线声学遥测与规则/数值求解实现，**零外部大模型/网络调用、零外部二进制或商业采样包、零 `unsafe` / `extern`、零 UI/GPU/`cpal`/`tokio`/`midir`/`rfd` 依赖**，并强制受限于「**只读参考画像分析 → 只读提案 Diff 生成 → 隔离离线沙箱 A/B 试听与声学评估 → 显式事务提交或一键回滚**」四段式安全边界。具体确立五项架构决策：

1. **Wave 0 共享数据结构契约（`crates/unbound-daw-core/src/arrangement.rs`，由 `core/src/lib.rs` 重导出）**：
   - 为使 Core 领域模型、MCP 编排层与未来桌面端可视化消费统一单一真源，Wave 0 冻结以下纯数据、可确定性序列化且全字段显式校验的结构体与枚举：
     ```rust
     #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
     #[serde(transparent)]
     pub struct ProposalId(pub NonZeroU64);

     #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
     #[serde(rename_all = "snake_case")]
     pub enum ProposalKind {
         Arrangement,
         Mastering,
     }

     #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
     pub struct ReferenceSectionEnvelope {
         pub section_index: u32,
         pub start_tick: Tick,
         pub end_tick: Tick,
         pub rms_dbfs: f64,
         pub peak_dbfs: f64,
         pub onset_density_per_beat: f64,
         pub spectral_centroid_hz: f64,
     }

     #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
     pub struct ReferenceAcousticProfile {
         pub profile_hash: String,
         pub source_label: NonEmptyString,
         pub sample_rate_hz: u32,
         pub duration_secs: f64,
         pub integrated_lufs: f64,
         pub true_peak_dbtp: f64,
         pub crest_factor_db: f64,
         pub dynamic_range_lu: f64,
         pub estimated_bpm_milli: Option<BpmMilli>,
         pub beat_density_per_bar: f64,
         pub band_energies: BandEnergies,
         pub spectral_bands: SpectralBandProfile,
         pub section_envelopes: Vec<ReferenceSectionEnvelope>,
     }

     #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
     #[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
     pub enum ArrangementAction {
         MuteSection,
         GainOffsetDb {
             delta_db: f64,
         },
         DensityTrim {
             keep_ratio: f64,
         },
         SpectralCarve {
             band: SpectralBandKind,
             center_hz: f64,
             cut_db: f64,
             q: f64,
         },
     }

     #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
     pub struct ArrangementTrackSuggestion {
         pub track_id: TrackId,
         pub role: AutoMixTrackRole,
         pub section_index: u32,
         pub tick_range: TickRange,
         pub action: ArrangementAction,
         pub rationale_code: String,
     }

     #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
     pub struct ArrangementProposalDiff {
         pub proposal_id: ProposalId,
         pub base_revision: ProjectRevision,
         pub reference_profile_hash: String,
         pub tick_range: TickRange,
         pub locked_track_ids: Vec<TrackId>,
         pub suggestions: Vec<ArrangementTrackSuggestion>,
         pub commands: Vec<Command>,
         pub projected_band_deltas: BandEnergyDeltas,
     }

     #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
     pub struct MasteringParamChange {
         pub node_id: PatchNodeId,
         pub param_key: ParamKey,
         pub before: Option<ParamValue>,
         pub after: ParamValue,
     }

     #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
     pub struct MasteringStageProposal {
         pub node_kind: NodeKindId,
         pub param_changes: Vec<MasteringParamChange>,
     }

     #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
     pub struct MasteringProposalDiff {
         pub proposal_id: ProposalId,
         pub base_revision: ProjectRevision,
         pub reference_profile_hash: String,
         pub target_lufs: f64,
         pub target_true_peak_dbtp: f64,
         pub stages: Vec<MasteringStageProposal>,
         pub commands: Vec<Command>,
         pub estimated_lufs_delta_db: f64,
         pub estimated_true_peak_dbtp: f64,
     }

     #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
     pub struct ProposalAbPreviewMetrics {
         pub proposal_id: ProposalId,
         pub kind: ProposalKind,
         pub base_revision: ProjectRevision,
         pub sample_rate_hz: u32,
         pub render_seed: u64,
         pub tick_range: TickRange,
         pub baseline_a: ExportAcousticSummary,
         pub candidate_b: ExportAcousticSummary,
         pub delta: AcousticDelta,
         pub spectral_similarity_before: f64,
         pub spectral_similarity_after: f64,
         pub gate_passed: bool,
         pub gate_findings: Vec<GateFinding>,
     }
     ```
   - 所有上述类型复用既有 `core::acoustic`（`BandEnergies`、`SpectralBandProfile`、`BandEnergyDeltas`、`ExportAcousticSummary`、`AcousticDelta`、`GateFinding`）、`core::automix`（`AutoMixTrackRole`、`SpectralBandKind`）与 `core::bus::Command`，零重复定义；`ReferenceAcousticProfile::validate` 校验全浮点有限性（0 NaN / 0 Inf）、采样率与时长正值及分段包络单调不重叠；`MasteringProposalDiff::validate` 强制要求 `target_true_peak_dbtp <= -0.3` 且 `commands` 仅含母带链命令（`ReplaceMasterFx` / `SetMasterFxParam` / `SetMasterFxBypass`）。

2. **四段式 MCP 工具族与 JSON Schema 契约（`crates/unbound-daw-mcp/src/tools/arrangement/`）**：
   - 统一采用 `daw_` 前缀并与 Spec `#147` 逻辑名建立 1:1 映射：

     | 阶段 | 规范 MCP 工具名 | Spec `#147` 逻辑名 | 工程状态影响 |
     | --- | --- | --- | --- |
     | 1. 参考画像提取 | `daw_reference_analyze_profile` | `reference_analyze_profile` | 纯只读（缓存画像） |
     | 2a. 编曲提案 Diff | `daw_arrangement_propose_plan` | `arrangement_propose_plan` | 纯只读（缓存提案） |
     | 2b. 母带链提案 Diff | `daw_mastering_propose_chain` | `mastering_propose_chain` | 纯只读（缓存提案） |
     | 3a. 编曲隔离 A/B 试听 | `daw_arrangement_preview_ab` | `arrangement_preview_ab` | 仅操作隔离预览沙箱 |
     | 3b. 母带隔离 A/B 试听 | `daw_mastering_preview_ab` | `mastering_preview_ab` | 仅操作隔离预览沙箱 |
     | 4a. 显式事务提交 | `daw_proposal_commit` | `transaction_commit` | 原子提交 `TransactionBus` |
     | 4b. 一键安全回滚 | `daw_proposal_rollback` | `transaction_rollback` | 丢弃预览或回滚修订号 |

   - **各阶段详细行为契约**：
     1. **`daw_reference_analyze_profile`**：
        - 支持三种纯离线输入源（互斥 `source` 标签，禁止网络 URL）：`wav_path`（本地只读 WAV 文件路径，复用既有纯 Rust WAV 解码器与最大时长/体积上限）、`project_asset_id`（工程内已注册 `AudioAssetId`）、`inline_pcm`（立体声 `left`/`right` + `sample_rate_hz`，供确定性集成测试直传）；可选 `section_bars`（默认 `4`，范围 `1..=16`）与 `source_label`。
        - 确定性提取分频段能量平衡（3 段 `BandEnergies` + 6 段 `SpectralBandProfile`）、ITU-R BS.1770 积分响度（LUFS）、4× 过采样真峰值（dBTP）、峰值裕量（Crest Factor）、动态范围（LU）、瞬态起始密度（Onset Flux / beat）及按小节切分的段落能量包络，计算稳定 `profile_hash`（FNV-1a 64-bit hex）并缓存于 `McpSessionHost`。
     2. **`daw_arrangement_propose_plan`**：
        - 入参：必填 `profile_hash`（或内联 `reference_profile`）、`start_tick`、`end_tick`；可选 `track_ids`、`locked_track_ids`、`track_roles`、`max_gain_delta_db`（默认 `4.0`，硬钳制 `0.5..=6.0`）、`sample_rate_hz`（默认 `48_000`）、`render_seed`（默认 `0`）。
        - 确定性对比当前工程各轨道离线分轨遥测与参考画像的分频段能量、段落能量包络及密度特征，生成结构化 `ArrangementProposalDiff`（含每轨建议及可执行的标准 `Command` 列表：轨道增益偏移、段落音量自动化点、频段避让 EQ 参数或受控静音自动化），**不修改活动工程**，签发 `ProposalId` 并绑定当前 `base_revision`。
     3. **`daw_mastering_propose_chain`**：
        - 入参：必填 `profile_hash`（或内联 `reference_profile`）、`start_tick`、`end_tick`；可选 `target_true_peak_dbtp`（默认 `-1.0`，硬上限 `-0.3`）、`max_eq_boost_db`（默认 `3.0`，硬上限 `6.0`）、`policy: AcousticGatePolicy`、`sample_rate_hz`、`render_seed`。
        - 对比当前混音母线离线遥测与参考画像的频谱倾斜、响度差与动态范围，确定性构造白盒母带链提案 `MasteringProposalDiff`（仅使用既有白盒节点 `fx.parametric_eq`、`fx.compressor`、`fx.soft_limiter`、`fx.stereo_imager`），估算预期 `estimated_lufs_delta_db` 与 `estimated_true_peak_dbtp`，**不修改活动工程**。
     4. **`daw_arrangement_preview_ab` / `daw_mastering_preview_ab`**：
        - 入参：必填 `proposal_id`；可选 `sample_rate_hz`、`render_seed`、`policy: AcousticGatePolicy`、`mount_preview_session: bool`（默认 `true`）。
        - 在克隆的隔离 `Project` 快照上执行 `proposal.commands`，对同一 `tick_range` 与 `render_seed` 调用 `OfflineRenderer::render_buffer` 分别渲染 **A（原混音）** 与 **B（提案）**，使用 `ExportAcousticSummary`（ADR-0033 单源）计算 LUFS、True Peak、动态变化、`AcousticDelta` 及与参考画像的频谱相似度前后对比（`spectral_similarity_before` / `spectral_similarity_after`）。
        - 当 `mount_preview_session == true` 时，将隔离预览挂载至 `McpSessionHost::active_preview`，允许上层通过既有 `daw_preview_switch_slot`（A/B 切换）与 `daw_preview_diff` 审查；若已有其他预览会话占用则以 `ERR_PREVIEW_SESSION_CONFLICT (-32004)` 显式拒绝。
     5. **`daw_proposal_commit` / `daw_proposal_rollback`**：
        - `daw_proposal_commit`：入参必填 `proposal_id` 与显式 `expected_revision`（拒绝隐式跳过并发校验），可选 `label`、`allow_gate_warning: bool`（默认 `false`；即使为 `true` 也绝不允许绕过 `Fail` 级削波/NaN/Inf 硬门禁）。前置校验：① `bus.revision() == expected_revision == proposal.base_revision`；② 该提案已完成 `preview_ab` 且 `gate_passed == true`（未试听或声学门禁失败直接拒绝，返回 `ERR_TELEMETRY_RENDER_INVALID (-32005)` 与 `gate_findings`）。校验通过后以单条 `Actor::Agent` 事务原子提交，记录 `pre_commit_revision` 并清理预览占位。
        - `daw_proposal_rollback`：入参必填 `proposal_id`，可选 `expected_revision`、`label`。若提案处于「仅预览未提交」状态，原子丢弃提案与关联预览会话（主工程修订号与快照零变化）；若提案处于「已提交」状态，调用 `McpSessionHost::history_rollback_to_revision(pre_commit_revision)` 原子恢复提交前状态并写入回滚事务，返回恢复后的 `revision` 与确认标志。

3. **六条不可妥协安全不变量**：
   1. **只读提案零副作用**：阶段 1 与阶段 2 严禁修改 `TransactionBus`、活动工程快照或持久化磁盘文件。
   2. **修订号乐观锁**：提案强绑定 `base_revision`；若期间人类或其他 MCP 工具推进了修订号，阶段 3/4 立即以 `ERR_BASE_REVISION_CONFLICT (-32001)` 拒绝，绝不静默覆盖人类编辑。
   3. **先试听过门禁再提交**：未通过 `preview_ab` 且满足 `gate_passed == true` 的提案不得提交；母带限幅天花板硬钳制 `<= -0.3 dBTP`，出现任意 NaN/Inf 或硬削波立即拦截。
   4. **预览会话严格互斥**：与既有 `AudioToPatchSession` / `AutoMixSession` 共享单一 `active_preview` 槽位互斥锁，冲突时显式返回 `ERR_PREVIEW_SESSION_CONFLICT (-32004)`。
   5. **锁定轨道不可侵犯**：`locked_track_ids` 列表中任意轨道不得出现在 `ArrangementProposalDiff.commands` 的写入目标中。
   6. **纯 Rust 跨平台确定性**：零网络请求、零外部进程/模型调用、零 `unsafe`；相同输入在 Linux 与 Windows 产出逐字段一致的画像、提案 Diff 与 A/B 指标。

4. **模块组织与单文件 `< 450` LOC 边界**：
   - `crates/unbound-daw-mcp/src/tools/arrangement/mod.rs`（`< 150` LOC）：子模块声明与参数解析辅助；
   - `crates/unbound-daw-mcp/src/tools/arrangement/reference.rs`（`< 350` LOC）：参考音频纯 Rust 确定性画像提取（分频段能量、响度、动态、瞬态密度、段落包络）与 `daw_reference_analyze_profile`；
   - `crates/unbound-daw-mcp/src/tools/arrangement/planner.rs`（`< 380` LOC）：多轨编曲提案 Diff 求解器与 `daw_arrangement_propose_plan`；
   - `crates/unbound-daw-mcp/src/tools/arrangement/mastering.rs`（`< 350` LOC）：白盒母带链提案 Diff 求解器与 `daw_mastering_propose_chain`；
   - `crates/unbound-daw-mcp/src/tools/arrangement/preview_ab.rs`（`< 380` LOC）：隔离沙箱 A/B 渲染对比、提交与一键回滚（`daw_arrangement_preview_ab`、`daw_mastering_preview_ab`、`daw_proposal_commit`、`daw_proposal_rollback`）；
   - `crates/unbound-daw-mcp/src/service/arrangement.rs`（`< 300` LOC）：`McpSessionHost` 提案缓存槽位（`reference_profiles`、`proposals`、`proposal_previews`、`committed_proposals`）与生命周期互斥协调；
   - 同步在 `crates/unbound-daw-mcp/src/protocol/schema/` 注册 7 个新工具的完整 JSON Schema 及只读资源 `daw://arrangement/proposals`（列出当前缓存的参考画像与提案状态）。

5. **确定性集成测试验收矩阵（并入 `crates/unbound-daw-mcp/tests/integration/main.rs`）**：
   - 新增子模块 `mod e7_reference_arrangement_mastering;`，覆盖：
     1. 确定性参考画像提取（同输入两次运行 `profile_hash` 与全部指标逐位一致；拒绝越界/非法 WAV 或 NaN PCM）；
     2. 编曲与母带提案 Diff 零副作用断言（生成前后 `bus.revision()` 与 `Project` 快照完全相等；`locked_track_ids` 零触碰）；
     3. 隔离沙箱 A/B 对比指标（验证 `baseline_a`、`candidate_b`、`delta`、`spectral_similarity_before/after` 与 `gate_passed`）；
     4. 安全门禁拦截（未做 `preview_ab` 直接提交被拒；超限真峰值或门禁 `Fail` 被拒；并发修订号漂移触发 `ERR_BASE_REVISION_CONFLICT`；预览会话冲突触发 `ERR_PREVIEW_SESSION_CONFLICT`）；
     5. 事务提交与一键回滚闭环（预览态回滚保持修订号不变；已提交态一键回滚完整恢复提交前 `Project` 快照）。

## Considered Options

- **调用外部 LLM / 云端音频分离 API 生成编曲与母带参数**：直接违背离线确定性、零外部网络依赖与双平台可复现红线，且无法在无网 CI 环境中通过自动化门禁；采用纯 Rust 确定性声学遥测 + 白盒 DSP 数值规则求解，既满足 100% 离线可测性，又为上层外部 Agent（通过 MCP 协议驱动）提供安全、可审计的执行底座。
- **允许 `arrangement_propose_plan` / `mastering_propose_chain` 直接改写活动工程并依赖用户事后手动 Undo**：在多轨批量改动与母带限幅场景下，未经离线声学门禁校验直接写入可能产生削波或破坏人类未保存的精细混音；采用强制四段式安全边界（只读 Diff → 隔离 A/B 试听过门禁 → 显式提交/一键回滚），从协议层根治破坏性写入。
- **在 `unbound-daw-mcp` 内部私有定义参考画像与提案 Diff 类型而不下沉至 `unbound-daw-core`**：会导致未来桌面端（Epoch 8+）展示编曲/母带提案幽灵叠层时重复造轮子或产生字段漂移；在 Wave 0 将 `ReferenceAcousticProfile` / `ArrangementProposalDiff` / `MasteringProposalDiff` / `ProposalAbPreviewMetrics` 冻结于 `unbound-daw-core`，确保全仓单一真源。

## Consequences

- `unbound-daw` 正式补齐 `A6-6` / `A7-4` 参考曲目引导多轨智能编曲与母带 Agent MCP 工具族，且 100% 运行在纯 Rust 离线确定性沙箱内。
- 严格的四段式安全边界与六条硬不变量确保任何 Agent 编曲或母带建议均需经过客观声学指标（LUFS / True Peak / 频谱相似度 / 声学门禁）验证，并始终具备原子提交与一键回滚保障。
- Wave 1B 可严格在 `crates/unbound-daw-mcp/**` 独占文件围栏内并行完成全部实现与确定性集成测试，与 Track A / Track C 零文件冲突。
