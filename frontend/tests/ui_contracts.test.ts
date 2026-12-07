import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  type BatteryStateDto,
  type ButtonMappingDto,
  type DpiConfigurationDto,
  type MacroDefinitionDto,
  type PerformanceSettingsDto,
  formatBatteryDisplay,
  formatSupportLevelLabel,
  formatSyncStatusLabel,
} from "../src/services/contracts.ts";
import {
  MAX_MACROS,
  PendingChangesTracker,
  canCreateMacro,
  formatExecutionOriginBadge,
  validateButtonMapping,
  validateDpiConfiguration,
  validateMacroDefinition,
  validatePerformanceSettings,
} from "../src/services/validation.ts";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const FRONTEND_ROOT = path.resolve(__dirname, "..");

function collectSourceFiles(dir: string): string[] {
  const out: string[] = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...collectSourceFiles(full));
    } else if (/\.(ts|css|html)$/.test(entry.name)) {
      out.push(full);
    }
  }
  return out;
}

test("UI source code contains strictly zero emojis (FR-019)", () => {
  // Match Unicode pictographs/emojis across Extended_Pictographic & Regional Indicators
  const emojiRegex = /\p{Extended_Pictographic}/u;
  const files = [
    path.join(FRONTEND_ROOT, "index.html"),
    ...collectSourceFiles(path.join(FRONTEND_ROOT, "src")),
  ];
  assert.ok(files.length >= 10, "expected all UI source files to be scanned");
  for (const file of files) {
    const content = fs.readFileSync(file, "utf8");
    const match = emojiRegex.exec(content);
    assert.equal(
      match,
      null,
      `Found prohibited emoji '${match?.[0] ?? ""}' in ${path.relative(FRONTEND_ROOT, file)}`,
    );
  }
});

test("Battery display formats WaitingInitialReading as '--%' before valid reading (SC-008)", () => {
  const waiting: BatteryStateDto = {
    status: "WaitingInitialReading",
    percentage: null,
    is_charging: null,
    raw_percentage: null,
    updated_at_ms: null,
  };
  assert.equal(formatBatteryDisplay(waiting).text, "--%");

  const valid: BatteryStateDto = {
    status: "Valid",
    percentage: 85,
    is_charging: true,
    raw_percentage: 85,
    updated_at_ms: 1700000000000,
  };
  assert.equal(formatBatteryDisplay(valid).text, "85%");
  assert.match(formatBatteryDisplay(valid).detail, /Carregando/);
});

test("Support level, execution origin, and sync status labels remain explicit", () => {
  assert.match(formatSupportLevelLabel("Proven"), /Proven/);
  assert.match(formatSupportLevelLabel("Simulated"), /Simulated/);
  assert.equal(formatSupportLevelLabel("Unimplemented"), "Unimplemented");
  assert.equal(formatExecutionOriginBadge("RealHardware"), "Hardware Real");
  assert.equal(formatExecutionOriginBadge("Simulated"), "Simulado");
  assert.match(formatSyncStatusLabel("Diverged"), /Diverged/);
  assert.match(formatSyncStatusLabel("UnverifiedHardwareState"), /UnverifiedHardwareState/);
});

test("Preventive DPI and performance validators enforce domain bounds and Aplicar pending state", () => {
  const validDpi: DpiConfigurationDto = {
    stages: [
      { index: 1, dpi: 800, color_hex: "#3B82F6", enabled: true },
      { index: 2, dpi: 1600, color_hex: "#10B981", enabled: true },
    ],
    active_stage_index: 0,
  };
  assert.deepEqual(validateDpiConfiguration(validDpi), []);

  const invalidDpi: DpiConfigurationDto = {
    stages: [{ index: 1, dpi: 825, color_hex: "bad", enabled: false }],
    active_stage_index: 2,
  };
  assert.ok(validateDpiConfiguration(invalidDpi).length >= 3);

  const validPerf: PerformanceSettingsDto = {
    polling_rate_hz: 1000,
    lod: "Low",
    motion_sync: true,
    angle_snap: false,
    ripple_control: false,
    debounce_ms: 4,
  };
  assert.deepEqual(validatePerformanceSettings(validPerf), []);

  const invalidPerf: PerformanceSettingsDto = {
    ...validPerf,
    debounce_ms: 25,
  };
  assert.equal(validatePerformanceSettings(invalidPerf).length, 1);

  const tracker = new PendingChangesTracker();
  assert.equal(tracker.isPending(), false);
  tracker.markDirty();
  assert.equal(tracker.isPending(), true);
  tracker.markApplied();
  assert.equal(tracker.isPending(), false);
});

test("Button mapping validation enforces 8 slots and PrimaryButtonProtected (SC-004)", () => {
  const withoutPrimary: ButtonMappingDto = {
    slots: [1, 2, 3, 4, 5, 6, 7, 8].map((id) => ({
      physical_id: id,
      action_kind: "SecondaryClick",
      action_value: null,
    })),
  };
  const errs = validateButtonMapping(withoutPrimary, new Set());
  assert.ok(errs.some((e) => e.includes("PrimaryButtonProtected")));

  const validMapping: ButtonMappingDto = {
    slots: [
      { physical_id: 1, action_kind: "PrimaryClick", action_value: null },
      { physical_id: 2, action_kind: "SecondaryClick", action_value: null },
      { physical_id: 3, action_kind: "MiddleClick", action_value: null },
      { physical_id: 4, action_kind: "Forward", action_value: null },
      { physical_id: 5, action_kind: "Back", action_value: null },
      { physical_id: 6, action_kind: "DpiCycle", action_value: null },
      { physical_id: 7, action_kind: "Disabled", action_value: null },
      { physical_id: 8, action_kind: "MacroRef", action_value: "m1" },
    ],
  };
  assert.deepEqual(validateButtonMapping(validMapping, new Set(["m1"])), []);
  assert.equal(validateButtonMapping(validMapping, new Set()).length, 1);
});

test("Macro validation enforces 32-macro limit and event/delay constraints (SC-005)", () => {
  assert.equal(canCreateMacro(MAX_MACROS - 1).allowed, true);
  assert.equal(canCreateMacro(MAX_MACROS).allowed, false);

  const validMacro: MacroDefinitionDto = {
    id: "m1",
    name: "Quick Burst",
    repeat_mode: "Count(2)",
    events: [
      { kind: "MouseDown", code: "Left", delay_ms: 15 },
      { kind: "MouseUp", code: "Left", delay_ms: 20 },
    ],
  };
  assert.deepEqual(validateMacroDefinition(validMacro), []);

  const invalidMacro: MacroDefinitionDto = {
    id: " ",
    name: "",
    repeat_mode: "Count(0)",
    events: [],
  };
  assert.ok(validateMacroDefinition(invalidMacro).length >= 3);
});

test("ButtonsPanel keeps Back/Forward labels and physical side-slot hints aligned", () => {
  const buttonsPanelPath = path.join(FRONTEND_ROOT, "src", "components", "ButtonsPanel.ts");
  const src = fs.readFileSync(buttonsPanelPath, "utf8");
  assert.match(src, /value:\s*"Forward",\s*label:\s*"Avancar \(Forward\)"/);
  assert.match(src, /value:\s*"Back",\s*label:\s*"Voltar \(Back\)"/);
  assert.match(src, /4:\s*\{\s*title:\s*"Botao 4",\s*hint:\s*"Lateral traseiro \(Voltar\)"/);
  assert.match(src, /5:\s*\{\s*title:\s*"Botao 5",\s*hint:\s*"Lateral frontal \(Avancar\)"/);
});

test("Apply buttons reset isApplying before state refresh and re-render in finally on error", () => {
  for (const file of ["ButtonsPanel.ts", "PerformancePanel.ts"]) {
    const src = fs.readFileSync(path.join(FRONTEND_ROOT, "src", "components", file), "utf8");
    const resetIdx = src.indexOf("this.isApplying = false;\r\n        await this.callbacks.onStateChanged();");
    const resetLfIdx = src.indexOf("this.isApplying = false;\n        await this.callbacks.onStateChanged();");
    const resetPerfIdx = src.indexOf("this.isApplying = false;\r\n      await this.callbacks.onStateChanged();");
    const resetPerfLfIdx = src.indexOf("this.isApplying = false;\n      await this.callbacks.onStateChanged();");
    assert.ok(
      resetIdx >= 0 || resetLfIdx >= 0 || resetPerfIdx >= 0 || resetPerfLfIdx >= 0,
      `${file} must reset isApplying=false before onStateChanged()`,
    );
    assert.match(src, /if \(this\.isApplying\) \{\s*this\.isApplying = false;\s*this\.render\(state\);\s*\}/);
  }
});
