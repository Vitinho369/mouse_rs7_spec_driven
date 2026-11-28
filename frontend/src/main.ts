import "./styles/desktop.css";

import { ButtonsPanel } from "./components/ButtonsPanel.ts";
import { DeviceStatusPanel } from "./components/DeviceStatusPanel.ts";
import { InspectorPanel } from "./components/InspectorPanel.ts";
import { MacrosPanel } from "./components/MacrosPanel.ts";
import { PerformancePanel } from "./components/PerformancePanel.ts";
import { ProfilesPanel } from "./components/ProfilesPanel.ts";
import { el, renderAlertBanner } from "./components/uiHelpers.ts";
import {
  type AppSessionStateDto,
  formatBatteryDisplay,
  formatConnectionStateLabel,
} from "./services/contracts.ts";
import { rs7Ipc } from "./services/ipc.ts";

type TabId = "device" | "performance" | "buttons" | "macros" | "profiles" | "inspector";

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
  private headerStatusEl: HTMLElement;
  private headerBatteryEl: HTMLElement;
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
    this.headerStatusEl = el("span", "status-badge", "Desconectado");
    this.headerBatteryEl = el("span", "status-badge", "Bateria: --%");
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
    });
    this.performancePanel = new PerformancePanel({
      onStateChanged: refresh,
      onPendingChange: (pending) => {
        this.state.has_pending_changes = pending;
      },
      onStatusMessage: showToast,
    });
    this.buttonsPanel = new ButtonsPanel({
      onStateChanged: refresh,
      onPendingChange: (pending) => {
        this.state.has_pending_changes = pending;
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
    const titleGroup = el("div", "title-group");
    titleGroup.appendChild(el("h1", "", "Mouse RS7 Controller"));
    titleGroup.appendChild(
      el("span", "muted-note", "Protocolo segregado com simulacao offline"),
    );
    header.appendChild(titleGroup);

    const statusGroup = el("div", "badge-group");
    statusGroup.appendChild(this.headerStatusEl);
    statusGroup.appendChild(this.headerBatteryEl);
    header.appendChild(statusGroup);
    this.root.appendChild(header);
    this.root.appendChild(this.toastEl);

    const shellBody = el("div", "workspace-grid");
    shellBody.appendChild(this.navEl);
    shellBody.appendChild(this.contentEl);
    this.root.appendChild(shellBody);

    this.root.dataset.ready = "true";

    await this.setupEventListeners();
    await this.devicePanel.scan();
    await this.inspectorPanel.refreshFromBackend();
    await this.refreshSessionState();
  }

  private async setupEventListeners(): Promise<void> {
    await rs7Ipc.onConnectionChanged((snapshot) => {
      this.state.session = snapshot;
      this.renderChromeAndPanel();
    });

    await rs7Ipc.onBatteryUpdated((battery) => {
      this.state.battery = battery;
      this.renderChromeAndPanel();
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

  private renderChromeAndPanel(): void {
    this.headerStatusEl.textContent = formatConnectionStateLabel(
      this.state.session.connection_state,
    );
    const bat = formatBatteryDisplay(this.state.battery);
    this.headerBatteryEl.textContent = `Bateria: ${bat.text} (${bat.detail})`;

    this.renderNav();
    this.contentEl.replaceChildren();

    switch (this.activeTab) {
      case "device":
        this.devicePanel.render(this.state);
        this.contentEl.appendChild(this.devicePanel.root);
        break;
      case "performance":
        this.performancePanel.render(this.state);
        this.contentEl.appendChild(this.performancePanel.root);
        break;
      case "buttons":
        this.buttonsPanel.render(this.state);
        this.contentEl.appendChild(this.buttonsPanel.root);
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
    const tabs: [TabId, string][] = [
      ["device", "Dispositivo e Conexao"],
      ["performance", "Desempenho e DPI"],
      ["buttons", "Botoes (1-8)"],
      ["macros", `Macros (${macroCount}/32)`],
      ["profiles", "Perfis e Reset"],
      ["inspector", "Inspetor de Pacotes"],
    ];

    for (const [id, label] of tabs) {
      const btn = el(
        "button",
        id === this.activeTab ? "nav-item nav-item-active" : "nav-item",
        label,
      );
      btn.type = "button";
      btn.addEventListener("click", () => {
        this.activeTab = id;
        if (id === "inspector") {
          void this.inspectorPanel.refreshFromBackend().then(() => {
            this.renderChromeAndPanel();
          });
        } else {
          this.renderChromeAndPanel();
        }
      });
      this.navEl.appendChild(btn);
    }
  }
}

const root = document.getElementById("app");
if (root) {
  const app = new DesktopApp(root);
  void app.mount();
}
