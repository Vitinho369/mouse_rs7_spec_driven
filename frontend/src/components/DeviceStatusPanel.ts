import {
  type AppSessionStateDto,
  type DeviceDescriptorDto,
  type SimulationFaultDto,
  formatBatteryDisplay,
  formatConnectionModeLabel,
  formatConnectionStateLabel,
} from "../services/contracts.ts";
import { rs7Ipc } from "../services/ipc.ts";
import { createSupportBadge, el, renderAlertBanner } from "./uiHelpers.ts";

export interface DeviceStatusPanelCallbacks {
  onStateChanged: () => Promise<void>;
  onError: (message: string) => void;
}

export class DeviceStatusPanel {
  public readonly root: HTMLElement;
  private devices: DeviceDescriptorDto[] = [];
  private includeSimulated = true;
  private selectedDeviceId = "";
  private alertEl: HTMLElement;

  constructor(private readonly callbacks: DeviceStatusPanelCallbacks) {
    this.root = el("section", "panel-stack");
    this.alertEl = el("div", "alert-banner hidden");
  }

  public render(state: AppSessionStateDto): void {
    this.root.replaceChildren();

    const headerCard = el("div", "card");
    headerCard.appendChild(el("h2", "card-title", "Conexao e Telemetria do Dispositivo"));

    const summaryGrid = el("div", "kv-grid");
    const desc = state.session.descriptor;

    const statusRow = el("div", "kv-item");
    statusRow.appendChild(el("span", "kv-label", "Estado da Sessao"));
    statusRow.appendChild(
      el("strong", "kv-value", formatConnectionStateLabel(state.session.connection_state)),
    );
    summaryGrid.appendChild(statusRow);

    const modeRow = el("div", "kv-item");
    modeRow.appendChild(el("span", "kv-label", "Transporte Ativo"));
    modeRow.appendChild(
      el(
        "strong",
        "kv-value",
        desc ? `${desc.product_name} (${formatConnectionModeLabel(desc.mode)})` : "Nenhum",
      ),
    );
    summaryGrid.appendChild(modeRow);

    const batInfo = formatBatteryDisplay(state.battery);
    const batRow = el("div", "kv-item");
    batRow.appendChild(el("span", "kv-label", "Bateria"));
    batRow.appendChild(
      el("strong", "kv-value battery-readout", `${batInfo.text} - ${batInfo.detail}`),
    );
    summaryGrid.appendChild(batRow);

    const originRow = el("div", "kv-item");
    originRow.appendChild(el("span", "kv-label", "Origem de Execucao"));
    originRow.appendChild(
      createSupportBadge(desc?.capabilities.dpi_stages ?? "Unimplemented"),
    );
    summaryGrid.appendChild(originRow);

    headerCard.appendChild(summaryGrid);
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
    headerCard.appendChild(this.alertEl);
    this.root.appendChild(headerCard);

    // Transport selector & simulator controls
    const selectorCard = el("div", "card");
    selectorCard.appendChild(el("h3", "card-subtitle", "Seletor Manual de Transporte e Simulador"));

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
      document.createTextNode("Incluir transportes simulados (USB / 2.4 GHz / BLE ReadOnly)"),
    );
    selectorCard.appendChild(simToggleLabel);

    const controlsRow = el("div", "controls-row");
    const select = document.createElement("select");
    select.className = "input-select";
    const autoOpt = document.createElement("option");
    autoOpt.value = "";
    autoOpt.textContent = "Selecao automatica (USB > 2.4 GHz > BLE)";
    select.appendChild(autoOpt);
    for (const dev of this.devices) {
      const opt = document.createElement("option");
      opt.value = dev.device_id;
      const vidHex = dev.vendor_id.toString(16).toUpperCase().padStart(4, "0");
      const pidHex = dev.product_id.toString(16).toUpperCase().padStart(4, "0");
      opt.textContent = `${dev.product_name} [${formatConnectionModeLabel(dev.mode)} | ${vidHex}:${pidHex}]`;
      select.appendChild(opt);
    }
    select.value = this.selectedDeviceId;
    select.addEventListener("change", () => {
      this.selectedDeviceId = select.value;
    });
    controlsRow.appendChild(select);

    const scanBtn = el("button", "btn btn-secondary", "Escanear");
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
    disconnectBtn.addEventListener("click", async () => {
      const res = await rs7Ipc.disconnectDevice();
      if (!res.ok && res.error) {
        this.callbacks.onError(`${res.error.code}: ${res.error.message}`);
      }
      await this.callbacks.onStateChanged();
    });
    controlsRow.appendChild(disconnectBtn);

    selectorCard.appendChild(controlsRow);
    this.root.appendChild(selectorCard);

    // Simulation fault injection card
    const faultCard = el("div", "card");
    faultCard.appendChild(el("h3", "card-subtitle", "Injecao de Falhas (Modo Simulado)"));
    faultCard.appendChild(
      el(
        "p",
        "muted-note",
        "Permite validar timeouts, perda de link e corrupcao de checksum preservando configuracoes locais.",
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
    faultCard.appendChild(faultRow);
    this.root.appendChild(faultCard);

    // Capabilities matrix card
    if (desc) {
      const capCard = el("div", "card");
      capCard.appendChild(el("h3", "card-subtitle", "Matriz de Capacidades do Transporte Ativo"));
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

  public async scan(): Promise<void> {
    const res = await rs7Ipc.scanDevices(this.includeSimulated);
    if (res.ok && res.data) {
      this.devices = res.data;
    } else if (res.error) {
      this.callbacks.onError(`${res.error.code}: ${res.error.message}`);
    }
    await this.callbacks.onStateChanged();
  }
}
