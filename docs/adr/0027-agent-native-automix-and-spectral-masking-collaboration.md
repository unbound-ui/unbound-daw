# 0027：Agent-Native 多轨混音与母带自动协同（Auto-Mix）架构设计

**Status**: accepted

我们决定将 Epoch 3/4 在单轨白盒音色匹配（Audio-to-Patch，见 ADR-0014 / ADR-0021 / ADR-0022）中验证成熟的「确定性有界寻优 + 统一声学门禁 + 幽灵态预览 + 原子事务/乐观并发回滚」范式，正式扩展至多轨混音平衡与母带响度控制领域（**Auto-Mix**）。本决策在 `unbound-daw-core` 冻结跨轨共享契约（Wave 0），在 `unbound-daw-mcp` 实现零新增第三方依赖的纯 Rust 确定性 Auto-Mix 协同引擎与 MCP 会话工具族（Wave 1B），严格遵守全仓 0 `unsafe` / 0 `extern` / 零 WebView / 零 C++ FFI、`unbound-daw-mcp` 绝对零 UI/GPU/`cpal`/`tokio`/MIDI 驱动依赖的架构红线。具体确立五项架构决策：

1. **白盒多轨混音与母带参数空间（零拓扑篡改、显式角色与锁定保护）**：
   - Auto-Mix 所有候选修改均严格映射为 `unbound-daw-core::bus::Command` 原子命令集，不引入任何黑盒母带插件或隐式音频后处理：
     - **轨道混音台推子与声像（`Command::SetTrackParams`）**：默认调节非锁定、非静音活动轨道的 `gain_db`（相对基线偏移限制在 `[-18.0, +6.0] dB` 且硬限 `[MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB]`）；`pan` 默认锁定，仅当调用方显式开启 `allow_pan_adjust = true` 时允许微调，且标记为 `Bass` / `Kick`（或 `Drums` 低频主干）的轨道强制保持居中附近（`|pan| <= 0.1`）以防低频相位抵消；
     - **既有轨道参数均衡（`Command::SetPatchNodeParam`）**：仅当轨道 `PatchGraph` 中已挂载且未旁路 `fx.parametric_eq` 节点时，在柔和雕刻区间（相对基线 `±6.0 dB`、绝对值不超过节点注册表范围）内调节 `low_gain_db`、`mid_gain_db`、`mid_freq_hz` 与 `high_gain_db`，用于定向缓解跨轨频谱掩蔽；**严禁在寻优中隐式向轨道注入未声明的 DSP 节点**；
     - **既有总线发送电平（`Command::UpsertTrackSend`）**：当 `allow_send_adjust = true` 时，调节轨道上已启用的 `BusSend::gain_db`（相对基线偏移 `[-9.0, +3.0] dB`），避免空间混响/延迟湿声过载造成中低频泥泞；
     - **总线与母带响度/真峰值收口（`Command::SetBusParams` / `Command::SetBusFxParam` / `Command::SetMasterFxParam`）**：当工程已配置 `master_fx` 且包含未旁路的 `fx.soft_limiter` 或 `fx.compressor` 时，允许联合微调 `threshold_db`、`drive_db`、`output_gain_db` / `makeup_gain_db` 以精准收敛目标集成响度与真峰值上限；若工程未配置 `master_fx`，则仅通过多轨/总线增益协同缩放完成响度与峰值收口，确保拓扑 100% 白盒可预期。
   - **轨道角色提示与锁定列表**：调用方可通过 `track_roles: BTreeMap<TrackId, AutoMixTrackRole>` 显式标注轨道角色（`Lead` / `Vocal` / `Drums` / `Bass` / `Harmony` / `Pad` / `Fx` / `Other`，未标注默认 `Other`），并通过 `locked_track_ids: Vec<TrackId>` 锁定任意轨道（锁定轨道不进入可调参数空间，但仍完整参与全混音渲染与跨轨频谱掩蔽计算）。

2. **离线多轨声学评估与确定性跨轨频谱掩蔽度计算（Spectral Masking Index）**：
   - **严格复用既有 DSP 遥测基础设施（零新增 `dsp` 改动与依赖）**：
     - **全混音评估**：调用 `unbound_daw_dsp::OfflineRenderer::render_buffer_detailed` 渲染候选 `Project` 快照，直接提取权威 `DetailedAcousticReport`（含 ITU-R BS.1770 集成响度 `integrated_lufs`、4x 过采样真峰值 `true_peak_dbtp`、`core.rms_dbfs`、`core.clip_sample_count`、`core.nan_inf_count`、`core.dc_offset_l/r`、6 频段 `spectral_bands: SpectralBandProfile` 与 `acoustic_features.envelope_profile.crest_factor_db`）；
     - **单轨 Stem 隔离提取**：对每条参与混音的非静音活动轨道 $i \in \{1, \dots, N\}$，通过内存克隆候选工程并设置「仅轨道 $i$ 保持 `mute = false`，其余轨道置 `mute = true` 且全轨 `solo = false`（完整保留原总线路由、Send 与 FX 链）」，调用同一 `OfflineRenderer::render_buffer_detailed` 提取单轨 6 频段能量向量 $E_i = [E_{i,0}, \dots, E_{i,5}]$（依次对应 `sub_bass`、`bass`、`low_mid`、`high_mid`、`presence`、`brilliance`，单位 dBFS）与单轨集成响度 $L_i$。
   - **跨轨频谱掩蔽冲突度算法（纯确定性公式）**：
     - 对所有有序活动轨道对 $(i, j)$（满足 $i < j$ 按 `TrackId` 升序枚举，保证零哈希迭代不确定性）与每个频段 $b \in \{0..5\}$：
       1. 若 $\min(E_{i,b}, E_{j,b}) \le -48.0\text{ dBFS}$，判定该频段无显著能量重叠，掩蔽度 $M_{i,j,b} = 0.0$；
       2. 能量接近度因子 $w_{\text{prox}} = \exp\!\left(-\frac{|E_{i,b} - E_{j,b}|}{6.0}\right) \in (0, 1]$（两轨同频段能量越接近，互相遮蔽越严重）；
       3. 能量显著度因子 $w_{\text{level}} = \text{clamp}\!\left(\frac{\min(E_{i,b}, E_{j,b}) + 48.0}{36.0}, 0.0, 1.0\right)$；
       4. 角色频段优先级权重 $w_{\text{role}}(i, j, b) \in [0.5, 1.5]$（例如 `Bass` × `Drums` 在 `sub_bass`/`bass` 取 `1.5`，`Lead`/`Vocal` × `Harmony`/`Pad` 在 `low_mid`/`high_mid`/`presence` 取 `1.4`，其余常规组合取 `1.0`）；
       5. 频段掩蔽严重度 $M_{i,j,b} = \text{clamp}(w_{\text{prox}} \cdot w_{\text{level}} \cdot w_{\text{role}}, 0.0, 1.0)$。
     - 当 $M_{i,j,b} \ge 0.25$ 时生成结构化 `AutoMixMaskingFinding { track_a, track_b, band, severity, overlap_db, track_a_energy_dbfs, track_b_energy_dbfs }`，按 `(severity desc [total_cmp], track_a asc, track_b asc, band asc)` 确定性排序，并汇总标量总掩蔽分 $M_{\text{total}} = \sum_{i<j, b} M_{i,j,b}$。
   - **增量 Stem 缓存与渲染预算守卫**：第 0 轮全量提取 $N$ 条活动轨 Stem 频谱；后续单维/局部参数探测轮次仅重渲染受变更轨道（或受变更总线影响的下游轨道）的 Stem，并严格将全混音渲染与 Stem 渲染帧数一并计入 `elapsed_render_secs <= max_total_render_secs` 总预算，防止多轨工程评估耗时失控。

3. **目标 LUFS / True Peak / 动态范围约束与三阶段确定性有界寻优**：
   - **显式目标约束（`AutoMixTarget`）与统一门禁联动**：
     - `target_integrated_lufs: f64`（默认 `-14.0 LUFS`，硬范围 `[-36.0, -3.0]`）与收敛容差 `lufs_tolerance_db: f64`（默认 `0.5 dB`）；
     - `max_true_peak_dbtp: f64`（默认 `-1.0 dBTP`，硬范围 `[-12.0, -0.1]`）；
     - 可选动态范围约束 `min_crest_factor_db: Option<f64>` / `max_crest_factor_db: Option<f64>`（避免过度压缩/限幅破坏音乐动态）；
     - 显式非负有限权重 `loudness_weight`、`masking_penalty_weight`、`dynamics_weight`、`regularization_weight`；
     - 评估阶段将用户传入（或默认 `CleanMix`）的 `AcousticGatePolicy` 与 `target.max_true_peak_dbtp` 取更严格上限合并，强制拦截任意 `nan_inf_count > 0`、`clip_sample_count > max_clips`、`rms_dbfs < min_rms_dbfs`、`dc_offset > max_dc_offset` 或 `true_peak_dbtp > max_true_peak_dbtp` 的候选（直接判定 `feasible = false`）。
   - **确定性复合目标函数与置信度投影**：
     $$J(\theta) = w_L \cdot \left(\frac{|L_{\text{mix}} - L_{\text{target}}|}{3.0}\right)^2 + w_M \cdot M_{\text{total}} + w_D \cdot P_{\text{crest}} + w_{\text{reg}} \cdot \frac{1}{|\theta|}\sum_{k} (\Delta u_k)^2$$
     其中 $P_{\text{crest}}$ 为波峰因数越界二次惩罚，$\Delta u_k \in [-1, 1]$ 为归一化参数偏移量。匹配置信度沿用 ADR-0021 纯确定性形式 $C = \text{clamp}\!\left(\frac{1}{1 + J} \cdot g_{\text{gate}}, 0.0, 1.0\right)$（`Pass = 1.0`、`Warning = 0.85`、`Fail = 0.0`）。
   - **确定性三阶段有界搜索（固定 `SplitMix64(optimizer_seed)`）**：
     1. **第 0 轮基线诊断**：计算全混音基线与全部活动轨 Stem 频谱基线，产出初始 `masking_findings` 与基线损失 $J_0$；
     2. **阶段 A 启发式热启动 + 分层采样**：首步直接构造确定性启发式候选（按 $\Delta L = L_{\text{target}} - L_{\text{mix}}$ 协同缩放推子，并对 Top 掩蔽冲突中低优先级轨道的既有 `fx.parametric_eq` 对应频段施加柔和 `-2.0 ~ -3.0 dB` 衰减），随后按预算执行固定种子分层采样；
     3. **阶段 B 自适应坐标模式搜索与停滞微扰**：在 `max_iterations`（默认 `20`，硬上限 `64`）与 `max_total_render_secs`（默认 `90.0s`，硬上限 `180.0s`）双重有界预算内迭代收紧，保留去重排序后的 Top-3 可行候选（`MAX_AUTOMIX_CANDIDATES = 3`）。

4. **安全候选提案、全局单会话互斥、事务回滚与幽灵对比契约**：
   - **三类会话全局互斥（`-32004`）**：同一 `McpSessionHost` 实例在同一时刻最多只允许 1 个未终结的协同会话——独立 `PreviewSession`、`AudioToPatchSession` 与 `AutoMixSession` **全局互斥**。若当前已存在任一未终结会话，发起新 Auto-Mix 会话必须立即拒绝并返回 `-32004`（`ERR_PREVIEW_SESSION_CONFLICT`，`data.code = "preview_session_conflict"`）。
   - **8 态生命周期（`AutoMixStage`）**：`Idle` → `AnalyzingStems` → `Optimizing` → `ReadyForReview` ⇄ `PreviewingCandidate` → `Applied` / `RolledBack` / `Failed`。
   - **幽灵态对比（`DiffOverlaySnapshot`）与可解释调整清单**：
     - `Optimizing` 阶段全程在内存克隆的候选 `Project` 快照上离线评估，**零触碰 `TransactionBus` 与 `PreviewSession`**；
     - 进入 `ReadyForReview` / `PreviewingCandidate` 时，宿主将选中候选的原子 `Vec<Command>` 挂载至内部 `PreviewSession`，复用 `core::diff::build_diff_overlay_snapshot` 产出标准 `DiffOverlaySnapshot`（天然覆盖 `track`、`send`、`track_patch`、`bus`、`bus_fx`、`master_fx` 全部 `GhostParamOverlay`，零破坏现有数据结构），同时在 `AutoMixCandidateView` 中附带面向人类与 Agent 的结构化 `track_adjustments: Vec<AutoMixTrackAdjustment>` 与 `masking_findings: Vec<AutoMixMaskingFinding>`。
   - **乐观并发冲突裁决（`-32001`）与原子应用/回滚**：
     - `start` 校验可选 `expected_revision`；
     - `apply` 强制双重校验 `(expected_revision == None || expected_revision == Some(bus.revision()))` 且 `session.base_revision == bus.revision()`；若会话期间主干被人类或其他客户端修改，严禁静默覆盖，立即返回 `-32001` 与完整 `RevisionConflict`（`affected_entities` 精准列出所有受影响轨道、Send、总线与 Master FX）；通过后通过 `TransactionBus::commit_preview` 生成单一原子历史条目（原生兼容 `Undo`/`Redo`）；
     - `rollback`：未提交态（`Optimizing` / `ReadyForReview` / `PreviewingCandidate`）丢弃会话与内部 `PreviewSession`，主干 `ProjectRevision`、`IdAllocator` 与 Undo/Redo 栈 **100% 零变更**；已应用态（`Applied`）校验主干未漂移后调用 `TransactionBus::rollback_to_revision(base_revision, actor, label)` 精准还原至优化前快照；寻优无可行解或满足 `rollback_on_non_convergence = true` 且未收敛时，自动零污染跃迁至 `RolledBack`。

5. **新增 MCP 工具族 Schema 与只读资源**：
   - 在 `crates/unbound-daw-mcp/src/tools/automix.rs`、`tools/mod.rs`、`protocol/schema.rs` 与 `resources/mod.rs` 中新增 6 个强类型会话工具（全部输入结构强制 `#[serde(deny_unknown_fields)]`）与 1 个只读资源：
     - **`daw_automix_start`**：输入 `{ target: AutoMixTarget, track_ids?, locked_track_ids?, track_roles?, allow_pan_adjust?, allow_eq_adjust?, allow_send_adjust?, allow_master_fx_adjust?, sample_rate_hz?, render_seed?, optimizer_seed?, start_tick, end_tick, max_iterations?, max_total_render_secs?, target_loss_threshold?, patience?, policy?, rollback_on_non_convergence?, run_immediately? (默认 true), expected_revision?, label? }`；输出 `AutoMixSessionSnapshot`；
     - **`daw_automix_step`**：输入 `{ session_id?, max_steps? (默认 4, 范围 1..=16) }`；在 `Optimizing` 态推进指定步数，返回更新后的 `AutoMixSessionSnapshot`；
     - **`daw_automix_status`**：输入 `{ session_id? }`；无副作用查询当前活动或最近一次 Auto-Mix 会话的 `AutoMixSessionSnapshot`；
     - **`daw_automix_preview`**：输入 `{ session_id?, slot ("baseline_a" | "candidate_b"), candidate_index? }`；切换 A/B 试听槽或候选索引，返回 `{ snapshot, diff_overlay }`；
     - **`daw_automix_apply`**：输入 `{ session_id?, candidate_index?, expected_revision?, label? }`；双重乐观锁校验后原子提交选中候选，返回 `{ snapshot, outcome, diff_overlay }`；
     - **`daw_automix_rollback`**：输入 `{ session_id?, expected_revision?, label? }`；取消未提交会话或回滚已应用会话至 `base_revision`，返回 `{ snapshot, rollback_outcome? }`；
     - **只读资源 `daw://automix/session`**（常量 `RESOURCE_AUTOMIX_SESSION`）：在 `resources/list` 公开注册，返回 `{ available: bool, session: Option<AutoMixSessionSnapshot> }`。
   - 同步要求 `all_tool_descriptors()` 与 `dispatch_tool()`、`all_resource_descriptors()` 与 `read_resource()` 在集成测试中保持 100% 双向注册一致（同时补齐既有 `daw_audio_to_patch_*` 工具与 `daw://audio_to_patch/session` 资源在 `protocol/schema.rs` 中的描述符覆盖）。

## Considered Options

- **仅做一次性单步规则式响度归一化（仅把总增益乘一个固定常数到达 `-14 LUFS`）**：虽然计算快，但无法处理跨轨频谱掩蔽（如底鼓/贝斯低频打架、人声/铺底中频浑浊），也容易在未联动 `fx.soft_limiter` 与 `AcousticGatePolicy` 时导致真峰值超标或动态失衡；引入三阶段有界联合寻优与结构化掩蔽诊断可在严格可控预算内同时满足响度、真峰值与听感清晰度。
- **在 `unbound-daw-dsp` 新增专用的多轨并行 Stem 渲染器或外部 FFT 库**：会跨越 Wave 1B 文件围栏触碰 `unbound-daw-dsp`（与 Track A `AudioClip` 并行开发冲突）并膨胀依赖树；通过内存克隆快照隔离静音轨道并复用既有 `OfflineRenderer::render_buffer_detailed` 与 6 频段 `SpectralBandProfile`，零新增依赖、零跨 crate 冲突，且天然保证单轨 Stem 与全混音采用同一套 DSP 算子与确定性精度。
- **允许 `AutoMixSession` 与 `AudioToPatchSession` 并发同时活跃**：两者均需独占 `McpSessionHost` 的单一 `PreviewSession` 槽位与桌面 A/B 试听通道，并发活跃会造成幽灵态叠加混乱与难以预测的 `base_revision` 竞态；全局单会话互斥语义简洁、无歧义且与现有 `PreviewSession` 约束完全一致。

## Consequences

- `unbound-daw` 成为具备完整「单轨音色匹配（Audio-to-Patch）+ 多轨混音母带协同（Auto-Mix）」双闭环的纯 Rust Agent-Native DAW，外部 MCP 客户端与桌面端共享同一套强类型会话契约、幽灵态 Diff 与原子回滚保护。
- Wave 0 冻结的 `unbound_daw_core::automix` 契约使 Wave 1B（`unbound-daw-mcp` 引擎实现）与 Wave 2（桌面壳层接入）彻底解耦，Wave 1 三路并行 100% 零文件冲突。
- 严格遵循有界渲染预算、单轨增量 Stem 缓存、统一 `AcousticGatePolicy` 与 `DiffOverlaySnapshot` 复用，既杜绝了削波/失控风险，又保持 `unbound-daw-mcp` 极简纯 Rust 依赖树与零 `unsafe` 红线。
