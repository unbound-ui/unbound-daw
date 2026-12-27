import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const MAX_WEBP_BYTES = 1024 * 1024;
const MAX_MP4_BYTES = 4 * 1024 * 1024;
const MIN_WAV_BYTES = 45;
const REQUIRED_SPEC_NUMBERS = [134, 135, 136];

const REPO_ROOT = process.cwd();
const MANIFEST_PATH = path.join(REPO_ROOT, ".github", "visual-manifest.toml");
const SCENARIO_PATH = path.join(REPO_ROOT, ".github", "visual-scenarios", "epoch6-workspace.json");

function extractInlineEntries(tomlText, key) {
  const blockMatch = tomlText.match(new RegExp(`${key}\\s*=\\s*\\[([\\s\\S]*?)\\]`, "m"));
  if (!blockMatch) {
    return [];
  }
  const entries = [];
  const itemRe = /\{([^}]+)\}/g;
  let m;
  while ((m = itemRe.exec(blockMatch[1])) !== null) {
    const body = m[1];
    const id = body.match(/id\s*=\s*"([^"]+)"/)?.[1] ?? "";
    const media = body.match(/media\s*=\s*"([^"]+)"/)?.[1] ?? "";
    const script = body.match(/script\s*=\s*"([^"]*)"/)?.[1] ?? "";
    entries.push({ id, media, script });
  }
  return entries;
}

export function readWebpDimensions(buf) {
  if (!buf || buf.length < 30) {
    return null;
  }
  if (buf.subarray(0, 4).toString("ascii") !== "RIFF" || buf.subarray(8, 12).toString("ascii") !== "WEBP") {
    return null;
  }
  const chunkType = buf.subarray(12, 16).toString("ascii");
  if (chunkType === "VP8X") {
    const width = 1 + (buf[24] | (buf[25] << 8) | (buf[26] << 16));
    const height = 1 + (buf[27] | (buf[28] << 8) | (buf[29] << 16));
    return { width, height, format: "VP8X" };
  }
  if (chunkType === "VP8 ") {
    if (buf[23] !== 0x9d || buf[24] !== 0x01 || buf[25] !== 0x2a) {
      return null;
    }
    const width = buf.readUInt16LE(26) & 0x3fff;
    const height = buf.readUInt16LE(28) & 0x3fff;
    return { width, height, format: "VP8" };
  }
  if (chunkType === "VP8L") {
    if (buf[20] !== 0x2f) {
      return null;
    }
    const bits = buf.readUInt32LE(21);
    const width = (bits & 0x3fff) + 1;
    const height = ((bits >> 14) & 0x3fff) + 1;
    return { width, height, format: "VP8L" };
  }
  return null;
}

export function verifyManifestAndScenario(manifestPath = MANIFEST_PATH, scenarioPath = SCENARIO_PATH) {
  const errors = [];
  if (!fs.existsSync(manifestPath)) {
    return [`missing manifest: ${manifestPath}`];
  }
  if (!fs.existsSync(scenarioPath)) {
    return [`missing scenario: ${scenarioPath}`];
  }

  const toml = fs.readFileSync(manifestPath, "utf8");
  const scenario = JSON.parse(fs.readFileSync(scenarioPath, "utf8"));

  if (!/^schema_version\s*=\s*2\b/m.test(toml)) {
    errors.push("manifest schema_version must be 2");
  }
  if (!/platforms\s*=\s*\[[^\]]*"windows"[^\]]*"linux"[^\]]*\]|platforms\s*=\s*\[[^\]]*"linux"[^\]]*"windows"[^\]]*\]/m.test(toml)) {
    errors.push("manifest platforms must include both windows and linux");
  }
  if (!/themes\s*=\s*\[[^\]]*"dark"[^\]]*"light"[^\]]*\]|themes\s*=\s*\[[^\]]*"light"[^\]]*"dark"[^\]]*\]/m.test(toml)) {
    errors.push("manifest themes must include both dark and light");
  }

  const states = extractInlineEntries(toml, "states");
  const flows = extractInlineEntries(toml, "flows");

  if (states.length === 0) {
    errors.push("manifest must declare at least one state");
  }
  if (flows.length === 0) {
    errors.push("manifest must declare at least one flow");
  }

  for (const entry of [...states, ...flows]) {
    if (!entry.id) {
      errors.push("manifest entry missing id");
    }
    if (!entry.script || entry.script.trim().length === 0) {
      errors.push(`manifest entry '${entry.id}' has empty script`);
    }
  }

  const scenarioStateMap = new Map((scenario.states ?? []).map((s) => [s.id, s]));
  const scenarioFlowMap = new Map((scenario.flows ?? []).map((f) => [f.id, f]));

  let hasNarrowViewport = false;
  for (const s of states) {
    if (s.media !== "webp") {
      errors.push(`state '${s.id}' must use webp media`);
    }
    const sc = scenarioStateMap.get(s.id);
    if (!sc) {
      errors.push(`state '${s.id}' missing in scenario json`);
      continue;
    }
    const themes = sc.themes ?? [];
    if (!themes.includes("dark") || !themes.includes("light")) {
      errors.push(`state '${s.id}' must declare both dark and light themes`);
    }
    const vp = sc.viewport ?? scenario.viewport;
    if (vp && vp.width === 1024 && vp.height === 720) {
      hasNarrowViewport = true;
    }
  }
  if (!hasNarrowViewport) {
    errors.push("scenario must include at least one 1024x720 narrow viewport state");
  }

  for (const f of flows) {
    if (f.media !== "mp4") {
      errors.push(`flow '${f.id}' must use mp4 media`);
    }
    const fc = scenarioFlowMap.get(f.id);
    if (!fc) {
      errors.push(`flow '${f.id}' missing in scenario json`);
      continue;
    }
    if (!fc.initialTheme) {
      errors.push(`flow '${f.id}' must declare initialTheme`);
    }
    const tiers = fc.dwellTiers ?? scenario.dwellTiers;
    if (!tiers || tiers.transition < 200 || tiers.transition > 300) {
      errors.push(`flow '${f.id}' transition dwell must be 200-300ms`);
    }
    if (!tiers || tiers.milestone < 600 || tiers.milestone > 800) {
      errors.push(`flow '${f.id}' milestone dwell must be 600-800ms`);
    }
    const milestones = (fc.steps ?? []).filter((st) => st.dwellTier === "milestone").length;
    if (milestones < 3) {
      errors.push(`flow '${f.id}' must declare at least 3 milestone dwell steps (found ${milestones})`);
    }
  }

  return errors;
}

export function verifyArtifactBundle(artifactsDir, scenarioPath = SCENARIO_PATH) {
  const errors = [];
  const scenario = JSON.parse(fs.readFileSync(scenarioPath, "utf8"));
  const defaultViewport = scenario.viewport ?? { width: 1280, height: 800 };
  const healthPath = path.join(artifactsDir, "driver-health.json");

  if (!fs.existsSync(healthPath)) {
    errors.push("missing driver-health.json");
  } else {
    const health = JSON.parse(fs.readFileSync(healthPath, "utf8"));
    if (health.ok !== true) {
      errors.push("driver-health.json ok is not true");
    }
    if (Array.isArray(health.errors) && health.errors.length > 0) {
      errors.push(`driver-health.json reported errors: ${health.errors.join("; ")}`);
    }
    if (typeof health.skippedActions === "number" && health.skippedActions > 0) {
      errors.push(`driver-health.json reported skippedActions=${health.skippedActions}`);
    }
  }

  const stateHashes = new Map();
  for (const state of scenario.states ?? []) {
    const themes = state.themes ?? ["dark", "light"];
    const expectedVp = state.viewport ?? defaultViewport;
    for (const theme of themes) {
      const candidate = path.join(artifactsDir, `${state.id}-${theme}.webp`);
      const fallback = path.join(artifactsDir, `${state.id}.webp`);
      const target = fs.existsSync(candidate) ? candidate : fallback;
      if (!fs.existsSync(target)) {
        errors.push(`missing state artifact for ${state.id} (${theme})`);
        continue;
      }
      const stat = fs.statSync(target);
      if (stat.size === 0) {
        errors.push(`empty state artifact: ${path.basename(target)}`);
        continue;
      }
      if (stat.size > MAX_WEBP_BYTES) {
        errors.push(`oversized webp artifact (${stat.size} bytes): ${path.basename(target)}`);
      }
      const rawBuf = fs.readFileSync(target);
      const dims = readWebpDimensions(rawBuf);
      if (!dims) {
        errors.push(`invalid webp header: ${path.basename(target)}`);
      } else if (dims.width !== expectedVp.width || dims.height !== expectedVp.height) {
        errors.push(
          `webp dimension mismatch for ${path.basename(target)}: got ${dims.width}x${dims.height}, expected ${expectedVp.width}x${expectedVp.height}`,
        );
      }
      const digest = crypto.createHash("sha256").update(rawBuf).digest("hex");
      const label = `${state.id} (${theme})`;
      const existing = stateHashes.get(digest);
      if (existing) {
        errors.push(`duplicate state artifact detected (identical SHA-256 ${digest.slice(0, 12)}): ${existing} and ${label}`);
      } else {
        stateHashes.set(digest, label);
      }
    }
  }

  for (const flow of scenario.flows ?? []) {
    const target = path.join(artifactsDir, `${flow.id}.mp4`);
    if (!fs.existsSync(target)) {
      errors.push(`missing flow artifact: ${flow.id}.mp4`);
      continue;
    }
    const stat = fs.statSync(target);
    if (stat.size === 0) {
      errors.push(`empty flow artifact: ${flow.id}.mp4`);
    }
    if (stat.size > MAX_MP4_BYTES) {
      errors.push(`oversized mp4 artifact (${stat.size} bytes): ${flow.id}.mp4`);
    }
  }

  const exportDir = path.join(artifactsDir, "exports");
  if (!fs.existsSync(exportDir)) {
    errors.push("missing exports directory");
  } else {
    const wavFiles = fs.readdirSync(exportDir).filter((name) => name.endsWith(".wav"));
    if (wavFiles.length === 0) {
      errors.push("no exported wav file found");
    } else {
      const preferred = wavFiles.includes("unbound-daw-mixdown.wav") ? "unbound-daw-mixdown.wav" : wavFiles[0];
      const wavPath = path.join(exportDir, preferred);
      const wavBuf = fs.readFileSync(wavPath);
      if (wavBuf.length < MIN_WAV_BYTES) {
        errors.push(`exported wav too small (${wavBuf.length} bytes)`);
      } else if (wavBuf.subarray(0, 4).toString("ascii") !== "RIFF" || wavBuf.subarray(8, 12).toString("ascii") !== "WAVE") {
        errors.push("exported wav missing valid RIFF/WAVE header");
      }
    }
    const acousticPath = path.join(exportDir, "acoustic-report.json");
    if (!fs.existsSync(acousticPath)) {
      errors.push("missing exports/acoustic-report.json");
    } else {
      const report = JSON.parse(fs.readFileSync(acousticPath, "utf8"));
      if (typeof report.integrated_lufs !== "number" || !Number.isFinite(report.integrated_lufs)) {
        errors.push("acoustic-report.json invalid integrated_lufs");
      }
      if (typeof report.peak_dbfs !== "number" || !Number.isFinite(report.peak_dbfs)) {
        errors.push("acoustic-report.json invalid peak_dbfs");
      }
      if (report.clip_sample_count !== 0) {
        errors.push(`acoustic-report.json clip_sample_count=${report.clip_sample_count}`);
      }
      if (report.nan_inf_count !== 0) {
        errors.push(`acoustic-report.json nan_inf_count=${report.nan_inf_count}`);
      }
    }
  }

  return errors;
}

export function verifyHubAndSpecClosure(closureData, options = {}) {
  const mode = options.mode === "enforce" ? "enforce" : "advisory";
  const boardId = options.boardId || "epoch6-workspace";
  const errors = [];

  if (!closureData || typeof closureData !== "object") {
    return ["missing closureData payload"];
  }

  const hub = closureData.hub;
  if (!hub || hub.number !== 29) {
    errors.push("hub issue #29 metadata missing or invalid");
  } else {
    const body = String(hub.body || "");
    if (!body.includes("<!-- visual-hub -->")) {
      errors.push("hub #29 missing <!-- visual-hub --> anchor");
    }
    const boardNum = closureData.board?.number;
    const hasBoardRef =
      body.includes(boardId) || (typeof boardNum === "number" && body.includes(`#${boardNum}`));
    if (!hasBoardRef) {
      errors.push(`hub #29 does not register board '${boardId}'`);
    }
  }

  const board = closureData.board;
  if (!board) {
    errors.push("epoch6 visual board metadata missing");
  } else {
    if (board.state !== "open") {
      errors.push(`visual board #${board.number ?? "?"} must remain open`);
    }
    const labels = Array.isArray(board.labels) ? board.labels : [];
    if (!labels.includes("visual-board")) {
      errors.push("visual board missing 'visual-board' label");
    }
    if (!String(board.body || "").includes(`<!-- visual-board-id: ${boardId} -->`)) {
      errors.push(`visual board missing <!-- visual-board-id: ${boardId} --> anchor`);
    }
  }

  const specs = Array.isArray(closureData.specs) ? closureData.specs : [];
  const specMap = new Map(specs.map((s) => [Number(s.number), s]));
  for (const num of REQUIRED_SPEC_NUMBERS) {
    const spec = specMap.get(num);
    if (!spec) {
      errors.push(`missing spec issue #${num} in closure status`);
      continue;
    }
    if (mode === "enforce" && spec.state !== "closed") {
      errors.push(`spec issue #${num} must be closed in enforce mode (got '${spec.state}')`);
    }
  }

  return errors;
}

function createSyntheticWebp(width, height, saltByte) {
  const buf = Buffer.alloc(64, saltByte);
  buf.write("RIFF", 0, "ascii");
  buf.writeUInt32LE(56, 4);
  buf.write("WEBP", 8, "ascii");
  buf.write("VP8X", 12, "ascii");
  buf.writeUInt32LE(10, 16);
  buf[20] = 0;
  buf[21] = 0;
  buf[22] = 0;
  buf[23] = 0;
  const wMinus1 = width - 1;
  const hMinus1 = height - 1;
  buf[24] = wMinus1 & 0xff;
  buf[25] = (wMinus1 >> 8) & 0xff;
  buf[26] = (wMinus1 >> 16) & 0xff;
  buf[27] = hMinus1 & 0xff;
  buf[28] = (hMinus1 >> 8) & 0xff;
  buf[29] = (hMinus1 >> 16) & 0xff;
  return buf;
}

function createValidFixture(baseDir) {
  fs.mkdirSync(path.join(baseDir, "exports"), { recursive: true });
  fs.writeFileSync(
    path.join(baseDir, "driver-health.json"),
    JSON.stringify({ ok: true, errors: [], skippedActions: 0 }),
  );
  const stateFiles = [
    { name: "project_bundle_and_waveform-dark.webp", w: 1280, h: 800 },
    { name: "project_bundle_and_waveform-light.webp", w: 1280, h: 800 },
    { name: "audio_capture_and_hotplug_hud-dark.webp", w: 1280, h: 800 },
    { name: "audio_capture_and_hotplug_hud-light.webp", w: 1280, h: 800 },
    { name: "automix_and_export_loudness-dark.webp", w: 1280, h: 800 },
    { name: "automix_and_export_loudness-light.webp", w: 1280, h: 800 },
    { name: "narrow_hidpi_chrome_polish-dark.webp", w: 1024, h: 720 },
    { name: "narrow_hidpi_chrome_polish-light.webp", w: 1024, h: 720 },
  ];
  for (let idx = 0; idx < stateFiles.length; idx += 1) {
    const f = stateFiles[idx];
    fs.writeFileSync(path.join(baseDir, f.name), createSyntheticWebp(f.w, f.h, 0x30 + idx));
  }
  for (const name of ["daw_e6_full_workflow.mp4"]) {
    fs.writeFileSync(path.join(baseDir, name), Buffer.alloc(4096, 0x4d));
  }
  const wav = Buffer.alloc(128, 0);
  wav.write("RIFF", 0, "ascii");
  wav.writeUInt32LE(120, 4);
  wav.write("WAVE", 8, "ascii");
  fs.writeFileSync(path.join(baseDir, "exports", "unbound-daw-mixdown.wav"), wav);
  fs.writeFileSync(
    path.join(baseDir, "exports", "acoustic-report.json"),
    JSON.stringify({
      wav_file_name: "unbound-daw-mixdown.wav",
      wav_bytes: 128,
      sample_rate_hz: 48000,
      integrated_lufs: -14.2,
      peak_dbfs: -1.8,
      true_peak_dbtp: -1.6,
      clip_sample_count: 0,
      nan_inf_count: 0,
    }),
  );
}

function runSelfTest() {
  const manifestErrors = verifyManifestAndScenario();
  if (manifestErrors.length > 0) {
    throw new Error(`manifest self-test failed: ${manifestErrors.join("; ")}`);
  }

  const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), "unbound-daw-visual-test-"));
  try {
    const validDir = path.join(tmpRoot, "valid");
    createValidFixture(validDir);
    const validErrors = verifyArtifactBundle(validDir);
    if (validErrors.length !== 0) {
      throw new Error(`expected valid fixture to pass, got: ${validErrors.join("; ")}`);
    }

    const skippedDir = path.join(tmpRoot, "skipped");
    createValidFixture(skippedDir);
    fs.writeFileSync(
      path.join(skippedDir, "driver-health.json"),
      JSON.stringify({ ok: true, errors: [], skippedActions: 1 }),
    );
    if (verifyArtifactBundle(skippedDir).length === 0) {
      throw new Error("expected skippedActions > 0 to fail");
    }

    const healthErrDir = path.join(tmpRoot, "health-err");
    createValidFixture(healthErrDir);
    fs.writeFileSync(
      path.join(healthErrDir, "driver-health.json"),
      JSON.stringify({ ok: false, errors: ["target not found"], skippedActions: 0 }),
    );
    if (verifyArtifactBundle(healthErrDir).length === 0) {
      throw new Error("expected driver-health error to fail");
    }

    const emptyMediaDir = path.join(tmpRoot, "empty-media");
    createValidFixture(emptyMediaDir);
    fs.writeFileSync(path.join(emptyMediaDir, "project_bundle_and_waveform-dark.webp"), Buffer.alloc(0));
    if (verifyArtifactBundle(emptyMediaDir).length === 0) {
      throw new Error("expected empty media file to fail");
    }

    const smallWavDir = path.join(tmpRoot, "small-wav");
    createValidFixture(smallWavDir);
    fs.writeFileSync(path.join(smallWavDir, "exports", "unbound-daw-mixdown.wav"), Buffer.alloc(44, 0));
    if (verifyArtifactBundle(smallWavDir).length === 0) {
      throw new Error("expected wav <= 44 bytes to fail");
    }

    const dupStateDir = path.join(tmpRoot, "dup-state");
    createValidFixture(dupStateDir);
    fs.copyFileSync(
      path.join(dupStateDir, "audio_capture_and_hotplug_hud-dark.webp"),
      path.join(dupStateDir, "automix_and_export_loudness-dark.webp"),
    );
    const dupErrors = verifyArtifactBundle(dupStateDir);
    if (!dupErrors.some((e) => e.includes("duplicate state artifact"))) {
      throw new Error("expected duplicate state artifact SHA-256 to fail");
    }

    const badDimDir = path.join(tmpRoot, "bad-dim");
    createValidFixture(badDimDir);
    fs.writeFileSync(
      path.join(badDimDir, "narrow_hidpi_chrome_polish-dark.webp"),
      createSyntheticWebp(1280, 800, 0x77),
    );
    const dimErrors = verifyArtifactBundle(badDimDir);
    if (!dimErrors.some((e) => e.includes("webp dimension mismatch"))) {
      throw new Error("expected webp dimension mismatch to fail");
    }

    const validClosure = {
      hub: { number: 29, body: "<!-- visual-hub -->\n- Epoch 6: #145 (`epoch6-workspace`)" },
      board: {
        number: 145,
        state: "open",
        labels: ["visual-board"],
        body: "<!-- visual-board-id: epoch6-workspace -->\n# Epoch 6",
      },
      specs: [
        { number: 134, state: "open" },
        { number: 135, state: "open" },
        { number: 136, state: "open" },
      ],
    };
    const advisoryErrs = verifyHubAndSpecClosure(validClosure, { mode: "advisory" });
    if (advisoryErrs.length !== 0) {
      throw new Error(`expected advisory closure fixture to pass, got: ${advisoryErrs.join("; ")}`);
    }
    const enforceErrs = verifyHubAndSpecClosure(validClosure, { mode: "enforce" });
    if (enforceErrs.length !== 3) {
      throw new Error(`expected enforce closure fixture to flag 3 open specs, got ${enforceErrs.length}`);
    }
    const unregisteredHubErrs = verifyHubAndSpecClosure(
      { ...validClosure, hub: { number: 29, body: "<!-- visual-hub -->\nonly epoch5" } },
      { mode: "advisory" },
    );
    if (!unregisteredHubErrs.some((e) => e.includes("does not register board"))) {
      throw new Error("expected unregistered hub #29 to fail closure verification");
    }
  } finally {
    fs.rmSync(tmpRoot, { recursive: true, force: true });
  }

  console.log("visual coverage self-test passed (2 positive + 8 negative cases)");
}

function main() {
  const args = process.argv.slice(2);
  if (args.includes("--self-test")) {
    runSelfTest();
    return;
  }

  const manifestErrors = verifyManifestAndScenario();
  const artifactsIdx = args.indexOf("--artifacts-dir");
  const bundleErrors =
    artifactsIdx !== -1 && args[artifactsIdx + 1]
      ? verifyArtifactBundle(args[artifactsIdx + 1])
      : [];

  const closureIdx = args.indexOf("--closure-fixture");
  const modeIdx = args.indexOf("--closure-mode");
  const closureMode = modeIdx !== -1 && args[modeIdx + 1] ? args[modeIdx + 1] : "advisory";
  const closureErrors =
    closureIdx !== -1 && args[closureIdx + 1]
      ? verifyHubAndSpecClosure(JSON.parse(fs.readFileSync(args[closureIdx + 1], "utf8")), {
          mode: closureMode,
        })
      : [];

  const allErrors = [...manifestErrors, ...bundleErrors, ...closureErrors];
  if (allErrors.length > 0) {
    for (const err of allErrors) {
      console.error(`[visual-coverage] ${err}`);
    }
    process.exit(1);
  }
  console.log("[visual-coverage] manifest and scenario coverage check passed");
}

main();
