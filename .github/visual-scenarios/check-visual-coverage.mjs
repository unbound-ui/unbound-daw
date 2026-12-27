import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const MAX_WEBP_BYTES = 1024 * 1024;
const MAX_MP4_BYTES = 4 * 1024 * 1024;
const MIN_WAV_BYTES = 45;

const REPO_ROOT = process.cwd();
const MANIFEST_PATH = path.join(REPO_ROOT, ".github", "visual-manifest.toml");
const SCENARIO_PATH = path.join(REPO_ROOT, ".github", "visual-scenarios", "epoch5-workspace.json");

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

  const scenarioStateIds = new Set((scenario.states ?? []).map((s) => s.id));
  const scenarioFlowIds = new Set((scenario.flows ?? []).map((f) => f.id));

  for (const s of states) {
    if (s.media !== "webp") {
      errors.push(`state '${s.id}' must use webp media`);
    }
    if (!scenarioStateIds.has(s.id)) {
      errors.push(`state '${s.id}' missing in scenario json`);
    }
  }
  for (const f of flows) {
    if (f.media !== "mp4") {
      errors.push(`flow '${f.id}' must use mp4 media`);
    }
    if (!scenarioFlowIds.has(f.id)) {
      errors.push(`flow '${f.id}' missing in scenario json`);
    }
  }

  return errors;
}

export function verifyArtifactBundle(artifactsDir, scenarioPath = SCENARIO_PATH) {
  const errors = [];
  const scenario = JSON.parse(fs.readFileSync(scenarioPath, "utf8"));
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
    const themes = state.themes ?? ["dark"];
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
      const digest = crypto.createHash("sha256").update(fs.readFileSync(target)).digest("hex");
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
      const wavPath = path.join(exportDir, wavFiles[0]);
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

function createValidFixture(baseDir) {
  fs.mkdirSync(path.join(baseDir, "exports"), { recursive: true });
  fs.writeFileSync(
    path.join(baseDir, "driver-health.json"),
    JSON.stringify({ ok: true, errors: [], skippedActions: 0 }),
  );
  const stateFiles = [
    "timeline_audio_clip_waveform-dark.webp",
    "timeline_audio_clip_waveform-light.webp",
    "midi_record_hud_active-dark.webp",
    "automix_panel_ready-dark.webp",
    "mixer_and_export_clean-dark.webp",
  ];
  for (let idx = 0; idx < stateFiles.length; idx += 1) {
    fs.writeFileSync(path.join(baseDir, stateFiles[idx]), Buffer.alloc(1024, 0x50 + idx));
  }
  for (const name of ["daw_e5_full_workflow.mp4"]) {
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
    fs.writeFileSync(path.join(emptyMediaDir, "timeline_audio_clip_waveform-dark.webp"), Buffer.alloc(0));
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
      path.join(dupStateDir, "automix_panel_ready-dark.webp"),
      path.join(dupStateDir, "mixer_and_export_clean-dark.webp"),
    );
    const dupErrors = verifyArtifactBundle(dupStateDir);
    if (!dupErrors.some((e) => e.includes("duplicate state artifact"))) {
      throw new Error("expected duplicate state artifact SHA-256 to fail");
    }
  } finally {
    fs.rmSync(tmpRoot, { recursive: true, force: true });
  }

  console.log("visual coverage self-test passed (1 positive + 5 negative cases)");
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

  const allErrors = [...manifestErrors, ...bundleErrors];
  if (allErrors.length > 0) {
    for (const err of allErrors) {
      console.error(`[visual-coverage] ${err}`);
    }
    process.exit(1);
  }
  console.log("[visual-coverage] manifest and scenario coverage check passed");
}

main();
