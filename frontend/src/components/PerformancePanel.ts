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

const DPI_QUICK_PRESETS = [400, 800, 1200, 1600, 2400, 3200, 6400, 12000] as const;

const LOD_OPTIONS: { value: string; label: string }[] = [
  { value: "Low", label: "Baixo (1 mm)" },
  { value: "Medium", label: "Medio" },
  { value: "High", label: "Alto (2 mm)" },
];

export class PerformancePanel {
  public readonly root: HTMLElement;
  private draftDpi: DpiConfigurationDto | null = null;
  private draftPerf: PerformanceSettingsDto | null = null;
  private readonly pending = new PendingChangesTracker();
  private validationAlert: HTMLElement;
  private isApplying = false;
  private applyErrorMessage: string | null = null;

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
    const pollingSupported = isFeatureSupported(caps?.polling_rate);
    const sensorSupported = isFeatureSupported(caps?.sensor_settings);

    const validationErrors = [
      ...validateDpiConfiguration(dpi),
      ...validatePerformanceSettings(perf),
    ];

    // Card 1: DPI Stages (6 visual cards + interactive slider, RS7 DPIControl + DPISlider spirit)
    const dpiCard = el("div", "card");
    const dpiHeader = el("div", "card-header-row");
    const dpiTitleStack = el("div", "card-title-stack");
    dpiTitleStack.appendChild(el("h2", "card-title", "Estagios de DPI"));
    dpiTitleStack.appendChild(
      el(
        "p",
        "muted-note",
        "Selecione o estagio ativo clicando no cartao. Faixa aceita: 50 a 26.000 DPI (multiplos de 50).",
      ),
    );
    dpiHeader.appendChild(dpiTitleStack);
    const dpiBadges = el("div", "badge-group");
    if (this.pending.isPending()) {
      dpiBadges.appendChild(el("span", "badge badge-pending", "Alteracoes pendentes"));
    }
    dpiBadges.appendChild(createSupportBadge(caps?.dpi_stages));
    dpiHeader.appendChild(dpiBadges);
    dpiCard.appendChild(dpiHeader);

    const stagesGrid = el("div", "dpi-stages-grid");
    dpi.stages.forEach((stage, idx) => {
      const isSelected = dpi.active_stage_index === idx;
      const stageCard = el(
        "div",
        [
          "dpi-stage-card",
          isSelected ? "dpi-stage-card-active" : "",
          !stage.enabled ? "dpi-stage-card-disabled" : "",
        ]
          .filter(Boolean)
          .join(" "),
      );
      stageCard.style.setProperty("--stage-color", stage.color_hex);

      const topRow = el("div", "dpi-stage-top");
      const radioLabel = el("label", "checkbox-inline");
      const activeRadio = document.createElement("input");
      activeRadio.type = "radio";
      activeRadio.name = "active-dpi-stage";
      activeRadio.checked = isSelected;
      activeRadio.addEventListener("change", () => {
        dpi.active_stage_index = idx;
        this.markDirty();
        this.render(state);
      });
      radioLabel.appendChild(activeRadio);
      radioLabel.appendChild(
        el("span", "dpi-stage-title", isSelected ? `Estagio ${stage.index} (Ativo)` : `Estagio ${stage.index}`),
      );
      topRow.appendChild(radioLabel);

      const colorInput = document.createElement("input");
      colorInput.type = "color";
      colorInput.className = "dpi-color-swatch";
      colorInput.title = "Cor indicadora do estagio DPI";
      colorInput.value = stage.color_hex;
      colorInput.addEventListener("click", (e) => e.stopPropagation());
      colorInput.addEventListener("input", () => {
        stage.color_hex = colorInput.value.toUpperCase();
        stageCard.style.setProperty("--stage-color", stage.color_hex);
        this.markDirty();
      });
      topRow.appendChild(colorInput);
      stageCard.appendChild(topRow);

      const numRow = el("div", "dpi-stage-readout-row");
      const dpiInput = document.createElement("input");
      dpiInput.type = "number";
      dpiInput.className = "input-number dpi-stage-number";
      dpiInput.min = String(MIN_DPI);
      dpiInput.max = String(MAX_DPI);
      dpiInput.step = String(DPI_STEP);
      dpiInput.value = String(stage.dpi);
      dpiInput.addEventListener("click", (e) => {
        e.stopPropagation();
        if (dpi.active_stage_index !== idx) {
          dpi.active_stage_index = idx;
          this.render(state);
        }
      });
      dpiInput.addEventListener("input", () => {
        stage.dpi = Number(dpiInput.value);
        this.markDirty();
        this.updateValidationDisplay(dpi, perf, dpiSupported, pollingSupported, sensorSupported);
      });
      numRow.appendChild(dpiInput);
      stageCard.appendChild(numRow);

      const footerRow = el("div", "dpi-stage-footer");
      const enabledLabel = el("label", "checkbox-inline");
      const enabledBox = document.createElement("input");
      enabledBox.type = "checkbox";
      enabledBox.checked = stage.enabled;
      enabledBox.addEventListener("click", (e) => e.stopPropagation());
      enabledBox.addEventListener("change", () => {
        stage.enabled = enabledBox.checked;
        this.markDirty();
        this.render(state);
      });
      enabledLabel.appendChild(enabledBox);
      enabledLabel.appendChild(document.createTextNode("Habilitado"));
      footerRow.appendChild(enabledLabel);

      if (dpi.stages.length > 1) {
        const removeBtn = el("button", "btn btn-small btn-secondary", "Remover");
        removeBtn.type = "button";
        removeBtn.addEventListener("click", (e) => {
          e.stopPropagation();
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
        footerRow.appendChild(removeBtn);
      }
      stageCard.appendChild(footerRow);

      stageCard.addEventListener("click", () => {
        if (dpi.active_stage_index !== idx) {
          dpi.active_stage_index = idx;
          this.markDirty();
          this.render(state);
        }
      });

      stagesGrid.appendChild(stageCard);
    });
    dpiCard.appendChild(stagesGrid);

    // Focused slider & quick presets for active stage
    const activeStage = dpi.stages[dpi.active_stage_index] ?? dpi.stages[0];
    if (activeStage) {
      const sliderPanel = el("div", "dpi-slider-panel");
      const sliderHeader = el("div", "dpi-slider-header");
      sliderHeader.appendChild(
        el("span", "field-label", `Ajuste rapido — Estagio ${activeStage.index}`),
      );
      const sliderReadout = el("span", "dpi-slider-value-badge", `${activeStage.dpi} DPI`);
      sliderHeader.appendChild(sliderReadout);
      sliderPanel.appendChild(sliderHeader);

      const range = document.createElement("input");
      range.type = "range";
      range.className = "range-slider";
      range.min = String(MIN_DPI);
      range.max = String(MAX_DPI);
      range.step = String(DPI_STEP);
      range.value = String(Math.min(MAX_DPI, Math.max(MIN_DPI, activeStage.dpi || MIN_DPI)));
      range.addEventListener("input", () => {
        activeStage.dpi = Number(range.value);
        sliderReadout.textContent = `${activeStage.dpi} DPI`;
        const stageInput = stagesGrid.querySelectorAll<HTMLInputElement>(".dpi-stage-number")[dpi.active_stage_index];
        if (stageInput) {
          stageInput.value = String(activeStage.dpi);
        }
        this.markDirty();
      });
      range.addEventListener("change", () => {
        this.render(state);
      });
      sliderPanel.appendChild(range);

      const presetsRow = el("div", "preset-chips-row");
      presetsRow.appendChild(el("span", "muted-note", "Predefinidos:"));
      for (const preset of DPI_QUICK_PRESETS) {
        const chip = el(
          "button",
          activeStage.dpi === preset ? "chip-btn chip-btn-active" : "chip-btn",
          String(preset),
        );
        chip.type = "button";
        chip.addEventListener("click", () => {
          activeStage.dpi = preset;
          this.markDirty();
          this.render(state);
        });
        presetsRow.appendChild(chip);
      }
      sliderPanel.appendChild(presetsRow);
      dpiCard.appendChild(sliderPanel);
    }

    if (dpi.stages.length < MAX_DPI_STAGES) {
      const addRow = el("div", "actions-row");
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
        dpi.active_stage_index = dpi.stages.length - 1;
        this.markDirty();
        this.render(state);
      });
      addRow.appendChild(addStageBtn);
      dpiCard.appendChild(addRow);
    }

    this.root.appendChild(dpiCard);

    // Card 2: Polling Rate (Segmented buttons matching RS7 REPORTRATE group)
    const rateCard = el("div", "card");
    const rateHeader = el("div", "card-header-row");
    const rateTitleStack = el("div", "card-title-stack");
    rateTitleStack.appendChild(el("h3", "card-title", "Taxa de Polling (Report Rate)"));
    rateTitleStack.appendChild(
      el(
        "p",
        "muted-note",
        "Frequencia de comunicacao com o computador. No receptor 2.4 GHz (A8A5:2255), estao comprovadas as taxas de 125 Hz a 1000 Hz.",
      ),
    );
    rateHeader.appendChild(rateTitleStack);
    rateHeader.appendChild(createSupportBadge(caps?.polling_rate));
    rateCard.appendChild(rateHeader);

    const rateBar = el("div", "segmented-bar");
    const isReal24gPolling = caps?.polling_rate === "Proven";
    for (const rate of ALLOWED_POLLING_RATES) {
      const unsupportedHighRate = isReal24gPolling && rate > 1000;
      const isActive = perf.polling_rate_hz === rate;
      const btn = el(
        "button",
        isActive ? "seg-btn seg-btn-active" : "seg-btn",
        `${rate} Hz`,
      );
      btn.type = "button";
      btn.disabled = !pollingSupported || unsupportedHighRate;
      if (unsupportedHighRate) {
        btn.title = "Nao suportado no protocolo comprovado de 2.4 GHz";
      }
      btn.addEventListener("click", () => {
        perf.polling_rate_hz = rate as PollingRateHz;
        this.markDirty();
        this.render(state);
      });
      rateBar.appendChild(btn);
    }
    rateCard.appendChild(rateBar);
    this.root.appendChild(rateCard);

    // Card 3: Advanced Sensor & Debounce (clearly marked with support badge)
    const sensorCard = el("div", "card");
    const sensorHeader = el("div", "card-header-row");
    const sensorTitleStack = el("div", "card-title-stack");
    sensorTitleStack.appendChild(el("h3", "card-title", "Sensor Avancado e Debounce"));
    sensorTitleStack.appendChild(
      el(
        "p",
        "muted-note",
        "LOD, Debounce e filtros de rastreamento. Itens marcados como Unimplemented nao sao enviados ao hardware real.",
      ),
    );
    sensorHeader.appendChild(sensorTitleStack);
    sensorHeader.appendChild(createSupportBadge(caps?.sensor_settings));
    sensorCard.appendChild(sensorHeader);

    const sensorTopGrid = el("div", "form-grid");

    // LOD Segmented selector
    const lodWrap = el("div", "field-col");
    lodWrap.appendChild(el("span", "field-label", "LOD (Distancia de Levantamento)"));
    const lodBar = el("div", "segmented-bar");
    for (const opt of LOD_OPTIONS) {
      const btn = el(
        "button",
        perf.lod === opt.value ? "seg-btn seg-btn-active" : "seg-btn",
        opt.label,
      );
      btn.type = "button";
      btn.disabled = !sensorSupported;
      btn.addEventListener("click", () => {
        perf.lod = opt.value;
        this.markDirty();
        this.render(state);
      });
      lodBar.appendChild(btn);
    }
    lodWrap.appendChild(lodBar);
    sensorTopGrid.appendChild(lodWrap);

    // Debounce slider + number
    const debounceWrap = el("div", "field-col");
    debounceWrap.appendChild(
      el("span", "field-label", `Debounce Time: ${perf.debounce_ms} ms (0-${MAX_DEBOUNCE_MS} ms)`),
    );
    const debounceRow = el("div", "controls-row");
    const debounceRange = document.createElement("input");
    debounceRange.type = "range";
    debounceRange.className = "range-slider input-grow";
    debounceRange.min = "0";
    debounceRange.max = String(MAX_DEBOUNCE_MS);
    debounceRange.step = "1";
    debounceRange.value = String(perf.debounce_ms);
    debounceRange.disabled = !sensorSupported;

    const debounceInput = document.createElement("input");
    debounceInput.type = "number";
    debounceInput.className = "input-number";
    debounceInput.style.width = "74px";
    debounceInput.min = "0";
    debounceInput.max = String(MAX_DEBOUNCE_MS);
    debounceInput.value = String(perf.debounce_ms);
    debounceInput.disabled = !sensorSupported;

    debounceRange.addEventListener("input", () => {
      perf.debounce_ms = Number(debounceRange.value);
      debounceInput.value = String(perf.debounce_ms);
      this.markDirty();
    });
    debounceInput.addEventListener("input", () => {
      perf.debounce_ms = Number(debounceInput.value);
      debounceRange.value = String(Math.min(MAX_DEBOUNCE_MS, Math.max(0, perf.debounce_ms || 0)));
      this.markDirty();
    });
    debounceRow.appendChild(debounceRange);
    debounceRow.appendChild(debounceInput);
    debounceWrap.appendChild(debounceRow);
    sensorTopGrid.appendChild(debounceWrap);
    sensorCard.appendChild(sensorTopGrid);

    const togglesGrid = el("div", "sensor-toggles-grid");
    const toggles: {
      label: string;
      desc: string;
      key: "motion_sync" | "angle_snap" | "ripple_control";
    }[] = [
      {
        label: "Motion Sync",
        desc: "Sincroniza leitura do sensor ao polling",
        key: "motion_sync",
      },
      {
        label: "Angle Snap",
        desc: "Suavizacao de linhas retas",
        key: "angle_snap",
      },
      {
        label: "Ripple Control",
        desc: "Reducao de jitter em DPI alto",
        key: "ripple_control",
      },
    ];
    for (const item of toggles) {
      const cardToggle = el(
        "label",
        sensorSupported ? "toggle-card" : "toggle-card toggle-card-disabled",
      );
      const meta = el("div", "toggle-card-meta");
      meta.appendChild(el("span", "toggle-card-title", item.label));
      meta.appendChild(el("span", "toggle-card-desc", item.desc));
      cardToggle.appendChild(meta);

      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = perf[item.key];
      box.disabled = !sensorSupported;
      box.addEventListener("change", () => {
        perf[item.key] = box.checked;
        this.markDirty();
      });
      cardToggle.appendChild(box);
      togglesGrid.appendChild(cardToggle);
    }
    sensorCard.appendChild(togglesGrid);
    this.root.appendChild(sensorCard);

    // Card 4: Validation + Apply Action Bar
    const actionCard = el("div", "card card-subtle");
    this.updateValidationDisplay(dpi, perf, dpiSupported, pollingSupported, sensorSupported);
    actionCard.appendChild(this.validationAlert);

    const actionBar = el("div", "action-bar-sticky");
    actionBar.style.borderTop = "none";
    actionBar.style.paddingTop = "0";
    actionBar.appendChild(
      el(
        "span",
        "muted-note",
        this.pending.isPending()
          ? "Ha edicoes nao enviadas ao dispositivo. Clique em Aplicar para gravar."
          : "Alteracoes so sao enviadas ao mouse quando voce confirmar em Aplicar.",
      ),
    );

    const btns = el("div", "actions-row");
    const revertBtn = el("button", "btn btn-secondary", "Descartar Edicoes Locais");
    revertBtn.type = "button";
    revertBtn.disabled = !this.pending.isPending() || this.isApplying;
    revertBtn.addEventListener("click", () => {
      this.applyErrorMessage = null;
      this.pending.markApplied();
      this.callbacks.onPendingChange(false);
      void rs7Ipc.setPendingChanges(false);
      this.syncFromState(state);
      this.render(state);
    });
    btns.appendChild(revertBtn);

    const applyBtn = el(
      "button",
      "btn btn-primary",
      this.isApplying ? "Aplicando..." : "Aplicar",
    );
    applyBtn.type = "button";
    applyBtn.disabled = validationErrors.length > 0 || this.isApplying;
    applyBtn.addEventListener("click", async () => {
      await this.submitChanges(dpi, perf, sensorSupported, state);
    });
    btns.appendChild(applyBtn);

    actionBar.appendChild(btns);
    actionCard.appendChild(actionBar);
    this.root.appendChild(actionCard);
  }

  private updateValidationDisplay(
    dpi: DpiConfigurationDto,
    perf: PerformanceSettingsDto,
    dpiSupported: boolean,
    pollingSupported: boolean,
    sensorSupported: boolean,
  ): void {
    const validationErrors = [
      ...validateDpiConfiguration(dpi),
      ...validatePerformanceSettings(perf),
    ];
    if (this.applyErrorMessage) {
      renderAlertBanner(this.validationAlert, "error", this.applyErrorMessage);
    } else if (validationErrors.length > 0) {
      renderAlertBanner(this.validationAlert, "error", validationErrors.join(" "));
    } else if (!dpiSupported && !pollingSupported) {
      renderAlertBanner(
        this.validationAlert,
        "warning",
        "Transporte ativo marca ajustes de DPI/Polling Rate/Sensor como Unimplemented (envio bloqueado com seguranca).",
      );
    } else if (!sensorSupported) {
      renderAlertBanner(
        this.validationAlert,
        "warning",
        "LOD, Debounce e filtros do sensor permanecem Unimplemented no modo 2.4 GHz; apenas DPI e Polling Rate (125-1000 Hz) serao gravados no mouse.",
      );
    } else {
      renderAlertBanner(this.validationAlert, "info", "");
    }
  }

  private markDirty(): void {
    this.applyErrorMessage = null;
    this.pending.markDirty();
    this.callbacks.onPendingChange(true);
    void rs7Ipc.setPendingChanges(true);
  }

  private async submitChanges(
    dpi: DpiConfigurationDto,
    perf: PerformanceSettingsDto,
    sensorSupported: boolean,
    state: AppSessionStateDto,
  ): Promise<void> {
    const errors = [
      ...validateDpiConfiguration(dpi),
      ...validatePerformanceSettings(perf),
    ];
    if (errors.length > 0) {
      renderAlertBanner(this.validationAlert, "error", errors.join(" "));
      return;
    }

    this.isApplying = true;
    this.applyErrorMessage = null;
    this.render(state);

    try {
      const dpiRes = await rs7Ipc.applyDpiConfig(dpi);
      if (!dpiRes.ok) {
        const msg = dpiRes.error?.message ?? "Falha ao aplicar DPI.";
        this.applyErrorMessage = msg;
        this.callbacks.onStatusMessage("error", msg);
        return;
      }

      const perfRes = await rs7Ipc.applyPerformanceConfig(perf);
      if (!perfRes.ok) {
        const msg = perfRes.error?.message ?? "Falha ao aplicar desempenho.";
        this.applyErrorMessage = msg;
        this.callbacks.onStatusMessage("error", msg);
        return;
      }

      this.pending.markApplied();
      this.callbacks.onPendingChange(false);
      const origin = perfRes.data?.execution_origin ?? "Simulated";
      const note = sensorSupported
        ? `DPI e desempenho aplicados com sucesso (${origin}).`
        : `DPI e Polling Rate aplicados com sucesso (${origin}).`;
      this.callbacks.onStatusMessage("info", note);
      this.isApplying = false;
      await this.callbacks.onStateChanged();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.applyErrorMessage = msg;
      this.callbacks.onStatusMessage("error", msg);
    } finally {
      if (this.isApplying) {
        this.isApplying = false;
        this.render(state);
      }
    }
  }
}
