# 0021：参考音频 WAV 安全导入校验与 Audio-to-Patch 桌面寻优会话状态机

**Status**: accepted

我们决定在零新增第三方依赖的前提下，复用 `unbound-daw-dsp` 既有 `hound` 依赖构建参考音频 WAV 安全导入与声学特征提取管线，并在 `unbound-daw-core` 与 `unbound-daw-mcp` 之间建立桌面与 MCP 共用的 Audio-to-Patch 白盒寻优有界会话状态机（`AudioToPatchSession`），将 Epoch 3 一次性同步寻优升级为可观测进度、可实时投影残差与置信度、支持 A/B/R 试听切换与一键应用/回滚的桌面级创作闭环。具体确立五项架构决策：

1. **零新增依赖的参考 WAV 安全导入与防御性校验（`crates/unbound-daw-dsp/src/wav_import.rs`）**：
   - **依赖红线**：直接复用 `crates/unbound-daw-dsp/Cargo.toml` 已声明的 `hound.workspace = true`，**严禁向 `Cargo.toml` / `Cargo.lock` 引入任何新第三方音频解码或重采样 crate**；保持 `unbound-daw-dsp` 零 UI / GPU / WebView / `cpal` / `tokio` 依赖与零 `unsafe`。
   - **前置物理与格式守卫（防 OOM / 畸形头 / 恶意文件）**：
     - 读取文件元数据校验文件体积上限：`default_max_bytes = 32 MiB`（`MAX_REFERENCE_WAV_BYTES = 33_554_432`），硬封顶 `64 MiB`，超限直接拒绝，严禁在解析前整文件读入内存；
     - 校验 WAV 头合法性：声道数必须满足 `1..=8`（`MAX_REFERENCE_WAV_CHANNELS = 8`），采样率必须满足 `8_000..=192_000 Hz`；
     - 支持主流无压缩格式：PCM 8-bit（归一化 `sample as f32 / 128.0`）、PCM 16-bit（`sample as f32 / 32_768.0`）、PCM 24-bit（`sample as f32 / 8_388_608.0`）、PCM 32-bit（`sample as f32 / 2_147_483_648.0`）与 IEEE Float 32-bit（直接读取 `f32`）；拒绝压缩编码（ADPCM/ALaw/MuLaw）及不支持位深；
     - 严格时长范围守卫：最短 `0.05s`（`MIN_REFERENCE_WAV_DURATION_SECS`，确保频谱与包络分析具备最小有效窗口），默认上限 `15.0s`（`DEFAULT_MAX_REFERENCE_WAV_DURATION_SECS`），硬上限 `30.0s`（`HARD_MAX_REFERENCE_WAV_DURATION_SECS`）；解码循环按 `max_allowed_frames` 实测计数截停或报错（默认超限直接返回 `WavImportError::DurationExceeded`，严禁盲信 RIFF header `len()` 预分配无界 `Vec`）。
   - **声道归一化、NaN/Inf 拦截与静音防呆**：
     - 立体声与多声道输入按等权算术平均折叠为单声道分析缓冲 $m[n] = \frac{1}{C}\sum_{c=0}^{C-1} x[n, c]$，记录 `downmixed_to_mono: bool`；
     - 解码逐样本校验 `sample.is_finite()`，一旦检出任何 `NaN` 或 `±Inf` 立即终止并返回 `WavImportError::NonFiniteSample { frame, channel }`；
     - 计算全缓冲峰值与 RMS dBFS，若 `rms_dbfs < min_rms_dbfs`（默认 `-60.0 dBFS`，复用 `unbound_daw_core::acoustic::DEFAULT_MIN_RMS_DBFS`）则判定为静音参考音并返回 `WavImportError::SilentAudio { rms_dbfs, min_rms_dbfs }`，防止空信号驱动寻优器发散。
   - **纯 Rust 确定性重采样与权威特征提取**：
     - 当源采样率与目标分析采样率（默认 `48_000 Hz`）不一致时，执行纯 Rust 确定性 16-tap Blackman-windowed Sinc 重采样（下采样时将低通截止频率按 $f_c = 0.45 \cdot \min(f_{\text{in}}, f_{\text{out}})$ 缩放以抑制混叠，零浮点随机性），记录 `resampled: bool`；
     - 将归一化单声道缓冲以对称双声道切片 `(&mono, &mono)` 送入既有 `unbound_daw_dsp::telemetry::analyze_stereo_slices_detailed`，产出包含 `ExtendedAcousticFeatures`（频谱质心、85%/95% 滚降点、频谱平坦度、起音/衰减/波峰因数/16 点包络轮廓、YIN 基频与置信度）的权威 `DetailedAcousticReport`，封装为 `ImportedReferenceAudio { meta: ReferenceAudioMeta, mono_samples: Vec<f32> }`。

2. **Wave 0 共享契约沉淀（`crates/unbound-daw-core/src/audio_to_patch.rs`）**：
   - 为确保 Wave 1B（`dsp` + `mcp`）与 Wave 1C（`unbound-daw` 桌面视图 `views/audio_to_patch.rs`）彻底解耦并零冲突并行编译，在 Wave 0 向 `crates/unbound-daw-core/src/audio_to_patch.rs` 沉淀全部跨层只读与状态契约，仅依赖 `serde`、`thiserror` 及 `core` 既有类型，**零 DSP / 音频 / UI 依赖**：
     - `AudioToPatchSessionId(u64)`：强类型会话标识（`#[serde(transparent)]`）；
     - `ReferenceWavSampleFormat`：`Pcm8 | Pcm16 | Pcm24 | Pcm32 | Float32`；
     - `ReferenceAudioMeta`：文件显示名（不含宿主机敏感路径前缀，防止 UI 泄露系统路径）、可选 `source_path`、原始与分析采样率、原始声道数、采样格式与位深、文件字节数、分析帧数、时长、峰值/RMS dBFS、`resampled` / `downmixed_to_mono` / `truncated` 标志及 `detailed_report: DetailedAcousticReport`；
     - `AudioToPatchStage`：8 态强类型枚举（`Idle` / `AnalyzingReference` / `Optimizing` / `ReadyForReview` / `PreviewingCandidate` / `Applied` / `RolledBack` / `Failed`）；
     - `AudioToPatchPreviewMode`：3 态试听模式枚举（`OriginalPatch` / `CandidatePatch` / `ReferenceAudio`）；
     - `AudioToPatchParamDelta`：`{ node_id, param_key, before, after }`；
     - `AudioToPatchCandidateView`：候选序号、命中轮次、特征距离 `distance`、基线距离 `baseline_distance`、改善比例 `improvement_ratio`、综合匹配置信度 `confidence: f64`（`[0.0, 1.0]`）、门禁状态 `gate_status`、`feasible`、`param_changes`、`report`、`verdict`；
     - `AudioToPatchProgress`：`completed_iterations`、`max_iterations`、`elapsed_render_secs`、`max_total_render_secs`、`current_distance`、`best_distance`、`best_confidence`；
     - `AudioToPatchSessionSnapshot`：桌面与 MCP 共享的不可变只读投影，聚合 `session_id`、`track_id`、`base_revision`、`stage`、`preview_mode`、`preview_session_id`、`reference`、`progress`、`best_candidate`、`candidates`（Top-K，最多 3 组）、`diff_overlay: Option<DiffOverlaySnapshot>`、`stop_reason`、`error_code`、`error_message`、`applied_revision`、`rolled_back_to_revision`。

3. **桌面与 MCP 共用的 8 态有界寻优会话状态机（`crates/unbound-daw-mcp/src/optimizer/session.rs`）**：
   - 将 Epoch 3 的 `run_audio_to_patch_optimization` 扩展为可分步驱动的 `AudioToPatchSession` 状态机（同时保留 `run_audio_to_patch_optimization` 复用同一搜索内核以保证 100% 向后兼容）：
     - **`Idle` → `AnalyzingReference`**：接受参考 WAV 路径（调用 `dsp::wav_import::import_reference_wav` 提取 `ReferenceAudioMeta` 与 `TargetAcousticFeatures`）或直接传入 `TargetAcousticFeatures`；校验目标轨道存在且存在可寻优白盒参数；任一校验失败则跃迁至 `Failed` 并写入机器可读 `error_code` 与摘要；
     - **`AnalyzingReference` → `Optimizing`**：锁定基线快照 `base_project: Arc<Project>`、`base_revision: ProjectRevision`、确定性 `SplitMix64(optimizer_seed)` 状态、参数空间 `Vec<OptimizableParam>` 与预算计数器；
     - **`Optimizing`（有界分步推进）**：通过 `step_batch(max_steps: usize)` 逐轮推进（第 0 轮基线评估 → 阶段 A 固定种子分层采样热启动 → 阶段 B 自适应坐标模式搜索），每轮更新 `AudioToPatchProgress` 与 Top-K 可行候选表（按 `(feasible desc, distance asc, iteration asc)` 确定性去重排序，最多保留 `MAX_SESSION_CANDIDATES = 3`）；
     - **`Optimizing` → `ReadyForReview` / `RolledBack` / `Failed`**：当满足收敛判据、耗尽迭代/渲染时长预算或步长停滞时终止；若存在满足声学门禁的可行解（且符合 `rollback_on_non_convergence` 策略），自动构造 `DiffOverlaySnapshot` 并进入 `ReadyForReview`；若无可行解或未收敛强制回滚，则零污染进入 `RolledBack`（或不可恢复错误进入 `Failed`）；
     - **`ReadyForReview` ⇄ `PreviewingCandidate`**：切换 `AudioToPatchPreviewMode` 或切换 `candidate_index` 时进入 `PreviewingCandidate`，实时刷新对应候选的 `DiffOverlaySnapshot`；
     - **`ReadyForReview` / `PreviewingCandidate` → `Applied` / `RolledBack`**，以及 **`Applied` → `RolledBack`**（一键撤销至 `base_revision`）。

4. **实时进度、残差与综合置信度投影算法**：
   - 桌面 UI 面板禁止暴露晦涩内部算法细节，需向用户呈现直观的匹配进度、声学残差与匹配置信度：
     - **进度投影**：`completed_iterations / max_iterations` 与 `elapsed_render_secs / max_total_render_secs` 双维度有界进度；
     - **残差与改善率**：`distance`（加权归一化六维声学距离，来自 `optimizer::features::compute_feature_distance`）与相对基线改善率 $\eta = \text{clamp}\!\left(\frac{d_0 - d}{\max(d_0, 10^{-9})}, -1.0, 1.0\right)$；
     - **综合匹配置信度 `confidence ∈ [0.0, 1.0]`**：定义为纯确定性函数
       $$C = \text{clamp}\!\left(\frac{1}{1 + d} \cdot g_{\text{gate}}, 0.0, 1.0\right)$$
       其中 $g_{\text{gate}}$ 在 `GateVerdictStatus::Pass` 时取 `1.0`、`Warning` 时取 `0.85`、`Fail` 时取 `0.0`，确保未通过声学门禁的候选置信度恒为 `0.0` 且永不被选为推荐解。

5. **跨平台确定性与非阻塞桌面协作约束**：
   - `AudioToPatchSession` 内部严禁引入 `tokio`、`std::thread` 隐式后台线程或系统时钟依赖；在 MCP 侧可同步一次步进完整个预算，在 Wave 2 桌面桥接侧由 `bridge` 按有限步长分批调度或置于受控工作线程执行，主 UI 线程仅消费不可变 `AudioToPatchSessionSnapshot` 渲染，保障 60fps 渲染不卡顿且相同种子与输入下双平台结果逐字节一致。

## Considered Options

- **引入 `symphonia` / `rubato` 等第三方多格式解码与重采样库**：功能更全，但会扩大依赖树、触发 `Cargo.lock` 与 `workspace-hack` 变动并违背 Epoch 4 Wave 0 零新增外部依赖冻结决策；当前聚焦无损参考 WAV（PCM 8/16/24/32 + Float32），复用已有 `hound` + 16-tap Blackman-windowed Sinc 即可纯 Rust 零新增依赖实现确定性解码与重采样。
- **在桌面 `views/` 直接调用 `hound` 解码并同步阻塞调用 `run_audio_to_patch_optimization`**：会将 DSP 解码与寻优逻辑泄漏到 UI 壳层，破坏单仓分层红线，且同步阻塞主线程会导致 Vulkan 60fps 渲染掉帧与控制面超时。
- **在 `unbound-daw-core` 中仅传非类型化 `serde_json::Value` 给 UI 面板**：虽可免去 Wave 0 契约定义，但会导致 Wave 1B 与 Wave 1C 字段名漂移、丧失编译期类型校验，且易向 UI 泄露内部字段名触发 `gate.toml [ui_copy]` 违规。

## Consequences

- `unbound-daw-dsp` 获得防御完备、零新增依赖的参考 WAV 安全导入与权威声学特征提取能力，彻底拦截损坏头、超大文件、NaN/Inf 与静音参考音。
- Wave 0 沉淀的 `AudioToPatchSessionSnapshot` 强类型契约使 Wave 1B（DSP/MCP 会话引擎）与 Wave 1C（桌面 Audio-to-Patch 交互面板）彻底解耦并行开发，零文件冲突、零字段漂移。
- 有界分步状态机既满足桌面端实时进度条、残差/置信度卡片、A/B/R 试听与一键回滚的交互需求，又保持纯 Rust 逐字节确定性与零 `unsafe` 架构红线。
