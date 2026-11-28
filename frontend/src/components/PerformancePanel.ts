import {
  type AppSessionStateDto,
  type DpiConfigurationDto,
  type PerformanceSettingsDto,
  type PollingRateHz,
  isFeatureSupported,
} from "../services/contracts.ts";
import { rs7Ipc } from "../services/ipc.ts";
import {
  ALLOWED_POLLING_RATES,
  DPI_STEP,
  MAX_DEBOUNCE_MS,
  MAX_DPI,
  MAX_DPI_STAGES,
  MIN_DPI,
  PendingChangesTracker,
  validateDpiConfiguration,
  validatePerformanceSettings,
} from "../services/validation.ts";
import { createSupportBadge, el, renderAlertBanner } from "./uiHelpers.ts";

export interface PerformancePanelCallbacks {
  onStateChanged: () => Promise<void>;
  onPendingChange: (pending: boolean) => void;
  onStatusMessage: (severity: "info" | "warning" | "error", msg: string) => void;
}

export class PerformancePanel {
  public readonly root: HTMLElement;
  private draftDpi: DpiConfigurationDto | null = null;
  private draftPerf: PerformanceSettingsDto | null = null;
  private readonly pending = new PendingChangesTracker();
  private validationAlert: HTMLElement;

  constructor(private readonly callbacks: PerformancePanelCallbacks) {
    this.root = el("section", "panel-stack");
    this.validationAlert = el("div", "alert-banner hidden");
  }

  public syncFromState(state: AppSessionStateDto): void {
    if (!this.pending.isPending() && state.profile) {
      this.draftDpi = structuredClone(state.profile.dpi);
      this.draftPerf = structuredClone(state.profile.performance);
    }
  }

  public render(state: AppSessionStateDto): void {
    this.syncFromState(state);
    this.root.replaceChildren();

    const dpi = this.draftDpi;
    const perf = this.draftPerf;
    if (!dpi || !perf) {
      this.root.appendChild(el("div", "card", "Carregando configuracoes de desempenho..."));
      return;
    }

    const caps = state.session.descriptor?.capabilities;
    const dpiSupported = isFeatureSupported(caps?.dpi_stages);
    const sensorSupported = isFeatureSupported(caps?.sensor_settings);

    const card = el("div", "card");
    const titleRow = el("div", "card-header-row");
    titleRow.appendChild(el("h2", "card-title", "Desempenho: DPI, Polling Rate, Sensor e Debounce"));
    const badges = el("div", "badge-group");
    if (this.pending.isPending()) {
      badges.appendChild(el("span", "badge badge-pending", "Alteracoes pendentes"));
    }
    badges.appendChild(createSupportBadge(caps?.dpi_stages));
    titleRow.appendChild(badges);
    card.appendChild(titleRow);

    card.appendChild(
      el(
        "p",
        "muted-note",
        "Valores iniciais refletem a sessao local ou perfil importado (defaults de fabrica RS7 aguardam conclusao da Fase 2). Alteracoes so sao enviadas ao clicar em Aplicar.",
      ),
    );

    // DPI stages section
    const stageList = el("div", "stages-list");
    dpi.stages.forEach((stage, idx) => {
      const row = el("div", "stage-row");

      const activeRadio = document.createElement("input");
      activeRadio.type = "radio";
      activeRadio.name = "active-dpi-stage";
      activeRadio.checked = dpi.active_stage_index === idx;
      activeRadio.addEventListener("change", () => {
        dpi.active_stage_index = idx;
        this.markDirty();
      });
      row.appendChild(activeRadio);

      row.appendChild(el("span", "stage-label", `Estagio ${stage.index}`));

      const dpiInput = document.createElement("input");
      dpiInput.type = "number";
      dpiInput.className = "input-number";
      dpiInput.min = String(MIN_DPI);
      dpiInput.max = String(MAX_DPI);
      dpiInput.step = String(DPI_STEP);
      dpiInput.value = String(stage.dpi);
      dpiInput.addEventListener("input", () => {
        stage.dpi = Number(dpiInput.value);
        this.markDirty();
      });
      row.appendChild(dpiInput);

      const colorInput = document.createElement("input");
      colorInput.type = "color";
      colorInput.value = stage.color_hex;
      colorInput.addEventListener("input", () => {
        stage.color_hex = colorInput.value.toUpperCase();
        this.markDirty();
      });
      row.appendChild(colorInput);

      const enabledLabel = el("label", "checkbox-inline");
      const enabledBox = document.createElement("input");
      enabledBox.type = "checkbox";
      enabledBox.checked = stage.enabled;
      enabledBox.addEventListener("change", () => {
        stage.enabled = enabledBox.checked;
        this.markDirty();
      });
      enabledLabel.appendChild(enabledBox);
      enabledLabel.appendChild(document.createTextNode("Ativo"));
      row.appendChild(enabledLabel);

      if (dpi.stages.length > 1) {
        const removeBtn = el("button", "btn btn-small btn-secondary", "Remover");
        removeBtn.type = "button";
        removeBtn.addEventListener("click", () => {
          dpi.stages.splice(idx, 1);
          dpi.stages.forEach((s, i) => {
            s.index = i + 1;
          });
          if (dpi.active_stage_index >= dpi.stages.length) {
            dpi.active_stage_index = dpi.stages.length - 1;
          }
          this.markDirty();
          this.render(state);
        });
        row.appendChild(removeBtn);
      }

      stageList.appendChild(row);
    });
    card.appendChild(stageList);

    if (dpi.stages.length < MAX_DPI_STAGES) {
      const addStageBtn = el("button", "btn btn-secondary", "Adicionar Estagio DPI");
      addStageBtn.type = "button";
      addStageBtn.addEventListener("click", () => {
        const nextIndex = dpi.stages.length + 1;
        const lastDpi = dpi.stages[dpi.stages.length - 1]?.dpi ?? 800;
        const nextDpi = Math.min(MAX_DPI, lastDpi + 400);
        dpi.stages.push({
          index: nextIndex,
          dpi: nextDpi,
          color_hex: "#10B981",
          enabled: true,
        });
        this.markDirty();
        this.render(state);
      });
      card.appendChild(addStageBtn);
    }

    // Sensor, polling, debounce section
    const sensorGrid = el("div", "form-grid");

    const pollingWrap = el("label", "field-col");
    pollingWrap.appendChild(el("span", "field-label", "Polling Rate (Hz)"));
    const pollingSel = document.createElement("select");
    pollingSel.className = "input-select";
    for (const rate of ALLOWED_POLLING_RATES) {
      const opt = document.createElement("option");
      opt.value = String(rate);
      opt.textContent = `${rate} Hz`;
      pollingSel.appendChild(opt);
    }
    pollingSel.value = String(perf.polling_rate_hz);
    pollingSel.addEventListener("change", () => {
      perf.polling_rate_hz = Number(pollingSel.value) as PollingRateHz;
      this.markDirty();
    });
    pollingWrap.appendChild(pollingSel);
    sensorGrid.appendChild(pollingWrap);

    const lodWrap = el("label", "field-col");
    lodWrap.appendChild(el("span", "field-label", "LOD (Lift-Off Distance)"));
    const lodSel = document.createElement("select");
    lodSel.className = "input-select";
    for (const optVal of ["Low", "Medium", "High"]) {
      const opt = document.createElement("option");
      opt.value = optVal;
      opt.textContent = optVal;
      lodSel.appendChild(opt);
    }
    lodSel.value = perf.lod;
    lodSel.addEventListener("change", () => {
      perf.lod = lodSel.value;
      this.markDirty();
    });
    lodWrap.appendChild(lodSel);
    sensorGrid.appendChild(lodWrap);

    const debounceWrap = el("label", "field-col");
    debounceWrap.appendChild(el("span", "field-label", `Debounce (0-${MAX_DEBOUNCE_MS} ms)`));
    const debounceInput = document.createElement("input");
    debounceInput.type = "number";
    debounceInput.className = "input-number";
    debounceInput.min = "0";
    debounceInput.max = String(MAX_DEBOUNCE_MS);
    debounceInput.value = String(perf.debounce_ms);
    debounceInput.addEventListener("input", () => {
      perf.debounce_ms = Number(debounceInput.value);
      this.markDirty();
    });
    debounceWrap.appendChild(debounceInput);
    sensorGrid.appendChild(debounceWrap);

    card.appendChild(sensorGrid);

    const flagsRow = el("div", "flags-row");
    const toggles: [string, "motion_sync" | "angle_snap" | "ripple_control"][] = [
      ["Motion Sync", "motion_sync"],
      ["Angle Snap", "angle_snap"],
      ["Ripple Control", "ripple_control"],
    ];
    for (const [label, key] of toggles) {
      const lbl = el("label", "checkbox-inline");
      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = perf[key];
      box.addEventListener("change", () => {
        perf[key] = box.checked;
        this.markDirty();
      });
      lbl.appendChild(box);
      lbl.appendChild(document.createTextNode(label));
      flagsRow.appendChild(lbl);
    }
    card.appendChild(flagsRow);

    const validationErrors = [
      ...validateDpiConfiguration(dpi),
      ...validatePerformanceSettings(perf),
    ];
    if (validationErrors.length > 0) {
      renderAlertBanner(this.validationAlert, "error", validationErrors.join(" "));
    } else if (!dpiSupported || !sensorSupported) {
      renderAlertBanner(
        this.validationAlert,
        "warning",
        "Transporte ativo marca ajustes de DPI/Sensor como Unimplemented (envio bloqueado com seguranca).",
      );
    } else {
      renderAlertBanner(this.validationAlert, "info", "");
    }
    card.appendChild(this.validationAlert);

    const actions = el("div", "actions-row");
    const applyBtn = el("button", "btn btn-primary", "Aplicar");
    applyBtn.type = "button";
    applyBtn.disabled = validationErrors.length > 0;
    applyBtn.addEventListener("click", async () => {
      await this.submitChanges(dpi, perf);
    });
    actions.appendChild(applyBtn);

    const revertBtn = el("button", "btn btn-secondary", "Descartar Edicoes Locais");
    revertBtn.type = "button";
    revertBtn.addEventListener("click", () => {
      this.pending.markApplied();
      this.callbacks.onPendingChange(false);
      void rs7Ipc.setPendingChanges(false);
      this.syncFromState(state);
      this.render(state);
    });
    actions.appendChild(revertBtn);
    card.appendChild(actions);

    this.root.appendChild(card);
  }

  private markDirty(): void {
    this.pending.markDirty();
    this.callbacks.onPendingChange(true);
    void rs7Ipc.setPendingChanges(true);
  }

  private async submitChanges(
    dpi: DpiConfigurationDto,
    perf: PerformanceSettingsDto,
  ): Promise<void> {
    const errors = [
      ...validateDpiConfiguration(dpi),
      ...validatePerformanceSettings(perf),
    ];
    if (errors.length > 0) {
      renderAlertBanner(this.validationAlert, "error", errors.join(" "));
      return;
    }

    const dpiRes = await rs7Ipc.applyDpiConfig(dpi);
    if (!dpiRes.ok) {
      const msg = dpiRes.error?.message ?? "Falha ao aplicar DPI.";
      this.callbacks.onStatusMessage("error", msg);
      renderAlertBanner(this.validationAlert, "error", msg);
      return;
    }

    const perfRes = await rs7Ipc.applyPerformanceConfig(perf);
    if (!perfRes.ok) {
      const msg = perfRes.error?.message ?? "Falha ao aplicar desempenho.";
      this.callbacks.onStatusMessage("error", msg);
      renderAlertBanner(this.validationAlert, "error", msg);
      return;
    }

    this.pending.markApplied();
    this.callbacks.onPendingChange(false);
    const origin = perfRes.data?.execution_origin ?? "Simulated";
    this.callbacks.onStatusMessage(
      "info",
      `Desempenho e DPI aplicados com sucesso (${origin}).`,
    );
    await this.callbacks.onStateChanged();
  }
}
