import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { extractAttachmentUrls, verifyUploadedUrls } from "./verify-visual-upload.mjs";

const MAX_WEBP_BYTES = 1024 * 1024;
const MAX_MP4_BYTES = 4 * 1024 * 1024;
const MIN_MP4_DURATION_SECS = 2.0;
const MAX_MP4_DURATION_SECS = 20.0;
const MIN_WAV_BYTES = 45;
const DEFAULT_REPO = "unbound-ui/unbound-daw";
const DEFAULT_HUB_ISSUE_NUMBER = 29;
const DEFAULT_GOAL_ISSUE_NUMBER = 1;
const DEFAULT_PRESERVED_BOARD_NUMBERS = [28, 60, 89, 119, 132, 144, 157, 184, 200];
const DEFAULT_REQUIRED_SPEC_NUMBERS = [158, 159, 160];
const DEFAULT_API_TIMEOUT_MS = 15000;
const DEFAULT_RETRY_DELAYS_MS = [500, 1500];
const RETRYABLE_HTTP_STATUSES = new Set([429, 502, 503, 504]);
const FORBIDDEN_SKIP_VISUAL_RE = new RegExp("\\[" + "skip-" + "visual(?::\\s*[^\\]]*)?\\]", "i");

const REPO_ROOT = process.cwd();
const MANIFEST_PATH = path.join(REPO_ROOT, ".github", "visual-manifest.toml");
const SCENARIO_PATH = path.join(REPO_ROOT, ".github", "visual-scenarios", "m8-commercial-matrix.json");

function resolveDefaultBoardId(manifestPath = MANIFEST_PATH) {
  if (fs.existsSync(manifestPath)) {
    const toml = fs.readFileSync(manifestPath, "utf8");
    const match = toml.match(/\[\[visual_boards\]\][\s\S]*?^\s*id\s*=\s*"([^"]+)"/m);
    if (match?.[1]) {
      return match[1];
    }
  }
  return "epoch8-workspace";
}

function parseInlineBlock(blockBody) {
  const entries = [];
  const itemRe = /\{([^}]+)\}/g;
  let m;
  while ((m = itemRe.exec(blockBody)) !== null) {
    const body = m[1];
    const id = body.match(/id\s*=\s*"([^"]+)"/)?.[1] ?? "";
    const media = body.match(/media\s*=\s*"([^"]+)"/)?.[1] ?? "";
    const script = body.match(/script\s*=\s*"([^"]*)"/)?.[1] ?? "";
    const audioMatch = body.match(/audio\s*=\s*(true|false)/);
    const peakMatch = body.match(/audio_min_peak_db\s*=\s*(-?[0-9]+(?:\.[0-9]+)?)/);
    const triggerMatch = body.match(/ui_trigger\s*=\s*"([^"]+)"/);
    entries.push({
      id,
      media,
      script,
      audio: audioMatch ? audioMatch[1] === "true" : false,
      audioMinPeakDb: peakMatch ? Number(peakMatch[1]) : null,
      uiTrigger: triggerMatch?.[1] ?? "",
    });
  }
  return entries;
}

function extractInlineEntries(tomlText, key) {
  const blockMatch = tomlText.match(new RegExp(`${key}\\s*=\\s*\\[([\\s\\S]*?)\\]`, "m"));
  if (!blockMatch) {
    return [];
  }
  return parseInlineBlock(blockMatch[1]);
}

function extractAllInlineEntries(tomlText, key) {
  const re = new RegExp(`${key}\\s*=\\s*\\[([\\s\\S]*?)\\]`, "gm");
  const all = [];
  let m;
  while ((m = re.exec(tomlText)) !== null) {
    all.push(...parseInlineBlock(m[1]));
  }
  return all;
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

function readBoxHeader(buf, offset, limit) {
  if (offset + 8 > limit) {
    return null;
  }
  let size = buf.readUInt32BE(offset);
  const type = buf.subarray(offset + 4, offset + 8).toString("ascii");
  let headerSize = 8;
  if (size === 1) {
    if (offset + 16 > limit) {
      return null;
    }
    const bigSize = Number(buf.readBigUInt64BE(offset + 8));
    if (!Number.isSafeInteger(bigSize) || bigSize < 16) {
      return null;
    }
    size = bigSize;
    headerSize = 16;
  } else if (size === 0) {
    size = limit - offset;
  }
  if (size < headerSize || offset + size > limit) {
    return null;
  }
  return { type, offset, size, headerSize, payloadStart: offset + headerSize, end: offset + size };
}

function parseMvhdDuration(buf, moovPayloadStart, moovEnd) {
  let cursor = moovPayloadStart;
  while (cursor + 8 <= moovEnd) {
    const child = readBoxHeader(buf, cursor, moovEnd);
    if (!child) {
      return null;
    }
    if (child.type === "mvhd") {
      const p = child.payloadStart;
      if (p + 20 > child.end) {
        return null;
      }
      const version = buf[p];
      if (version === 0) {
        if (p + 20 > child.end) return null;
        const timescale = buf.readUInt32BE(p + 12);
        const duration = buf.readUInt32BE(p + 16);
        if (timescale === 0) return null;
        return { version, timescale, duration, durationSecs: duration / timescale };
      }
      if (version === 1) {
        if (p + 32 > child.end) return null;
        const timescale = buf.readUInt32BE(p + 20);
        const duration = Number(buf.readBigUInt64BE(p + 24));
        if (timescale === 0 || !Number.isFinite(duration)) return null;
        return { version, timescale, duration, durationSecs: duration / timescale };
      }
      return null;
    }
    cursor = child.end;
  }
  return null;
}

export function inspectIsoBmffMp4(buf) {
  const errors = [];
  if (!buf || buf.length < 24) {
    return { ok: false, errors: ["mp4 buffer too small for ISO BMFF header"], boxes: [] };
  }
  const boxes = [];
  let cursor = 0;
  while (cursor + 8 <= buf.length) {
    const box = readBoxHeader(buf, cursor, buf.length);
    if (!box) {
      errors.push(`corrupt ISO BMFF box at offset ${cursor}`);
      break;
    }
    boxes.push(box);
    cursor = box.end;
  }
  if (boxes.length === 0) {
    errors.push("no top-level ISO BMFF boxes found");
    return { ok: false, errors, boxes };
  }
  if (boxes[0].type !== "ftyp") {
    errors.push(`first ISO BMFF box must be 'ftyp' (got '${boxes[0].type}')`);
  }
  const moovBox = boxes.find((b) => b.type === "moov");
  const mdatBox = boxes.find((b) => b.type === "mdat");
  if (!moovBox) {
    errors.push("missing required 'moov' box");
  }
  if (!mdatBox) {
    errors.push("missing required 'mdat' box");
  }
  const faststart = Boolean(moovBox && mdatBox && moovBox.offset < mdatBox.offset);
  if (moovBox && mdatBox && !faststart) {
    errors.push(`mp4 is not +faststart: moov@${moovBox.offset} appears after mdat@${mdatBox.offset}`);
  }
  let mvhd = null;
  let hasAudioTrack = false;
  if (moovBox) {
    const moovSlice = buf.subarray(moovBox.payloadStart, moovBox.end);
    hasAudioTrack =
      moovSlice.includes(Buffer.from("mp4a", "ascii")) ||
      moovSlice.includes(Buffer.from("soun", "ascii"));
    mvhd = parseMvhdDuration(buf, moovBox.payloadStart, moovBox.end);
    if (!mvhd) {
      errors.push("missing or invalid 'mvhd' box inside 'moov'");
    } else if (mvhd.durationSecs < MIN_MP4_DURATION_SECS) {
      errors.push(`mp4 duration too short (${mvhd.durationSecs.toFixed(2)}s < ${MIN_MP4_DURATION_SECS}s)`);
    } else if (mvhd.durationSecs > MAX_MP4_DURATION_SECS) {
      errors.push(`mp4 duration too long (${mvhd.durationSecs.toFixed(2)}s > ${MAX_MP4_DURATION_SECS}s)`);
    }
  }
  return {
    ok: errors.length === 0,
    errors,
    faststart,
    hasAudioTrack,
    durationSecs: mvhd?.durationSecs ?? null,
    boxes: boxes.map((b) => b.type),
  };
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
  if (
    !/platforms\s*=\s*\[[^\]]*"windows"[^\]]*"linux"[^\]]*\]|platforms\s*=\s*\[[^\]]*"linux"[^\]]*"windows"[^\]]*\]/m.test(
      toml,
    )
  ) {
    errors.push("manifest platforms must include both windows and linux");
  }
  if (
    !/themes\s*=\s*\[[^\]]*"dark"[^\]]*"light"[^\]]*\]|themes\s*=\s*\[[^\]]*"light"[^\]]*"dark"[^\]]*\]/m.test(toml)
  ) {
    errors.push("manifest themes must include both dark and light");
  }

  const states = extractInlineEntries(toml, "states");
  const flows = extractInlineEntries(toml, "flows");
  const allManifestStates = extractAllInlineEntries(toml, "states");
  const allManifestFlows = extractAllInlineEntries(toml, "flows");

  if (states.length === 0) {
    errors.push("manifest must declare at least one state");
  }
  if (flows.length === 0) {
    errors.push("manifest must declare at least one flow");
  }

  for (const entry of [...allManifestStates, ...allManifestFlows]) {
    if (!entry.id) {
      errors.push("manifest entry missing id");
    }
    if (!entry.script || entry.script.trim().length === 0) {
      errors.push(`manifest entry '${entry.id}' has empty script`);
    }
  }
  for (const entry of allManifestStates) {
    if (entry.media !== "webp") {
      errors.push(`manifest state '${entry.id}' must use webp media (got '${entry.media}')`);
    }
  }
  for (const entry of allManifestFlows) {
    if (entry.media !== "mp4") {
      errors.push(`manifest flow '${entry.id}' must use mp4 media (got '${entry.media}')`);
    }
  }

  const scenarioStateMap = new Map((scenario.states ?? []).map((s) => [s.id, s]));
  const scenarioFlowMap = new Map((scenario.flows ?? []).map((f) => [f.id, f]));

  let hasNarrowViewport = false;
  let hasHidpi1280SpotCheck = false;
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
    if (vp && vp.width === 1280 && vp.height === 800 && Number(sc.scaleFactor) >= 1.5) {
      hasHidpi1280SpotCheck = true;
    }
  }
  if (!hasNarrowViewport) {
    errors.push("scenario must include at least one 1024x720 narrow viewport state");
  }
  if (!hasHidpi1280SpotCheck) {
    errors.push("scenario must include at least one 1280x800 @ 1.5x HiDPI spot-check state");
  }

  let hasAudioFlow = false;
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
    if (f.audio || fc.audio) {
      hasAudioFlow = true;
      const minDb = f.audioMinPeakDb ?? fc.audioMinPeakDb;
      if (!Number.isFinite(minDb) || minDb < -50) {
        errors.push(`audio flow '${f.id}' must declare audio_min_peak_db >= -50 (got ${minDb})`);
      }
      if (!f.uiTrigger && !fc.uiTrigger) {
        errors.push(`audio flow '${f.id}' must declare ui_trigger`);
      }
    }
  }

  if (scenario.name === "m8-commercial-matrix") {
    if (!hasAudioFlow) {
      errors.push("m8-commercial-matrix must declare at least one audio-enabled MP4 flow");
    }
    const milestoneTags = new Set(
      (scenario.states ?? [])
        .map((s) => String(s.milestone || ""))
        .flatMap((tag) => tag.split(/[^A-Za-z0-9]+/))
        .filter(Boolean),
    );
    for (const requiredMilestone of ["M5", "M6", "M7", "M8"]) {
      if (!milestoneTags.has(requiredMilestone)) {
        errors.push(`m8-commercial-matrix missing coverage for milestone ${requiredMilestone}`);
      }
    }
  }

  return errors;
}

export function verifyArtifactBundle(artifactsDir, scenarioPath = SCENARIO_PATH) {
  const errors = [];
  const scenario = JSON.parse(fs.readFileSync(scenarioPath, "utf8"));
  const defaultViewport = scenario.viewport ?? { width: 1280, height: 800 };
  const healthPath = path.join(artifactsDir, "driver-health.json");

  let health = null;
  if (!fs.existsSync(healthPath)) {
    errors.push("missing driver-health.json");
  } else {
    health = JSON.parse(fs.readFileSync(healthPath, "utf8"));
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
        errors.push(
          `duplicate state artifact detected (identical SHA-256 ${digest.slice(0, 12)}): ${existing} and ${label}`,
        );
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
      continue;
    }
    if (stat.size > MAX_MP4_BYTES) {
      errors.push(`oversized mp4 artifact (${stat.size} bytes): ${flow.id}.mp4`);
    }
    const mp4Buf = fs.readFileSync(target);
    const mp4Check = inspectIsoBmffMp4(mp4Buf);
    for (const err of mp4Check.errors) {
      errors.push(`${flow.id}.mp4: ${err}`);
    }
    if (flow.audio) {
      if (!mp4Check.hasAudioTrack) {
        errors.push(`${flow.id}.mp4: missing AAC/soun audio track in ISO BMFF moov`);
      }
      const minDb = Number.isFinite(Number(flow.audioMinPeakDb)) ? Number(flow.audioMinPeakDb) : -50;
      const audioCheck = health?.audioChecks?.[flow.id];
      if (!audioCheck || typeof audioCheck !== "object") {
        errors.push(`${flow.id}.mp4: missing audioChecks entry in driver-health.json`);
      } else if (
        audioCheck.pass !== true ||
        typeof audioCheck.measuredPeakDb !== "number" ||
        !Number.isFinite(audioCheck.measuredPeakDb) ||
        audioCheck.measuredPeakDb < minDb
      ) {
        errors.push(
          `${flow.id}.mp4: silent or below-threshold audio track (peak=${audioCheck.measuredPeakDb} dBFS < ${minDb} dBFS)`,
        );
      }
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
      } else if (
        wavBuf.subarray(0, 4).toString("ascii") !== "RIFF" ||
        wavBuf.subarray(8, 12).toString("ascii") !== "WAVE"
      ) {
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
    if (scenario.requireDeliveryCertificate) {
      const deliverySummaryPath = path.join(exportDir, "delivery-compliance-summary.json");
      if (!fs.existsSync(deliverySummaryPath)) {
        errors.push("missing exports/delivery-compliance-summary.json (loudness compliance certificate summary)");
      } else {
        const summary = JSON.parse(fs.readFileSync(deliverySummaryPath, "utf8"));
        if (summary.ok !== true) {
          errors.push("delivery-compliance-summary.json ok is not true");
        }
        if (summary.sha256_verified !== true) {
          errors.push("delivery-compliance-summary.json sha256_verified is not true");
        }
        if (typeof summary.stem_count !== "number" || summary.stem_count < 1) {
          errors.push(`delivery-compliance-summary.json invalid stem_count=${summary.stem_count}`);
        }
        if (typeof summary.target_lufs !== "number" || Math.abs(summary.target_lufs - -14.0) > 0.5) {
          errors.push(`delivery-compliance-summary.json target_lufs=${summary.target_lufs} does not match Spotify -14 LUFS`);
        }
        const jsonCertFile = summary.json_certificate ? path.join(exportDir, summary.json_certificate) : "";
        const mdCertFile = summary.markdown_certificate ? path.join(exportDir, summary.markdown_certificate) : "";
        if (!jsonCertFile || !fs.existsSync(jsonCertFile) || fs.statSync(jsonCertFile).size === 0) {
          errors.push("missing or empty JSON loudness compliance certificate in exports/");
        }
        if (!mdCertFile || !fs.existsSync(mdCertFile) || fs.statSync(mdCertFile).size === 0) {
          errors.push("missing or empty Markdown loudness compliance certificate in exports/");
        }
      }
    }
  }

  return errors;
}

function normalizeLabelNames(labels) {
  if (!Array.isArray(labels)) {
    return [];
  }
  return labels
    .map((item) => (typeof item === "string" ? item : item?.name))
    .filter((name) => typeof name === "string" && name.length > 0);
}

export function verifyHubAndSpecClosure(closureData, options = {}) {
  const mode = options.mode === "advisory" ? "advisory" : "enforce";
  const boardId = options.boardId || resolveDefaultBoardId();
  const hubIssueNumber = Number(options.hubIssue) > 0 ? Number(options.hubIssue) : DEFAULT_HUB_ISSUE_NUMBER;
  const goalIssueNumber = Number(options.goalIssue) > 0 ? Number(options.goalIssue) : DEFAULT_GOAL_ISSUE_NUMBER;
  const requiredSpecs = Array.isArray(options.requiredSpecs)
    ? options.requiredSpecs.map(Number).filter(Number.isFinite)
    : DEFAULT_REQUIRED_SPEC_NUMBERS;
  const requiredMilestones = Array.isArray(options.requiredMilestones)
    ? options.requiredMilestones.map(Number).filter(Number.isFinite)
    : [];
  const errors = [];

  if (!closureData || typeof closureData !== "object") {
    return ["missing closureData payload"];
  }

  if (typeof closureData.prBody === "string" && FORBIDDEN_SKIP_VISUAL_RE.test(closureData.prBody)) {
    errors.push("prBody contains forbidden visual gate skip marker");
  }

  if (closureData.goal !== undefined || options.requireGoal === true) {
    const goal = closureData.goal;
    if (!goal || Number(goal.number) !== goalIssueNumber) {
      errors.push(`goal issue #${goalIssueNumber} metadata missing or invalid`);
    } else if (goal.state !== "open") {
      errors.push(`goal issue #${goalIssueNumber} must remain open (got '${goal.state}')`);
    }
  }

  const hub = closureData.hub;
  const hubIsDiscussion = hub?.carrier === "discussion";
  if (!hub || (!hubIsDiscussion && Number(hub.number) !== hubIssueNumber)) {
    errors.push(`hub issue #${hubIssueNumber} metadata missing or invalid`);
  } else {
    if (hub.state && hub.state !== "open") {
      errors.push(`hub ${hubIsDiscussion ? "discussion" : "issue"} #${hub.number} must remain open`);
    }
    const body = String(hub.body || "");
    if (!body.includes("<!-- visual-hub -->")) {
      errors.push(`hub #${hub.number} missing <!-- visual-hub --> anchor`);
    }
    const boardNum = closureData.board?.number;
    const hasBoardRef =
      body.includes(boardId) ||
      (typeof boardNum === "number" &&
        (body.includes(`#${boardNum}`) ||
          body.includes(`/discussions/${boardNum}`) ||
          body.includes(`/issues/${boardNum}`)));
    if (!hasBoardRef) {
      errors.push(`hub #${hub.number} does not register board '${boardId}'`);
    }
  }

  const board = closureData.board;
  const boardIsDiscussion = board?.carrier === "discussion";
  if (!board) {
    errors.push(`${boardId} visual board metadata missing`);
  } else {
    if (board.state !== "open") {
      errors.push(`visual board #${board.number ?? "?"} must remain open`);
    }
    if (!boardIsDiscussion) {
      const labels = normalizeLabelNames(board.labels);
      if (!labels.includes("visual-board")) {
        errors.push("visual board missing 'visual-board' label");
      }
    }
    if (!String(board.body || "").includes(`<!-- visual-board-id: ${boardId} -->`)) {
      errors.push(`visual board missing <!-- visual-board-id: ${boardId} --> anchor`);
    }
  }

  for (const preserved of Array.isArray(closureData.preservedBoards) ? closureData.preservedBoards : []) {
    if (preserved.state !== "open") {
      errors.push(`preserved visual board #${preserved.number ?? "?"} must remain open`);
    }
  }

  const specs = Array.isArray(closureData.specs) ? closureData.specs : [];
  const specMap = new Map(specs.map((s) => [Number(s.number), s]));
  for (const num of requiredSpecs) {
    const spec = specMap.get(num);
    if (!spec) {
      errors.push(`missing spec issue #${num} in closure status`);
      continue;
    }
    if (mode === "enforce" && spec.state !== "closed") {
      errors.push(`spec issue #${num} must be closed in enforce mode (got '${spec.state}')`);
    }
  }

  if (requiredMilestones.length > 0) {
    const milestones = Array.isArray(closureData.milestones) ? closureData.milestones : [];
    const milestoneMap = new Map(milestones.map((m) => [Number(m.number), m]));
    for (const num of requiredMilestones) {
      const ms = milestoneMap.get(num);
      if (!ms) {
        errors.push(`missing milestone #${num} in closure status`);
        continue;
      }
      if (mode === "enforce") {
        if (ms.state !== "closed") {
          errors.push(`milestone #${num} must be closed in enforce mode (got '${ms.state}')`);
        }
        if (Number(ms.open_issues) !== 0) {
          errors.push(`milestone #${num} still has open_issues=${ms.open_issues}`);
        }
      }
    }
  }

  return errors;
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function githubGetJson(apiPath, { fetchImpl, token, timeoutMs, retryDelaysMs }) {
  const url = `https://api.github.com${apiPath}`;
  const headers = {
    Accept: "application/vnd.github+json",
    "User-Agent": "unbound-daw-closure-gate",
  };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }

  const maxAttempts = 1 + retryDelaysMs.length;
  for (let attempt = 0; attempt < maxAttempts; attempt += 1) {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    let response;
    try {
      response = await fetchImpl(url, { method: "GET", headers, signal: controller.signal });
    } catch (err) {
      clearTimeout(timer);
      if (attempt < retryDelaysMs.length) {
        await sleep(retryDelaysMs[attempt]);
        continue;
      }
      throw new Error(`GitHub API ${apiPath} network error: ${err instanceof Error ? err.message : String(err)}`);
    }
    clearTimeout(timer);

    if (response.ok) {
      return await response.json();
    }

    const status = response.status;
    await response.body?.cancel?.().catch(() => {});
    if (RETRYABLE_HTTP_STATUSES.has(status) && attempt < retryDelaysMs.length) {
      await sleep(retryDelaysMs[attempt]);
      continue;
    }
    throw new Error(`GitHub API ${apiPath} failed with HTTP ${status}`);
  }
  throw new Error(`GitHub API ${apiPath} exhausted retries`);
}

async function githubFetchVisualDiscussions(repo, { fetchImpl, token, timeoutMs }) {
  const [owner, name] = String(repo || "").split("/");
  if (!owner || !name) return [];
  const headers = {
    Accept: "application/vnd.github+json",
    "Content-Type": "application/json",
    "User-Agent": "unbound-daw-closure-gate",
  };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }
  const query = `query($owner:String!,$name:String!){
    repository(owner:$owner,name:$name){
      discussions(first:100, orderBy:{field:UPDATED_AT, direction:DESC}){
        nodes{ number title body closed comments(first:50){ nodes{ body } } }
      }
    }
  }`;
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const response = await fetchImpl("https://api.github.com/graphql", {
      method: "POST",
      headers,
      body: JSON.stringify({ query, variables: { owner, name } }),
      signal: controller.signal,
    });
    clearTimeout(timer);
    if (!response.ok) return [];
    const data = await response.json();
    const nodes = data?.data?.repository?.discussions?.nodes;
    return Array.isArray(nodes) ? nodes : [];
  } catch {
    clearTimeout(timer);
    return [];
  }
}

function simplifyDiscussion(disc) {
  if (!disc || typeof disc !== "object") return null;
  return {
    number: Number(disc.number),
    state: disc.closed ? "closed" : "open",
    carrier: "discussion",
    labels: ["visual-board"],
    body: String(disc.body || ""),
  };
}

function simplifyIssue(issue) {
  if (!issue || typeof issue !== "object") {
    return null;
  }
  return {
    number: Number(issue.number),
    state: issue.state,
    labels: normalizeLabelNames(issue.labels),
    body: String(issue.body || ""),
  };
}

export async function fetchLiveClosureData(options = {}) {
  const repo = options.repo || DEFAULT_REPO;
  const hubIssueNumber = Number(options.hubIssue) > 0 ? Number(options.hubIssue) : DEFAULT_HUB_ISSUE_NUMBER;
  const goalIssueNumber = Number(options.goalIssue) > 0 ? Number(options.goalIssue) : DEFAULT_GOAL_ISSUE_NUMBER;
  const boardId = options.boardId || resolveDefaultBoardId();
  const explicitBoardIssue = Number(options.boardIssue) > 0 ? Number(options.boardIssue) : null;
  const preservedBoardNumbers = Array.isArray(options.preservedBoards)
    ? options.preservedBoards.map(Number).filter(Number.isFinite)
    : DEFAULT_PRESERVED_BOARD_NUMBERS;
  const requiredSpecs = Array.isArray(options.requiredSpecs)
    ? options.requiredSpecs.map(Number).filter(Number.isFinite)
    : DEFAULT_REQUIRED_SPEC_NUMBERS;
  const requiredMilestones = Array.isArray(options.requiredMilestones)
    ? options.requiredMilestones.map(Number).filter(Number.isFinite)
    : [];
  const verifyUploads = Boolean(options.verifyUploads);
  const fetchImpl = options.fetchImpl || globalThis.fetch;
  const token = options.token ?? process.env.GITHUB_TOKEN ?? process.env.GH_TOKEN ?? "";
  const timeoutMs = Number(options.timeoutMs) > 0 ? Number(options.timeoutMs) : DEFAULT_API_TIMEOUT_MS;
  const retryDelaysMs = Array.isArray(options.retryDelaysMs) ? options.retryDelaysMs : DEFAULT_RETRY_DELAYS_MS;

  const reqOpts = { fetchImpl, token, timeoutMs, retryDelaysMs };
  const [goalRaw, discussionsRaw] = await Promise.all([
    githubGetJson(`/repos/${repo}/issues/${goalIssueNumber}`, reqOpts),
    githubFetchVisualDiscussions(repo, reqOpts),
  ]);

  const discHub = discussionsRaw.find((d) => String(d?.body || "").includes("<!-- visual-hub -->")) || null;
  const anchor = `<!-- visual-board-id: ${boardId} -->`;
  const discBoard = discussionsRaw.find((d) => String(d?.body || "").includes(anchor)) || null;
  const useDiscussions = Boolean(discHub || discBoard);

  let hubObj = null;
  let boardObj = null;
  let boardRaw = null;
  let preservedBoards = [];

  if (useDiscussions) {
    hubObj = simplifyDiscussion(discHub);
    boardObj = simplifyDiscussion(discBoard);
    boardRaw = discBoard;
    preservedBoards = discussionsRaw
      .filter((d) => d && d !== discHub && d !== discBoard && String(d.body || "").includes("<!-- visual-board-id:"))
      .map(simplifyDiscussion);
  } else {
    const [hubRaw, boardListRaw] = await Promise.all([
      githubGetJson(`/repos/${repo}/issues/${hubIssueNumber}`, reqOpts),
      githubGetJson(`/repos/${repo}/issues?labels=visual-board&state=all&per_page=100`, reqOpts),
    ]);
    const boardByNumber = new Map();
    for (const item of Array.isArray(boardListRaw) ? boardListRaw : []) {
      boardByNumber.set(Number(item.number), item);
    }
    if (explicitBoardIssue !== null) {
      boardRaw =
        boardByNumber.get(explicitBoardIssue) ??
        (await githubGetJson(`/repos/${repo}/issues/${explicitBoardIssue}`, reqOpts));
    } else {
      for (const item of boardByNumber.values()) {
        if (String(item.body || "").includes(anchor)) {
          boardRaw = item;
          break;
        }
      }
    }
    hubObj = simplifyIssue(hubRaw);
    boardObj = simplifyIssue(boardRaw);
    preservedBoards = await Promise.all(
      preservedBoardNumbers.map(async (num) => {
        const existing = boardByNumber.get(num);
        const raw = existing ?? (await githubGetJson(`/repos/${repo}/issues/${num}`, reqOpts));
        return simplifyIssue(raw);
      }),
    );
  }

  const specs = await Promise.all(
    requiredSpecs.map(async (num) => {
      const raw = await githubGetJson(`/repos/${repo}/issues/${num}`, reqOpts);
      return simplifyIssue(raw);
    }),
  );

  const milestones = await Promise.all(
    requiredMilestones.map(async (num) => {
      const raw = await githubGetJson(`/repos/${repo}/milestones/${num}`, reqOpts);
      return {
        number: Number(raw.number),
        state: raw.state,
        open_issues: Number(raw.open_issues),
        closed_issues: Number(raw.closed_issues),
        title: String(raw.title || ""),
      };
    }),
  );

  let uploadUrls = [];
  if (verifyUploads && boardRaw) {
    const texts = [String(boardRaw.body || "")];
    if (useDiscussions) {
      const discComments = boardRaw.comments?.nodes;
      if (Array.isArray(discComments)) {
        for (const c of discComments) {
          texts.push(String(c?.body || ""));
        }
      }
    } else {
      for (let page = 1; page <= 10; page += 1) {
        const comments = await githubGetJson(
          `/repos/${repo}/issues/${boardRaw.number}/comments?per_page=100&page=${page}`,
          reqOpts,
        );
        if (!Array.isArray(comments) || comments.length === 0) {
          break;
        }
        for (const c of comments) {
          texts.push(String(c?.body || ""));
        }
        if (comments.length < 100) {
          break;
        }
      }
    }
    uploadUrls = extractAttachmentUrls(texts.join("\n"));
  }

  return {
    closureData: {
      goal: simplifyIssue(goalRaw),
      hub: hubObj,
      board: boardObj,
      preservedBoards,
      specs,
      milestones,
    },
    uploadUrls,
  };
}

function makeIsoBox(type, payload) {
  const buf = Buffer.alloc(8 + payload.length);
  buf.writeUInt32BE(buf.length, 0);
  buf.write(type, 4, "ascii");
  payload.copy(buf, 8);
  return buf;
}

export function createSyntheticMp4({ durationSecs = 4.0, faststart = true, includeFtyp = true, withAudio = true } = {}) {
  const ftyp = makeIsoBox("ftyp", Buffer.from("isom\x00\x00\x02\x00isomiso2avc1mp41", "binary"));
  const mvhdPayload = Buffer.alloc(100, 0);
  mvhdPayload[0] = 0;
  mvhdPayload.writeUInt32BE(1000, 12);
  mvhdPayload.writeUInt32BE(Math.round(durationSecs * 1000), 16);
  const mvhd = makeIsoBox("mvhd", mvhdPayload);
  const moovChildren = [mvhd];
  if (withAudio) {
    const hdlr = makeIsoBox("hdlr", Buffer.from("\x00\x00\x00\x00\x00\x00\x00\x00soun\x00\x00\x00\x00", "binary"));
    const mp4a = makeIsoBox("mp4a", Buffer.alloc(16, 0));
    moovChildren.push(makeIsoBox("trak", Buffer.concat([hdlr, mp4a])));
  }
  const moov = makeIsoBox("moov", Buffer.concat(moovChildren));
  const mdat = makeIsoBox("mdat", Buffer.alloc(256, 0x4d));
  const parts = [];
  if (includeFtyp) parts.push(ftyp);
  if (faststart) {
    parts.push(moov, mdat);
  } else {
    parts.push(mdat, moov);
  }
  return Buffer.concat(parts);
}

function createSyntheticWebp(width, height, saltByte) {
  const buf = Buffer.alloc(64, saltByte);
  buf.write("RIFF", 0, "ascii");
  buf.writeUInt32LE(56, 4);
  buf.write("WEBP", 8, "ascii");
  buf.write("VP8X", 12, "ascii");
  buf.writeUInt32LE(10, 16);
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
    JSON.stringify({
      ok: true,
      errors: [],
      skippedActions: 0,
      audioChecks: {
        m8_commercial_release_workflow: {
          audio: true,
          uiTrigger: "daw.transport.play",
          audioMinPeakDb: -50,
          measuredPeakDb: -6.4,
          pass: true,
        },
      },
    }),
  );
  const stateFiles = [
    { name: "m8_core_workspace_arrangement-dark.webp", w: 1600, h: 900 },
    { name: "m8_core_workspace_arrangement-light.webp", w: 1600, h: 900 },
    { name: "m8_session_view_clip_launcher-dark.webp", w: 1600, h: 900 },
    { name: "m8_session_view_clip_launcher-light.webp", w: 1600, h: 900 },
    { name: "m8_mixer_fft_lufs_hidpi-dark.webp", w: 1280, h: 800 },
    { name: "m8_mixer_fft_lufs_hidpi-light.webp", w: 1280, h: 800 },
    { name: "m8_flagship_whitebox_synth_hidpi-dark.webp", w: 1280, h: 800 },
    { name: "m8_flagship_whitebox_synth_hidpi-light.webp", w: 1280, h: 800 },
    { name: "m8_hardware_prefs_dialog-dark.webp", w: 1600, h: 900 },
    { name: "m8_hardware_prefs_dialog-light.webp", w: 1600, h: 900 },
    { name: "m8_archive_relocator_dialog-dark.webp", w: 1600, h: 900 },
    { name: "m8_archive_relocator_dialog-light.webp", w: 1600, h: 900 },
    { name: "m8_streaming_delivery_wizard-dark.webp", w: 1600, h: 900 },
    { name: "m8_streaming_delivery_wizard-light.webp", w: 1600, h: 900 },
    { name: "m8_narrow_viewport_compact_hidpi-dark.webp", w: 1024, h: 720 },
    { name: "m8_narrow_viewport_compact_hidpi-light.webp", w: 1024, h: 720 },
  ];
  for (let idx = 0; idx < stateFiles.length; idx += 1) {
    const f = stateFiles[idx];
    fs.writeFileSync(path.join(baseDir, f.name), createSyntheticWebp(f.w, f.h, 0x30 + idx));
  }
  fs.writeFileSync(
    path.join(baseDir, "m8_commercial_release_workflow.mp4"),
    createSyntheticMp4({ durationSecs: 6.5, faststart: true, withAudio: true }),
  );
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
  fs.writeFileSync(
    path.join(baseDir, "exports", "m8_spotify_master_compliance_certificate.json"),
    JSON.stringify({ preset: "spotify", target_lufs: -14.0, files: [] }),
  );
  fs.writeFileSync(
    path.join(baseDir, "exports", "m8_spotify_master_compliance_certificate.md"),
    "# Loudness Compliance Certificate\n\nTarget: -14.0 LUFS\n",
  );
  fs.writeFileSync(
    path.join(baseDir, "exports", "delivery-compliance-summary.json"),
    JSON.stringify({
      ok: true,
      preset: "spotify",
      target_lufs: -14.0,
      ceiling_dbtp: -1.0,
      json_certificate: "m8_spotify_master_compliance_certificate.json",
      markdown_certificate: "m8_spotify_master_compliance_certificate.md",
      file_count: 5,
      stem_count: 4,
      sha256_verified: true,
    }),
  );
}

async function runLiveApiSelfTest() {
  let transientAttempts = 0;
  let forbiddenAttempts = 0;

  const mockJsonResponse = (status, payload) =>
    new Response(JSON.stringify(payload), {
      status,
      headers: { "Content-Type": "application/json" },
    });

  const mockFetch = async (url) => {
    const u = new URL(url);
    const p = u.pathname + u.search;
    if (p === "/repos/test/repo/issues/1") {
      transientAttempts += 1;
      if (transientAttempts === 1) {
        return mockJsonResponse(503, { message: "service unavailable" });
      }
      return mockJsonResponse(200, { number: 1, state: "open", labels: [], body: "Goal" });
    }
    if (p === "/repos/test/repo/issues/29") {
      return mockJsonResponse(200, {
        number: 29,
        state: "open",
        labels: [{ name: "visual-board" }],
        body: "<!-- visual-hub -->\n| Epoch 8 (`epoch8-workspace`) | https://github.com/test/repo/issues/170 | 0 |",
      });
    }
    if (p === "/repos/test/repo/issues?labels=visual-board&state=all&per_page=100") {
      return mockJsonResponse(200, [
        {
          number: 170,
          state: "open",
          labels: [{ name: "visual-board" }],
          body: "<!-- visual-board-id: epoch8-workspace -->\n![shot](https://github.com/user-attachments/assets/11111111-2222-3333-4444-555555555555)",
        },
        { number: 157, state: "open", labels: [{ name: "visual-board" }], body: "<!-- visual-board-id: epoch8-workspace -->" },
      ]);
    }
    if (p === "/repos/test/repo/issues/170/comments?per_page=100&page=1") {
      return mockJsonResponse(200, []);
    }
    if (p === "/repos/test/repo/issues/158" || p === "/repos/test/repo/issues/159" || p === "/repos/test/repo/issues/160") {
      const num = Number(u.pathname.split("/").pop());
      return mockJsonResponse(200, { number: num, state: "closed", labels: [{ name: "spec" }], body: "" });
    }
    if (p === "/repos/test/repo/milestones/22" || p === "/repos/test/repo/milestones/23" || p === "/repos/test/repo/milestones/24") {
      const num = Number(u.pathname.split("/").pop());
      return mockJsonResponse(200, { number: num, state: "closed", open_issues: 0, closed_issues: 3, title: `M${num}` });
    }
    if (p === "/repos/test/fail/issues/1") {
      forbiddenAttempts += 1;
      return mockJsonResponse(403, { message: "forbidden" });
    }
    return mockJsonResponse(404, { message: "not found" });
  };

  const live = await fetchLiveClosureData({
    repo: "test/repo",
    boardId: "epoch8-workspace",
    preservedBoards: [157],
    requiredSpecs: [158, 159, 160],
    requiredMilestones: [22, 23, 24],
    verifyUploads: true,
    fetchImpl: mockFetch,
    retryDelaysMs: [1, 1],
  });

  if (transientAttempts !== 2) {
    throw new Error(`expected 1 retry after 503, got ${transientAttempts} attempts`);
  }
  if (live.uploadUrls.length !== 1) {
    throw new Error(`expected 1 discovered upload URL on board #170, got ${live.uploadUrls.length}`);
  }
  const liveErrors = verifyHubAndSpecClosure(live.closureData, {
    mode: "enforce",
    boardId: "epoch8-workspace",
    requiredSpecs: [158, 159, 160],
    requiredMilestones: [22, 23, 24],
    requireGoal: true,
  });
  if (liveErrors.length !== 0) {
    throw new Error(`expected mocked live closure to pass enforce, got: ${liveErrors.join("; ")}`);
  }

  let failFastTriggered = false;
  try {
    await fetchLiveClosureData({
      repo: "test/fail",
      preservedBoards: [],
      requiredSpecs: [],
      fetchImpl: mockFetch,
      retryDelaysMs: [1, 1],
    });
  } catch (err) {
    failFastTriggered = String(err?.message || "").includes("403");
  }
  if (!failFastTriggered || forbiddenAttempts !== 1) {
    throw new Error(`expected 403 fail-fast on first attempt (attempts=${forbiddenAttempts})`);
  }

  const server = http.createServer((req, res) => {
    res.writeHead(200, { "Content-Type": "image/webp", "Content-Length": "256" });
    res.end(req.method === "HEAD" ? undefined : Buffer.alloc(256, 0x52));
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  try {
    const port = server.address().port;
    const uploadCheck = await verifyUploadedUrls([`http://127.0.0.1:${port}/board-shot.webp`]);
    if (!uploadCheck.ok) {
      throw new Error(`expected local upload probe to pass, got: ${uploadCheck.errors.join("; ")}`);
    }
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
}

async function runSelfTest() {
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

    const nonFaststartDir = path.join(tmpRoot, "non-faststart");
    createValidFixture(nonFaststartDir);
    fs.writeFileSync(
      path.join(nonFaststartDir, "m8_commercial_release_workflow.mp4"),
      createSyntheticMp4({ durationSecs: 6.5, faststart: false, withAudio: true }),
    );
    const nonFaststartErrs = verifyArtifactBundle(nonFaststartDir);
    if (!nonFaststartErrs.some((e) => e.includes("+faststart"))) {
      throw new Error("expected non-faststart MP4 to fail ISO BMFF check");
    }

    const shortMp4Dir = path.join(tmpRoot, "short-mp4");
    createValidFixture(shortMp4Dir);
    fs.writeFileSync(
      path.join(shortMp4Dir, "m8_commercial_release_workflow.mp4"),
      createSyntheticMp4({ durationSecs: 0.8, faststart: true, withAudio: true }),
    );
    const shortMp4Errs = verifyArtifactBundle(shortMp4Dir);
    if (!shortMp4Errs.some((e) => e.includes("duration too short"))) {
      throw new Error("expected too-short MP4 to fail ISO BMFF duration check");
    }

    const missingFtypDir = path.join(tmpRoot, "no-ftyp");
    createValidFixture(missingFtypDir);
    fs.writeFileSync(
      path.join(missingFtypDir, "m8_commercial_release_workflow.mp4"),
      createSyntheticMp4({ durationSecs: 6.5, faststart: true, includeFtyp: false, withAudio: true }),
    );
    const noFtypErrs = verifyArtifactBundle(missingFtypDir);
    if (!noFtypErrs.some((e) => e.includes("ftyp"))) {
      throw new Error("expected MP4 missing ftyp to fail ISO BMFF check");
    }

    const noAudioTrackDir = path.join(tmpRoot, "no-audio-track");
    createValidFixture(noAudioTrackDir);
    fs.writeFileSync(
      path.join(noAudioTrackDir, "m8_commercial_release_workflow.mp4"),
      createSyntheticMp4({ durationSecs: 6.5, faststart: true, withAudio: false }),
    );
    const noAudioTrackErrs = verifyArtifactBundle(noAudioTrackDir);
    if (!noAudioTrackErrs.some((e) => e.includes("missing AAC/soun audio track"))) {
      throw new Error("expected MP4 missing audio track to fail");
    }

    const silentAudioDir = path.join(tmpRoot, "silent-audio");
    createValidFixture(silentAudioDir);
    fs.writeFileSync(
      path.join(silentAudioDir, "driver-health.json"),
      JSON.stringify({
        ok: true,
        errors: [],
        skippedActions: 0,
        audioChecks: {
          m8_commercial_release_workflow: {
            audio: true,
            uiTrigger: "daw.transport.play",
            audioMinPeakDb: -50,
            measuredPeakDb: -74.5,
            pass: false,
          },
        },
      }),
    );
    const silentAudioErrs = verifyArtifactBundle(silentAudioDir);
    if (!silentAudioErrs.some((e) => e.includes("silent or below-threshold audio track"))) {
      throw new Error("expected silent audio track to fail");
    }

    const missingCertDir = path.join(tmpRoot, "missing-cert");
    createValidFixture(missingCertDir);
    fs.rmSync(path.join(missingCertDir, "exports", "delivery-compliance-summary.json"));
    const missingCertErrs = verifyArtifactBundle(missingCertDir);
    if (!missingCertErrs.some((e) => e.includes("delivery-compliance-summary.json"))) {
      throw new Error("expected missing delivery compliance summary to fail");
    }

    const dupStateDir = path.join(tmpRoot, "dup-state");
    createValidFixture(dupStateDir);
    fs.copyFileSync(
      path.join(dupStateDir, "m8_core_workspace_arrangement-dark.webp"),
      path.join(dupStateDir, "m8_session_view_clip_launcher-dark.webp"),
    );
    const dupErrors = verifyArtifactBundle(dupStateDir);
    if (!dupErrors.some((e) => e.includes("duplicate state artifact"))) {
      throw new Error("expected duplicate state artifact SHA-256 to fail");
    }

    const badDimDir = path.join(tmpRoot, "bad-dim");
    createValidFixture(badDimDir);
    fs.writeFileSync(
      path.join(badDimDir, "m8_narrow_viewport_compact_hidpi-dark.webp"),
      createSyntheticWebp(1280, 800, 0x77),
    );
    const dimErrors = verifyArtifactBundle(badDimDir);
    if (!dimErrors.some((e) => e.includes("webp dimension mismatch"))) {
      throw new Error("expected webp dimension mismatch to fail");
    }

    const validClosure = {
      goal: { number: 1, state: "open" },
      hub: { number: 29, state: "open", body: "<!-- visual-hub -->\n- Epoch 8: #157 (`epoch8-workspace`)" },
      board: {
        number: 157,
        state: "open",
        labels: ["visual-board"],
        body: "<!-- visual-board-id: epoch8-workspace -->\n# Epoch 8",
      },
      preservedBoards: [
        { number: 132, state: "open" },
        { number: 144, state: "open" },
      ],
      specs: [
        { number: 158, state: "closed" },
        { number: 159, state: "closed" },
        { number: 160, state: "closed" },
      ],
      milestones: [
        { number: 22, state: "closed", open_issues: 0 },
        { number: 23, state: "closed", open_issues: 0 },
        { number: 24, state: "closed", open_issues: 0 },
      ],
      prBody: "Refs #158 #159 #160",
    };
    const enforceOpts = {
      mode: "enforce",
      boardId: "epoch8-workspace",
      requiredSpecs: [158, 159, 160],
      requiredMilestones: [22, 23, 24],
      requireGoal: true,
    };
    const enforcePass = verifyHubAndSpecClosure(validClosure, enforceOpts);
    if (enforcePass.length !== 0) {
      throw new Error(`expected enforce closure fixture to pass, got: ${enforcePass.join("; ")}`);
    }

    const syntheticForbiddenMarker = "[" + "skip-" + "visual: refactor]";
    const skipVisualErrs = verifyHubAndSpecClosure(
      { ...validClosure, prBody: syntheticForbiddenMarker },
      enforceOpts,
    );
    if (!skipVisualErrs.some((e) => e.includes("forbidden visual gate skip marker"))) {
      throw new Error("expected forbidden skip marker to fail closure check");
    }

    const closedGoalAdvisory = verifyHubAndSpecClosure(
      { ...validClosure, goal: { number: 1, state: "closed" } },
      { ...enforceOpts, mode: "advisory" },
    );
    if (!closedGoalAdvisory.some((e) => e.includes("goal issue #1"))) {
      throw new Error("expected closed goal #1 to fail even in advisory mode");
    }

    const openSpecsAdvisory = verifyHubAndSpecClosure(
      {
        ...validClosure,
        specs: [
          { number: 158, state: "open" },
          { number: 159, state: "open" },
          { number: 160, state: "open" },
        ],
        milestones: [
          { number: 22, state: "open", open_issues: 1 },
          { number: 23, state: "open", open_issues: 1 },
          { number: 24, state: "open", open_issues: 1 },
        ],
      },
      { ...enforceOpts, mode: "advisory" },
    );
    if (openSpecsAdvisory.length !== 0) {
      throw new Error(`expected open specs/milestones to pass advisory mode, got: ${openSpecsAdvisory.join("; ")}`);
    }

    const openSpecsEnforce = verifyHubAndSpecClosure(
      {
        ...validClosure,
        specs: [
          { number: 158, state: "open" },
          { number: 159, state: "open" },
          { number: 160, state: "open" },
        ],
        milestones: [
          { number: 22, state: "open", open_issues: 2 },
          { number: 23, state: "closed", open_issues: 0 },
          { number: 24, state: "closed", open_issues: 1 },
        ],
      },
      enforceOpts,
    );
    if (openSpecsEnforce.length < 5) {
      throw new Error(`expected enforce mode to flag open specs and milestones, got ${openSpecsEnforce.length}`);
    }
  } finally {
    fs.rmSync(tmpRoot, { recursive: true, force: true });
  }

  await runLiveApiSelfTest();
  console.log("visual coverage self-test passed (HiDPI 1.5x + ISO BMFF MP4 + live GitHub closure + upload probe)");
}

function parseCsvNumbers(raw, fallback) {
  if (!raw || typeof raw !== "string" || raw.trim().length === 0) {
    return fallback;
  }
  return raw
    .split(",")
    .map((s) => Number(s.trim()))
    .filter((n) => Number.isInteger(n) && n > 0);
}

function readArgValue(args, flag) {
  const idx = args.indexOf(flag);
  return idx !== -1 && args[idx + 1] ? args[idx + 1] : null;
}

async function main() {
  const args = process.argv.slice(2);
  if (args.includes("--self-test")) {
    await runSelfTest();
    return;
  }

  const scenarioPath = readArgValue(args, "--scenario") || SCENARIO_PATH;
  const manifestErrors = verifyManifestAndScenario(MANIFEST_PATH, scenarioPath);
  const artifactsDir = readArgValue(args, "--artifacts-dir");
  const bundleErrors = artifactsDir ? verifyArtifactBundle(artifactsDir, scenarioPath) : [];

  const liveGithub = args.includes("--live-github");
  const verifyUploads = args.includes("--verify-uploads");
  const closureFixture = readArgValue(args, "--closure-fixture");
  const closureMode = readArgValue(args, "--closure-mode") || "enforce";
  const repo = readArgValue(args, "--repo") || DEFAULT_REPO;
  const hubIssue = Number(readArgValue(args, "--hub-issue")) || DEFAULT_HUB_ISSUE_NUMBER;
  const goalIssue = Number(readArgValue(args, "--goal-issue")) || DEFAULT_GOAL_ISSUE_NUMBER;
  const boardId = readArgValue(args, "--board-id") || resolveDefaultBoardId();
  const boardIssue = Number(readArgValue(args, "--board-issue")) || null;
  const preservedBoards = parseCsvNumbers(readArgValue(args, "--preserved-boards"), DEFAULT_PRESERVED_BOARD_NUMBERS);
  const requiredSpecs = parseCsvNumbers(readArgValue(args, "--required-specs"), DEFAULT_REQUIRED_SPEC_NUMBERS);
  const requiredMilestones = parseCsvNumbers(readArgValue(args, "--required-milestones"), []);

  const closureErrors = [];
  if (liveGithub) {
    const live = await fetchLiveClosureData({
      repo,
      hubIssue,
      goalIssue,
      boardId,
      boardIssue,
      preservedBoards,
      requiredSpecs,
      requiredMilestones,
      verifyUploads,
    });
    closureErrors.push(
      ...verifyHubAndSpecClosure(live.closureData, {
        mode: closureMode,
        hubIssue,
        goalIssue,
        boardId,
        requiredSpecs,
        requiredMilestones,
        requireGoal: true,
      }),
    );
    if (verifyUploads) {
      if (live.uploadUrls.length === 0) {
        closureErrors.push(`visual board '${boardId}' has zero user-attachments URLs to verify`);
      } else {
        const uploadReport = await verifyUploadedUrls(live.uploadUrls);
        if (!uploadReport.ok) {
          closureErrors.push(...uploadReport.errors.map((e) => `upload probe failed: ${e}`));
        }
      }
    }
  } else if (closureFixture) {
    closureErrors.push(
      ...verifyHubAndSpecClosure(JSON.parse(fs.readFileSync(closureFixture, "utf8")), {
        mode: closureMode,
        hubIssue,
        goalIssue,
        boardId,
        requiredSpecs,
        requiredMilestones,
      }),
    );
  }

  const allErrors = [...manifestErrors, ...bundleErrors, ...closureErrors];
  if (allErrors.length > 0) {
    for (const err of allErrors) {
      console.error(`[visual-coverage] ${err}`);
    }
    process.exit(1);
  }
  console.log("[visual-coverage] manifest, HiDPI, ISO BMFF MP4, and closure check passed");
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (isMain) {
  main().catch((err) => {
    console.error(`[visual-coverage] ${err instanceof Error ? err.message : String(err)}`);
    process.exit(1);
  });
}
