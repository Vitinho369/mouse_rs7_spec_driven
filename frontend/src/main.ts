import "./styles/desktop.css";

import { ButtonsPanel } from "./components/ButtonsPanel.ts";
import { DeviceStatusPanel } from "./components/DeviceStatusPanel.ts";
import { InspectorPanel } from "./components/InspectorPanel.ts";
import { MacrosPanel } from "./components/MacrosPanel.ts";
import { PerformancePanel } from "./components/PerformancePanel.ts";
import { ProfilesPanel } from "./components/ProfilesPanel.ts";
import {
  type NavIconName,
  createBatteryMeter,
  createNavIcon,
  el,
  renderAlertBanner,
} from "./components/uiHelpers.ts";
import {
  type AppSessionStateDto,
  formatBatteryDisplay,
  formatConnectionModeLabel,
  formatConnectionStateLabel,
} from "./services/contracts.ts";
import { rs7Ipc } from "./services/ipc.ts";
import { formatExecutionOriginBadge } from "./services/validation.ts";

export type TabId =
  | "device"
  | "buttons"
  | "performance"
  | "macros"
  | "profiles"
  | "inspector";

function defaultFallbackState(): AppSessionStateDto {
  return {
    session: {
      descriptor: null,
      connection_state: "Disconnected",
      last_error: null,
    },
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
  };
}

class DesktopApp {
  private state: AppSessionStateDto = defaultFallbackState();
  private activeTab: TabId = "device";
  private pendingPerf = false;
  private pendingButtons = false;

  private headerSubtitleEl: HTMLElement;
  private headerStatusPillEl: HTMLElement;
  private headerBatteryPillEl: HTMLElement;
  private headerOriginPillEl: HTMLElement;
  private headerPendingBadgeEl: HTMLElement;
  private toastEl: HTMLElement;
  private navEl: HTMLElement;
  private contentEl: HTMLElement;

  private readonly devicePanel: DeviceStatusPanel;
  private readonly performancePanel: PerformancePanel;
  private readonly buttonsPanel: ButtonsPanel;
  private readonly macrosPanel: MacrosPanel;
  private readonly profilesPanel: ProfilesPanel;
  private readonly inspectorPanel: InspectorPanel;

  constructor(private readonly root: HTMLElement) {
    this.headerSubtitleEl = el("p", "header-subtitle", "Aguardando deteccao do mouse RS7");
    this.headerStatusPillEl = el("div", "telemetry-pill");
    this.headerBatteryPillEl = el("div", "telemetry-pill battery-pill");
    this.headerOriginPillEl = el("span", "badge");
    this.headerPendingBadgeEl = el("span", "badge badge-pending hidden", "Alteracoes pendentes");
    this.toastEl = el("div", "alert-banner hidden");
    this.navEl = el("nav", "sidebar-nav");
    this.contentEl = el("div", "workspace-content");

    const refresh = async (): Promise<void> => {
      await this.refreshSessionState();
    };
    const showToast = (severity: "info" | "warning" | "error", msg: string): void => {
      renderAlertBanner(this.toastEl, severity, msg);
    };

    this.devicePanel = new DeviceStatusPanel({
      onStateChanged: refresh,
      onError: (msg) => showToast("error", msg),
      onNavigate: (tab) => this.selectTab(tab),
    });
    this.performancePanel = new PerformancePanel({
      onStateChanged: refresh,
      onPendingChange: (pending) => {
        this.pendingPerf = pending;
        this.state.has_pending_changes = this.pendingPerf || this.pendingButtons;
        this.updateHeaderTelemetry();
        this.renderNav();
      },
      onStatusMessage: showToast,
    });
    this.buttonsPanel = new ButtonsPanel({
      onStateChanged: refresh,
      onPendingChange: (pending) => {
        this.pendingButtons = pending;
        this.state.has_pending_changes = this.pendingPerf || this.pendingButtons;
        this.updateHeaderTelemetry();
        this.renderNav();
      },
      onStatusMessage: showToast,
    });
    this.macrosPanel = new MacrosPanel({
      onStateChanged: refresh,
      onStatusMessage: showToast,
    });
    this.profilesPanel = new ProfilesPanel({
      onStateChanged: refresh,
      onStatusMessage: showToast,
    });
    this.inspectorPanel = new InspectorPanel();
  }

  public async mount(): Promise<void> {
    this.root.replaceChildren();

    const header = el("header", "desktop-header");

    const brandBlock = el("div", "brand-block");
    const brandMark = el("div", "brand-mark");
    brandMark.appendChild(createNavIcon("device"));
    brandBlock.appendChild(brandMark);

    const titleGroup = el("div", "title-group");
    titleGroup.appendChild(el("h1", "", "Mouse RS7 Controller"));
    titleGroup.appendChild(this.headerSubtitleEl);
    brandBlock.appendChild(titleGroup);
    header.appendChild(brandBlock);

    const telemetryGroup = el("div", "header-telemetry");
    telemetryGroup.appendChild(this.headerPendingBadgeEl);
    telemetryGroup.appendChild(this.headerOriginPillEl);
    telemetryGroup.appendChild(this.headerStatusPillEl);
    telemetryGroup.appendChild(this.headerBatteryPillEl);
    header.appendChild(telemetryGroup);

    this.root.appendChild(header);
    this.root.appendChild(this.toastEl);

    const shellBody = el("div", "workspace-grid");
    shellBody.appendChild(this.navEl);
    shellBody.appendChild(this.contentEl);
    this.root.appendChild(shellBody);

    this.root.dataset.ready = "true";

    await this.setupEventListeners();
    await this.devicePanel.scan(false);
    await this.inspectorPanel.refreshFromBackend();
    await this.refreshSessionState();
  }

  private selectTab(tab: TabId): void {
    this.activeTab = tab;
    if (tab === "inspector") {
      void this.inspectorPanel.refreshFromBackend().then(() => {
        this.renderChromeAndPanel();
      });
    } else {
      this.renderChromeAndPanel();
    }
  }

  private async setupEventListeners(): Promise<void> {
    await rs7Ipc.onConnectionChanged((snapshot) => {
      this.state.session = snapshot;
      this.renderChromeAndPanel();
      void this.devicePanel.scan(false);
      void this.refreshSessionState();
    });

    await rs7Ipc.onBatteryUpdated((battery) => {
      this.state.battery = battery;
      this.updateHeaderTelemetry();
      if (this.activeTab === "device") {
        this.devicePanel.render(this.state);
      }
    });

    await rs7Ipc.onPacketLogged((entry) => {
      this.inspectorPanel.appendEntry(entry);
      if (this.activeTab === "inspector") {
        this.inspectorPanel.render();
      }
    });

    await rs7Ipc.onNotification((note) => {
      renderAlertBanner(
        this.toastEl,
        note.severity,
        `${note.title}: ${note.message}`,
      );
    });
  }

  public async refreshSessionState(): Promise<void> {
    const res = await rs7Ipc.getSessionState();
    if (res.ok && res.data) {
      this.state = res.data;
    } else if (res.error) {
      renderAlertBanner(this.toastEl, "warning", res.error.message);
    }
    this.renderChromeAndPanel();
  }

  private updateHeaderTelemetry(): void {
    const desc = this.state.session.descriptor;
    const connState = this.state.session.connection_state;

    if (desc) {
      const vidHex = desc.vendor_id.toString(16).toUpperCase().padStart(4, "0");
      const pidHex = desc.product_id.toString(16).toUpperCase().padStart(4, "0");
      this.headerSubtitleEl.textContent = `${desc.product_name} | ${formatConnectionModeLabel(desc.mode)} (${vidHex}:${pidHex})`;
    } else {
      this.headerSubtitleEl.textContent = "Conecte o mouse RS7 ou selecione um simulador offline";
    }

    // Connection status pill
    this.headerStatusPillEl.replaceChildren();
    let stateClass = "telemetry-pill";
    if (connState === "ConnectedControllable") {
      stateClass = "telemetry-pill pill-connected";
    } else if (connState === "ConnectedReadOnly") {
      stateClass = "telemetry-pill pill-readonly";
    } else if (connState === "Connecting") {
      stateClass = "telemetry-pill pill-connecting";
    } else if (typeof connState !== "string") {
      stateClass = "telemetry-pill pill-error";
    }
    this.headerStatusPillEl.className = stateClass;
    this.headerStatusPillEl.appendChild(el("span", "status-dot"));
    this.headerStatusPillEl.appendChild(
      el("span", "", formatConnectionStateLabel(connState)),
    );

    // Origin badge (Hardware Real vs Simulado)
    if (desc) {
      const isSimulated = desc.device_id.startsWith("sim://");
      this.headerOriginPillEl.className = isSimulated
        ? "badge badge-simulated"
        : "badge badge-proven";
      this.headerOriginPillEl.textContent = formatExecutionOriginBadge(
        isSimulated ? "Simulated" : "RealHardware",
      );
    } else {
      this.headerOriginPillEl.className = "badge badge-unimplemented";
      this.headerOriginPillEl.textContent = "Sem dispositivo";
    }

    // Pending badge
    const anyPending = this.pendingPerf || this.pendingButtons || this.state.has_pending_changes;
    this.headerPendingBadgeEl.className = anyPending
      ? "badge badge-pending"
      : "badge badge-pending hidden";

    // 4-segment battery pill
    this.headerBatteryPillEl.replaceChildren();
    this.headerBatteryPillEl.appendChild(createBatteryMeter(this.state.battery));
    const bat = formatBatteryDisplay(this.state.battery);
    const batTextWrap = el("div", "battery-text-stack");
    batTextWrap.appendChild(el("span", "battery-pct", bat.text));
    batTextWrap.appendChild(el("span", "battery-detail", bat.detail));
    this.headerBatteryPillEl.appendChild(batTextWrap);
  }

  private renderChromeAndPanel(): void {
    this.updateHeaderTelemetry();
    this.renderNav();
    this.contentEl.replaceChildren();

    switch (this.activeTab) {
      case "device":
        this.devicePanel.render(this.state);
        this.contentEl.appendChild(this.devicePanel.root);
        break;
      case "buttons":
        this.buttonsPanel.render(this.state);
        this.contentEl.appendChild(this.buttonsPanel.root);
        break;
      case "performance":
        this.performancePanel.render(this.state);
        this.contentEl.appendChild(this.performancePanel.root);
        break;
      case "macros":
        this.macrosPanel.render(this.state);
        this.contentEl.appendChild(this.macrosPanel.root);
        break;
      case "profiles":
        this.profilesPanel.render(this.state);
        this.contentEl.appendChild(this.profilesPanel.root);
        break;
      case "inspector":
        this.inspectorPanel.render();
        this.contentEl.appendChild(this.inspectorPanel.root);
        break;
    }
  }

  private renderNav(): void {
    this.navEl.replaceChildren();
    const macroCount = this.state.profile?.macros.length ?? 0;

    const mainTabs: {
      id: TabId;
      icon: NavIconName;
      label: string;
      pending?: boolean;
      count?: string;
    }[] = [
      { id: "device", icon: "device", label: "Dispositivo" },
      { id: "buttons", icon: "buttons", label: "Botoes (1-8)", pending: this.pendingButtons },
      { id: "performance", icon: "performance", label: "DPI e Sensor", pending: this.pendingPerf },
      { id: "macros", icon: "macros", label: "Macros", count: `${macroCount}/32` },
      { id: "profiles", icon: "profiles", label: "Perfis e Reset" },
    ];

    this.navEl.appendChild(el("div", "nav-section-label", "Configuracao RS7"));
    for (const item of mainTabs) {
      this.navEl.appendChild(this.createNavButton(item));
    }

    this.navEl.appendChild(el("div", "nav-divider"));
    this.navEl.appendChild(el("div", "nav-section-label", "Diagnostico"));
    this.navEl.appendChild(
      this.createNavButton({
        id: "inspector",
        icon: "inspector",
        label: "Inspetor HID",
      }),
    );
  }

  private createNavButton(item: {
    id: TabId;
    icon: NavIconName;
    label: string;
    pending?: boolean;
    count?: string;
  }): HTMLButtonElement {
    const btn = el(
      "button",
      item.id === this.activeTab ? "nav-item nav-item-active" : "nav-item",
    );
    btn.type = "button";
    btn.appendChild(createNavIcon(item.icon));
    btn.appendChild(el("span", "nav-label-text", item.label));
    if (item.pending) {
      const dot = el("span", "nav-dot-pending");
      dot.title = "Alteracoes pendentes";
      btn.appendChild(dot);
    }
    if (item.count) {
      btn.appendChild(el("span", "nav-count-pill", item.count));
    }
    btn.addEventListener("click", () => {
      this.selectTab(item.id);
    });
    return btn;
  }
}

const root = document.getElementById("app");
if (root) {
  const app = new DesktopApp(root);
  void app.mount();
}
