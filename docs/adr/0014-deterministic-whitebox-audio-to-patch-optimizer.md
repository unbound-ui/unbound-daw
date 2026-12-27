# 0014：确定性白盒音色自动寻优（Audio-to-Patch）架构与安全收敛回滚闭环

**Status**: accepted

我们决定在 `crates/unbound-daw-mcp` 内构建纯 Rust、零黑盒模型、零 UI/`cpal`/`tokio` 依赖的确定性白盒音色自动寻优引擎（Audio-to-Patch），基于 `unbound-daw-dsp` 的扩展离线声学特征与 `DspNodeRegistry` 自描述参数边界，以固定随机种子、严格迭代预算上限、单调收敛判据、每轮声学门禁与未收敛安全回滚构成端到端可复现的音色自动拟合闭环。具体确立五项架构决策：

1. **零黑盒、零外部 ML 运行时、纯自描述白盒参数空间**：
   - **架构边界**：严禁引入任何神经网络推理框架（ONNX/Candle/PyTorch）、黑盒音色预设库或外部异步运行时；整个寻优器完全运行于 `crates/unbound-daw-mcp/src/optimizer/` 内，仅依赖 `unbound-daw-core`、`unbound-daw-dsp`、`serde`、`serde_json` 与 `thiserror`，零 `unsafe`。
   - **零硬编码参数空间构造**：寻优器通过 `DspNodeRegistry::descriptor(&node.kind)` 动态读取目标轨道（或显式指定 `node_ids` / `param_keys` 白名单）上各节点的 `DspParamMeta`（`ParamSpec::Float { min, max }`、`ParamSpec::Enum { variants }`、`ParamSpec::Bool`、`ParamCurve::Linear | Logarithmic`、`step`），**严禁在 MCP 层硬编码任何合成器、物理建模节点或 FX 的内部算法与参数上下界**。主线 `#8` 后续新增物理建模合成器（如拨弦/吹管）与空间 FX 只要注册入 `DspNodeRegistry`，无需修改寻优器即可直接参与寻优。
   - **曲线感知参数归一化与量化**：
     - 连续浮点参数映射至归一化区间 $u \in [0, 1]$：`ParamCurve::Linear` 使用线性映射 $x = x_{\min} + u(x_{\max} - x_{\min})$；`ParamCurve::Logarithmic` 当 $x_{\min} > 0$ 时使用对数映射 $x = x_{\min} \cdot (x_{\max}/x_{\min})^u$（当 $x_{\min} \le 0$ 时退化为安全偏移对数或线性映射），写回 `ParamValue::Float(FiniteF64)` 前按可选 `step` 量化并严格夹紧至 `[min, max]`；
     - 离散参数（`ParamSpec::Enum` / `ParamSpec::Bool`）按注册表声明顺序枚举候选值，确保任意候选参数组合 100% 满足 `Project::validate(&registry)`。

2. **六维扩展声学目标特征与加权归一化距离函数（`TargetAcousticFeatures`）**：
   - **双来源目标指定**：
     - **显式目标特征**：调用方传入 `TargetAcousticFeatures`（全部维度为 `Option<...>`，至少指定 1 项），仅对已指定维度计算加权距离；
     - **参考音频/快照提取**：支持对当前工程某基线快照或离线缓冲调用 `unbound_daw_dsp::telemetry::analyze_stereo_slices_detailed` 提取权威 `DetailedAcousticReport`（含 `SpectralTimbreFeatures`）作为目标参考。
   - **六大声学特征维度与归一化尺度**：
     1. **频谱质心**（`spectral_centroid_hz`）：对数八度差 $|\log_2(c_{\text{cand}} / c_{\text{ref}})|$；
     2. **频谱滚降点**（`spectral_rolloff_85_hz`）：85% 能量滚降频率对数八度差 $|\log_2(r_{\text{cand}} / r_{\text{ref}})|$；
     3. **包络轮廓**（`attack_time_ms`、`decay_time_ms`、`envelope_crest_factor`）：起音/衰减时间对数差与波峰因数归一化差；
     4. **集成响度**（`integrated_lufs`）：$|L_{\text{cand}} - L_{\text{ref}}| / 12.0$；
     5. **基频估计**（`fundamental_hz`）：仅当参考与候选 `fundamental_confidence >= min_fundamental_confidence`（默认 `0.5`）时计入音分差 $|1200 \cdot \log_2(f_{\text{cand}} / f_{\text{ref}})| / 100.0$，若无稳定基频（如纯噪声/打击乐）则自动忽略或按配置施以软惩罚；
     6. **多频段能量分布**（3 频段 `band_energies` 与 6 频段 `spectral_bands`）：逐频段 dBFS 差值均方根 $/ 12.0$。
   - **门禁硬约束集成**：每轮候选在 `OfflineRenderer::render_buffer`（复用固定 `SampleRate`、固定 `RenderSeed` 与半开区间 `[start_tick, end_tick)`）后，必须经统一 `AcousticGatePolicy::evaluate(&report)` 裁决；若裁决为 `GateVerdictStatus::Fail`（如 NaN/Inf、静音假壳、超限削波、DC 偏移或步进突变超标），该候选标记为 `feasible = false`，**严禁采纳为最优解**。

3. **纯 Rust 确定性无梯度白盒搜索内核（固定种子热启动 + 自适应坐标模式搜索）**：
   - **逐字节确定性保障**：内置零外部依赖的 64 位 `SplitMix64` 伪随机数生成器，仅由显式 `optimizer_seed: u64` 驱动；所有节点与参数严格按 `(PatchNodeId, ParamKey)` 字典序排序遍历，禁止依赖系统时钟、`HashMap` 随机哈希种子或非确定性线程调度，确保**相同种子、相同工程快照、相同目标与预算下每次运行结果逐字节完全一致**。
   - **两阶段优化策略**：
     - **第 0 轮基线评估**：固定先评估当前未修改 Patch 的 `baseline_report`、`baseline_verdict` 与 `baseline_distance`；
     - **阶段 A — 固定种子分层采样热启动**（约占总预算 20%，至少 2 轮）：在归一化超立方体 $[0, 1]^D$ 内按确定性分层采样探索多组起始点，缓解强非线性合成器参数（如滤波器截止 + 共鸣 + 过载）的局部极小陷阱；
     - **阶段 B — 自适应步长坐标模式搜索（Pattern Search）+ 周期性联合扰动**：从当前最优可行解出发，沿各连续参数轴按步长 $\pm \Delta$（初始 $\Delta_0 = 0.25$）与离散参数邻域试探；若整轮扫描未发现严格更优可行解，则步长折半 $\Delta_{k+1} = 0.5 \Delta_k$ 并按固定种子生成 1 次小幅联合方向试探，直至 $\Delta < \Delta_{\min}$（默认 `0.01`）。
   - **单调最优追踪与严格预算/收敛终止判据**：
     - 仅当候选满足 `feasible == true` 且 `distance + min_improvement < best_distance`（默认 `min_improvement = 1e-4`）时更新全局最优解，因此历史轨迹中的 `best_distance_so_far` 序列**严格单调非增**；
     - 硬预算护栏：`max_iterations` 默认 `24`、硬上限 `<= 128`；单次渲染区间默认 `<= 10s`，累计渲染时长受 `max_total_render_secs`（默认 `120s`）封顶，防止异常请求耗尽 CPU/内存；
     - 满足任一条件即确定性终止：`best_distance <= target_distance_threshold`（`converged`）、达到 `max_iterations` 或累计时长上限（`budget_exhausted`）、连续无改进轮数达到 `patience` 或步长小于 `min_step`（`stagnated`）。

4. **隔离评估、未收敛安全回滚与事务落地模式**：
   - **零污染隔离评估**：寻优全程仅在内存克隆的候选 `Project` 快照上改参与离线渲染，不修改主干 `TransactionBus`，也不提前污染活动 `PreviewSession`。
   - **落地与未收敛安全回滚规则**：
     - 若达到 `converged`，或调用方显式设置 `rollback_on_non_convergence: false` 且找到满足门禁且 `best_distance < baseline_distance` 的可行解，按 `apply_mode` 落地：
       - `preview`（默认）：将最优参数差异打包为批量 `Command::SetPatchNodeParam`，经单活动 `PreviewSession` 写入候选槽位并同步导出 `DiffOverlaySnapshot`；
       - `commit`：经 `TransactionBus::dispatch_checked`（校验可选 `expected_revision`，冲突返回 `-32001` 与 `RevisionConflict`）原子提交单一事务，完整支持 `undo` 与 `rollback_to_revision`；
       - `dry_run`：仅返回最优参数与收敛轨迹，零状态变更。
     - 若未达到收敛判据且 `rollback_on_non_convergence == true`（默认），或所有候选均触发门禁 `Fail`，或未找到严格优于基线的可行解，**强制执行安全回滚**：不写入 `TransactionBus` 与 `PreviewSession`，主干 `ProjectRevision`、`IdAllocator` 与 Undo/Redo 栈 100% 零变更，返回 `status: "rolled_back"`、`rolled_back: true` 及逐轮诊断轨迹。

5. **新增 MCP Tool 契约（`daw_auto_patch_optimize`）**：
   - 输入契约强制 `#[serde(deny_unknown_fields)]`，包含：`track_id`、可选 `node_ids` / `param_keys`、`target_features`（`TargetAcousticFeatures`）、可选 `weights`（`FeatureWeights`）、`sample_rate_hz`（默认 `48_000`）、`render_seed`、`optimizer_seed`、`start_tick`、`end_tick`、`max_iterations`（默认 `24`，上限 `128`）、`target_distance_threshold`（默认 `0.15`）、`patience`（默认 `6`）、`policy`（统一 `AcousticGatePolicy`）、`apply_mode`（`preview` | `commit` | `dry_run`）、`rollback_on_non_convergence`（默认 `true`）、可选 `expected_revision` 与可选 `label`；
   - 输出契约包含：`status`（`converged` | `applied_best` | `rolled_back`）、`stop_reason`、`rolled_back`、`evaluations`、`optimizer_seed`、`render_seed`、`baseline_distance`、`best_distance`、`baseline_report`、`best_report`、`best_verdict`、`optimized_params`（按 `(node_id, param_key)` 排序的 `{ node_id, param_key, before, after }`）、`trace`（逐轮 `{ iteration, distance, best_distance_so_far, gate_status, accepted }`）及适用时的 `diff_overlay: DiffOverlaySnapshot`。

## Considered Options

- **引入外部机器学习/可微合成（DDSP）或预训练神经编码器（ONNX/Candle）做 Audio-to-Patch**：在复杂真实乐器上理论拟合上限更高，但会引入重型模型权重、推理引擎依赖与跨平台浮点非确定性，直接违背零黑盒依赖、极简纯 Rust 依赖树与逐字节确定性可复现红线。
- **使用梯度有限差分（Finite-Difference SGD / Adam）优化合成器参数**：音频合成器包含离散枚举波形、包络门限与滤波器非线性突变，数值梯度噪声极大且单步需要 $2D$ 次离线渲染，在低预算下不如坐标模式搜索 + 固定种子热启动稳健高效。
- **每轮评估直接向 `TransactionBus` 提交一次事务，失败后再多次 `undo` 回滚**：会污染 Undo 栈、消耗大量 `TransactionId` 与 `ProjectRevision`，且在并发场景下存在中间态暴露风险；在隔离快照上寻优并在收敛后一次性原子落地（或零污染丢弃）更安全干净。
- **在 MCP 层为每种合成器手写启发式“旋钮-特征”规则表**：短期看似针对性强，但每当主线 `#8` 新增物理建模合成器或 FX 节点时都会失效并产生跨 crate 紧耦合；基于 `DspNodeRegistry` 自描述边界的通用白盒寻优器天然兼容全量既有与未来节点。

## Consequences

- `unbound-daw-mcp` 获得完全自主、确定性可复现、零黑盒依赖的白盒音色自动寻优能力，每次寻优均受统一声学门禁保护且在未收敛时零污染安全回滚。
- 与主线 `#8`（`E3-automation-mod-phys-dsp`）严格按 `DspNodeRegistry` 元数据与 `DetailedAcousticReport.timbre_features` 契约解耦：即使某特征维度尚未被特定分析器填充，寻优器亦能优雅按可用维度计分并在扩展特征就绪后自动激活全六维拟合。
- 优化后的 Patch 默认落入 `PreviewSession` 并附带 `DiffOverlaySnapshot`，天然衔接桌面端「智能协同」幽灵态预览与人类一键应用/回滚闭环。
