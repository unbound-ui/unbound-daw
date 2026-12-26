# 0005：原生桌面壳架构、`unbound-ui` 依赖锁定与引擎解耦桥接

**Status**: accepted

我们决定在 `crates/unbound-daw/` 中直接实现 `unbound_app::Application`（`init` / `reduce` / `view(&mut ViewBuilder)` / `on_after_layout`）作为 Epoch 1 最小可演奏 DAW 桌面壳宿主，而非使用 `unbound_ui::UnboundApp` 快捷壳；桌面壳通过 `crates/unbound-daw/Cargo.toml` 锁死 `unbound-ui` 上游提交 `rev = "7355db3ba0d38213b6e514397d5b7660a78e7fe3"`，显式设置 `default-features = false` 并勾选 `features = ["control-plane", "offscreen", "surfaces"]`（`dev-dependencies` 中同 `rev` 为 `unbound-app` 启用 `offscreen-test`），在依赖树中物理隔绝 `unbound-webview`、WebView 与 C++ FFI，并在 `.pengj-templates/migrations.toml` 中以 `kind = "cargo-git"`（`manifest_path = "crates/unbound-daw/Cargo.toml"`）登记追踪。全壳统一采用 `unbound-ui-design` 的 `Compact` 密度档位（`SectionDensity::Compact`，24–28px 控件、全纯色 `Solid` 底板、4px 微距）与默认 `ThemeKind::Dark`（显式响应单值环境变量 `UNBOUND_THEME=dark|light`，非法值显式报错），标准交互全面复用 `unbound-widgets`（`TitleBar`、`CommandBar`/`Toolbar`、`SplitPane`/`DockShell`、`Slider`、`NumberBox`、`RadialGauge`、`ToggleButton`、`Segmented`、`StatusBar`、`NoticeHost`），仅实时电平表与简化轨道/音符预览等高频连续数据视口采用 `Draw2dCommand`/`emit_draw_list` 绘制且颜色全走 `unbound_theme::Token`。UI 与核心/音频层通过显式窄接口 `UiEngineBridge` 解耦：写端经统一强类型事务总线提交 `Transaction`（严格区分 `Actor::Human` 与经 `control-plane` 触发的 `Actor::Agent`）及走带/保存/加载/真实 WAV 导出指令，读端仅消费真实 `EngineSnapshot`，严禁任何 UI 本地定时器或随机数伪造走带与电平动画；未连接音频引擎时显式呈现离线态并保持零布局扰动。同时在 `control-plane` 暴露只读 `app.control.inspect`（`EngineSnapshot` 摘要、播放状态、电平值、BPM、导出状态）与语义动作 `app.control.action` / 自定义 `control_commands`，支持 `--export-dir <path>` 确定性导出目录参数，并在 `.pengj-templates/gate.toml` 的 `[ui_copy]` 节锁定 `scan_paths = ["crates/unbound-daw/src"]`、内部词拦截表与窄放行音乐术语规则（`allow_files = []`、`disabled_rules = []`）。

## Considered Options

- **采用 `unbound_ui::UnboundApp` + `run_app` 快捷壳**：样板代码更少，但上游 `desktop.rs` 明确拒绝 `run_app_headless` 下的 `--offscreen` Vulkan 渲染，且偏离声明式 `ViewBuilder` 标准控件体系，会直接阻断自动化离屏冒烟与 `unbound-ui-design` 规范落地。
- **采用 `Balanced`（顶栏 Mica）+ `Compact`（工作区 Solid）混合密度档位**：顶栏更宽敞，但会引入两套控件高度与步距约束，在 `SplitPane`/`DockShell` 交界处增加对齐漂移成本，且削弱 DAW 同屏信息密度。
- **在 Wave 2 独立开发期内置 UI 软时钟/假电平动画**：便于早期演示截图，但直接违背宪法“真可用、真出声、拒绝假壳”红线，且极易将假逻辑残留进主分支。
- **放松 `[ui_copy]` 扫描范围或将模块加入 `allow_files`**：短期减少词表调优成本，但无法从门禁层拦截 ADR/Issue 编号、内部结构名与框架名泄露至用户界面。

## Consequences

- `crates/unbound-daw` 原生打通 `OffscreenTestHarness`、`HeadlessTestHarness`、`KeyboardA11yHarness` 与 `control-plane`，可与 `E1-audio-dsp-engine` 在 Wave 2 无冲突并行开发，并由专职 `Consolidator` 在装配入口零摩擦接入真实 `unbound-daw-audio` 实现。
- `cargo tree -p unbound-daw` 可确定性校验锁定提交与零 `unbound-webview` 依赖，`.pengj-templates/migrations.toml` 与 `.pengj-templates/gate.toml`（`[ui_copy]`）形成上游迁移与 UI 文案防泄露双门禁闭环。
- 多窗口/可分离浮动面板、自定义皮肤/RGB 调色板、旁路 AI 聊天框、完整重度钢琴卷帘编辑与多语言动态切换均显式剪枝并沉淀至 Goal Issue `#1` `Living Fog of War`。
