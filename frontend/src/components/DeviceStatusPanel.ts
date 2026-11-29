import type { TabId } from "../main.ts";
import {
  type AppSessionStateDto,
  type DeviceDescriptorDto,
  type SimulationFaultDto,
  formatBatteryDisplay,
  formatConnectionModeLabel,
  formatConnectionStateLabel,
  formatSyncStatusLabel,
} from "../services/contracts.ts";
import { rs7Ipc } from "../services/ipc.ts";
import {
  createBatteryMeter,
  createSupportBadge,
  el,
  renderAlertBanner,
} from "./uiHelpers.ts";

export interface DeviceStatusPanelCallbacks {
  onStateChanged: () => Promise<void>;
  onError: (message: string) => void;
  onNavigate?: (tab: TabId) => void;
}

const SVG_NS = "http://www.w3.org/2000/svg";

function createMousePreviewSvg(accentHex: string): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 110 150");
  svg.setAttribute("width", "92");
  svg.setAttribute("height", "124");
  svg.setAttribute("aria-hidden", "true");

  const body = document.createElementNS(SVG_NS, "path");
  body.setAttribute(
    "d",
    "M55 10 C31 10 22 30 22 60 L20 105 C20 130 35 142 55 142 C75 142 90 130 90 105 L88 60 C88 30 79 10 55 10 Z",
  );
  body.setAttribute("fill", "#e8edf3");
  body.setAttribute("stroke", "#88a9bc");
  body.setAttribute("stroke-width", "2.4");
  svg.appendChild(body);

  const splitLine = document.createElementNS(SVG_NS, "path");
  splitLine.setAttribute("d", "M23 58 L87 58 M55 10 L55 58");
  splitLine.setAttribute("stroke", "#94a3b8");
  splitLine.setAttribute("stroke-width", "1.6");
  splitLine.setAttribute("fill", "none");
  svg.appendChild(splitLine);

  const wheel = document.createElementNS(SVG_NS, "rect");
  wheel.setAttribute("x", "50");
  wheel.setAttribute("y", "26");
  wheel.setAttribute("width", "10");
  wheel.setAttribute("height", "22");
  wheel.setAttribute("rx", "4");
  wheel.setAttribute("fill", "#212d3a");
  svg.appendChild(wheel);

  const dpiLed = document.createElementNS(SVG_NS, "circle");
  dpiLed.setAttribute("cx", "55");
  dpiLed.setAttribute("cy", "72");
  dpiLed.setAttribute("r", "5");
  dpiLed.setAttribute("fill", accentHex);
  dpiLed.setAttribute("stroke", "#1e293b");
  dpiLed.setAttribute("stroke-width", "1.4");
  svg.appendChild(dpiLed);

  return svg;
}

export class DeviceStatusPanel {
  public readonly root: HTMLElement;
  private devices: DeviceDescriptorDto[] = [];
  private includeSimulated = true;
  private selectedDeviceId = "";
  private alertEl: HTMLElement;
  private lastRenderedState: AppSessionStateDto | null = null;
  private selectedFaultKind: SimulationFaultDto["kind"] = "None";

  constructor(private readonly callbacks: DeviceStatusPanelCallbacks) {
    this.root = el("section", "panel-stack");
    this.alertEl = el("div", "alert-banner hidden");
  }

  public render(state: AppSessionStateDto): void {
    this.lastRenderedState = state;
    this.root.replaceChildren();

    const desc = state.session.descriptor;
    const isConnected =
      state.session.connection_state === "ConnectedControllable" ||
      state.session.connection_state === "ConnectedReadOnly";

    const activeDpiStage =
      state.profile?.dpi.stages[state.profile.dpi.active_stage_index] ??
      state.profile?.dpi.stages[0];
    const activeColor = activeDpiStage?.color_hex ?? "#3B82F6";

    // Card 1: Hero overview inspired by RS7 Home tab
    const heroCard = el("div", "card");
    const heroHeader = el("div", "card-header-row");
    const titleStack = el("div", "card-title-stack");
    titleStack.appendChild(el("h2", "card-title", "Visao Geral do Dispositivo"));
    titleStack.appendChild(
      el(
        "p",
        "muted-note",
        "Deteccao automatica de hardware fisico ativa. Estado atual, bateria e resumo da configuracao.",
      ),
    );
    heroHeader.appendChild(titleStack);
    heroHeader.appendChild(
      createSupportBadge(desc?.capabilities.dpi_stages ?? "Unimplemented"),
    );
    heroCard.appendChild(heroHeader);

    const heroBody = el("div", "hero-device-card");
    const previewBox = el("div", "hero-mouse-preview");
    previewBox.appendChild(createMousePreviewSvg(activeColor));
    previewBox.appendChild(
      el("span", "hero-mouse-model", desc ? desc.product_name : "Mouse RS7"),
    );
    heroBody.appendChild(previewBox);

    const summaryGrid = el("div", "kv-grid");

    const statusRow = el("div", "kv-item");
    statusRow.appendChild(el("span", "kv-label", "Estado da Conexao"));
    statusRow.appendChild(
      el("strong", "kv-value", formatConnectionStateLabel(state.session.connection_state)),
    );
    summaryGrid.appendChild(statusRow);

    const modeRow = el("div", "kv-item");
    modeRow.appendChild(el("span", "kv-label", "Modo de Transporte"));
    modeRow.appendChild(
      el(
        "strong",
        "kv-value",
        desc
          ? `${formatConnectionModeLabel(desc.mode)} (${desc.vendor_id.toString(16).toUpperCase().padStart(4, "0")}:${desc.product_id.toString(16).toUpperCase().padStart(4, "0")})`
          : "Nenhum dispositivo ativo",
      ),
    );
    summaryGrid.appendChild(modeRow);

    const batInfo = formatBatteryDisplay(state.battery);
    const batRow = el("div", "kv-item");
    batRow.appendChild(el("span", "kv-label", "Energia / Bateria"));
    const batInline = el("div", "controls-row");
    batInline.appendChild(createBatteryMeter(state.battery));
    batInline.appendChild(
      el("strong", "kv-value battery-readout", `${batInfo.text} - ${batInfo.detail}`),
    );
    batRow.appendChild(batInline);
    summaryGrid.appendChild(batRow);

    const syncRow = el("div", "kv-item");
    syncRow.appendChild(el("span", "kv-label", "Perfil e Sincronizacao"));
    syncRow.appendChild(
      el(
        "strong",
        "kv-value",
        state.profile
          ? `${state.profile.profile_name} | ${formatSyncStatusLabel(state.sync_status)}`
          : formatSyncStatusLabel(state.sync_status),
      ),
    );
    summaryGrid.appendChild(syncRow);

    heroBody.appendChild(summaryGrid);
    heroCard.appendChild(heroBody);

    // Quick navigation tiles (DPI, Polling Rate, Buttons, Macros)
    if (state.profile) {
      const quickRow = el("div", "quick-actions-row");
      const tiles: { label: string; value: string; tab: TabId }[] = [
        {
          label: "DPI Ativo",
          value: activeDpiStage ? `${activeDpiStage.dpi} DPI (Estagio ${activeDpiStage.index})` : "--",
          tab: "performance",
        },
        {
          label: "Polling Rate",
          value: `${state.profile.performance.polling_rate_hz} Hz`,
          tab: "performance",
        },
        {
          label: "Botoes Mapeados",
          value: `${state.profile.buttons.slots.length} botoes fisicos`,
          tab: "buttons",
        },
        {
          label: "Macros Salvas",
          value: `${state.profile.macros.length} / 32`,
          tab: "macros",
        },
      ];

      for (const tile of tiles) {
        const btn = el("button", "quick-stat-tile");
        btn.type = "button";
        const left = el("div", "kv-label", tile.label);
        const right = el("strong", "kv-value", tile.value);
        btn.appendChild(left);
        btn.appendChild(right);
        btn.addEventListener("click", () => {
          this.callbacks.onNavigate?.(tile.tab);
        });
        quickRow.appendChild(btn);
      }
      heroCard.appendChild(quickRow);
    }

    if (state.session.last_error) {
      renderAlertBanner(this.alertEl, "warning", state.session.last_error);
    } else if (state.session.connection_state === "ConnectedReadOnly") {
      renderAlertBanner(
        this.alertEl,
        "warning",
        "Conexao em modo ConnectedReadOnly: leitura basica sem canal proprietario de escrita.",
      );
    } else {
      renderAlertBanner(this.alertEl, "info", "");
    }
    heroCard.appendChild(this.alertEl);
    this.root.appendChild(heroCard);

    // Card 2: Transport selector & manual override
    const selectorCard = el("div", "card");
    selectorCard.appendChild(el("h3", "card-subtitle", "Conexao e Seletor de Transporte"));
    selectorCard.appendChild(
      el(
        "p",
        "muted-note",
        "Hardware fisico conectado e priorizado automaticamente. Use os controles abaixo para trocar manualmente para o simulador offline ou forcar nova varredura.",
      ),
    );

    const simToggleLabel = el("label", "checkbox-row");
    const simCheck = document.createElement("input");
    simCheck.type = "checkbox";
    simCheck.checked = this.includeSimulated;
    simCheck.addEventListener("change", () => {
      this.includeSimulated = simCheck.checked;
      void this.scan();
    });
    simToggleLabel.appendChild(simCheck);
    simToggleLabel.appendChild(
      document.createTextNode("Exibir transportes simulados offline (USB / 2.4 GHz / BLE ReadOnly)"),
    );
    selectorCard.appendChild(simToggleLabel);

    const controlsRow = el("div", "controls-row");
    const select = document.createElement("select");
    select.className = "input-select input-grow";
    const autoOpt = document.createElement("option");
    autoOpt.value = "";
    autoOpt.textContent = "Selecao automatica (Hardware real > USB > 2.4 GHz > BLE)";
    select.appendChild(autoOpt);
    for (const dev of this.devices) {
      const opt = document.createElement("option");
      opt.value = dev.device_id;
      const vidHex = dev.vendor_id.toString(16).toUpperCase().padStart(4, "0");
      const pidHex = dev.product_id.toString(16).toUpperCase().padStart(4, "0");
      const kindTag = dev.device_id.startsWith("sim://") ? "Simulado" : "Hardware Real";
      opt.textContent = `${dev.product_name} [${kindTag} | ${formatConnectionModeLabel(dev.mode)} | ${vidHex}:${pidHex}]`;
      select.appendChild(opt);
    }
    select.value = this.selectedDeviceId;
    select.addEventListener("change", () => {
      this.selectedDeviceId = select.value;
    });
    controlsRow.appendChild(select);

    const scanBtn = el("button", "btn btn-secondary", "Atualizar Lista");
    scanBtn.type = "button";
    scanBtn.addEventListener("click", () => {
      void this.scan();
    });
    controlsRow.appendChild(scanBtn);

    const connectBtn = el("button", "btn btn-primary", "Conectar");
    connectBtn.type = "button";
    connectBtn.addEventListener("click", async () => {
      const res = await rs7Ipc.connectDevice(this.selectedDeviceId || undefined);
      if (!res.ok && res.error) {
        this.callbacks.onError(`${res.error.code}: ${res.error.message}`);
      }
      await this.callbacks.onStateChanged();
    });
    controlsRow.appendChild(connectBtn);

    const disconnectBtn = el("button", "btn btn-secondary", "Desconectar");
    disconnectBtn.type = "button";
    disconnectBtn.disabled = !isConnected;
    disconnectBtn.addEventListener("click", async () => {
      const res = await rs7Ipc.disconnectDevice();
      if (!res.ok && res.error) {
        this.callbacks.onError(`${res.error.code}: ${res.error.message}`);
      }
      await this.callbacks.onStateChanged();
    });
    controlsRow.appendChild(disconnectBtn);

    selectorCard.appendChild(controlsRow);

    // Collapsible simulation fault injection (non-intrusive for everyday mouse users)
    const faultDisclosure = document.createElement("details");
    faultDisclosure.className = "sim-disclosure";
    const faultSummary = document.createElement("summary");
    faultSummary.textContent = "Ferramentas de Simulador: Injecao de Falhas";
    faultDisclosure.appendChild(faultSummary);

    const faultBox = el("div", "panel-stack");
    faultBox.appendChild(
      el(
        "p",
        "muted-note",
        "Permite simular timeout, desconexao ou checksum invalido no transporte offline preservando configuracoes locais.",
      ),
    );
    const faultRow = el("div", "controls-row");
    const faultSelect = document.createElement("select");
    faultSelect.className = "input-select";
    const faultOptions: SimulationFaultDto["kind"][] = [
      "None",
      "Timeout",
      "Disconnected",
      "InvalidChecksumResponse",
      "IoFailure",
    ];
    for (const kind of faultOptions) {
      const opt = document.createElement("option");
      opt.value = kind;
      opt.textContent = kind;
      faultSelect.appendChild(opt);
    }
    faultSelect.value = this.selectedFaultKind;
    faultSelect.addEventListener("change", () => {
      this.selectedFaultKind = faultSelect.value as SimulationFaultDto["kind"];
    });
    faultRow.appendChild(faultSelect);

    const applyFaultBtn = el("button", "btn btn-secondary", "Aplicar Falha Simulada");
    applyFaultBtn.type = "button";
    applyFaultBtn.addEventListener("click", async () => {
      const kind = faultSelect.value as SimulationFaultDto["kind"];
      const res = await rs7Ipc.setSimulationFault({ kind, detail: null });
      if (!res.ok && res.error) {
        this.callbacks.onError(`${res.error.code}: ${res.error.message}`);
      }
    });
    faultRow.appendChild(applyFaultBtn);
    faultBox.appendChild(faultRow);
    faultDisclosure.appendChild(faultBox);

    selectorCard.appendChild(faultDisclosure);
    this.root.appendChild(selectorCard);

    // Card 3: Active transport capabilities matrix
    if (desc) {
      const capCard = el("div", "card");
      capCard.appendChild(el("h3", "card-subtitle", "Capacidades Suportadas no Modo Ativo"));
      const capGrid = el("div", "cap-grid");
      const entries: [string, keyof typeof desc.capabilities][] = [
        ["Telemetria de Bateria", "battery_telemetry"],
        ["Leitura de Configuracao", "read_device_config"],
        ["Estagios DPI", "dpi_stages"],
        ["Polling Rate", "polling_rate"],
        ["Parametros de Sensor", "sensor_settings"],
        ["Debounce", "debounce"],
        ["Mapeamento de Botoes", "button_mapping"],
        ["Armazenamento de Macros", "macro_storage"],
        ["Execucao de Macros", "macro_execution"],
        ["Restauracao de Fabrica", "factory_reset"],
      ];
      for (const [label, key] of entries) {
        const item = el("div", "cap-item");
        item.appendChild(el("span", "cap-name", label));
        item.appendChild(createSupportBadge(desc.capabilities[key]));
        capGrid.appendChild(item);
      }
      capCard.appendChild(capGrid);
      this.root.appendChild(capCard);
    }
  }

  public async scan(refreshState = true): Promise<void> {
    const res = await rs7Ipc.scanDevices(this.includeSimulated);
    if (res.ok && res.data) {
      this.devices = res.data;
    } else if (res.error) {
      this.callbacks.onError(`${res.error.code}: ${res.error.message}`);
    }
    if (refreshState) {
      await this.callbacks.onStateChanged();
    } else {
      this.render(
        this.lastRenderedState ?? {
          session: { descriptor: null, connection_state: "Disconnected", last_error: null },
          battery: {
            status: "WaitingInitialReading",
            percentage: null,
            is_charging: null,
            raw_percentage: null,
            updated_at_ms: null,
          },
          profile: null,
          sync_status: "LocalOnly",
          has_pending_changes: false,
        },
      );
    }
  }
}
