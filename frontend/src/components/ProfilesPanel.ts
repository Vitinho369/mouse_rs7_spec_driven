import {
  type AppSessionStateDto,
  formatSyncStatusLabel,
  isFeatureSupported,
} from "../services/contracts.ts";
import { rs7Ipc } from "../services/ipc.ts";
import { createSupportBadge, el, renderAlertBanner } from "./uiHelpers.ts";

export interface ProfilesPanelCallbacks {
  onStateChanged: () => Promise<void>;
  onStatusMessage: (severity: "info" | "warning" | "error", msg: string) => void;
}

export class ProfilesPanel {
  public readonly root: HTMLElement;
  private filePath = "rs7_profile.json";
  private resetConfirmed = false;
  private alertEl: HTMLElement;

  constructor(private readonly callbacks: ProfilesPanelCallbacks) {
    this.root = el("section", "panel-stack");
    this.alertEl = el("div", "alert-banner hidden");
  }

  public render(state: AppSessionStateDto): void {
    this.root.replaceChildren();
    const caps = state.session.descriptor?.capabilities;
    const resetSupported = isFeatureSupported(caps?.factory_reset);

    // SyncStatus card
    const syncCard = el("div", "card");
    syncCard.appendChild(el("h2", "card-title", "Perfis, Sincronizacao e Restauracao de Fabrica"));

    const syncGrid = el("div", "kv-grid");
    const profileItem = el("div", "kv-item");
    profileItem.appendChild(el("span", "kv-label", "Perfil Ativo"));
    profileItem.appendChild(
      el(
        "strong",
        "kv-value",
        state.profile
          ? `${state.profile.profile_name} (${state.profile.source_origin})`
          : "Nenhum",
      ),
    );
    syncGrid.appendChild(profileItem);

    const syncItem = el("div", "kv-item");
    syncItem.appendChild(el("span", "kv-label", "Status de Sincronizacao"));
    syncItem.appendChild(el("strong", "kv-value", formatSyncStatusLabel(state.sync_status)));
    syncGrid.appendChild(syncItem);
    syncCard.appendChild(syncGrid);

    if (state.sync_status === "Diverged") {
      const reconRow = el("div", "actions-row");
      reconRow.appendChild(
        el(
          "span",
          "muted-note",
          "O software nunca sobrescreve configuracoes locais ou do mouse silenciosamente.",
        ),
      );
      const keepBtn = el("button", "btn btn-secondary", "Manter Perfil Local (Confirmar)");
      keepBtn.type = "button";
      keepBtn.addEventListener("click", async () => {
        await rs7Ipc.reconcileKeepLocal();
        this.callbacks.onStatusMessage("info", "Perfil local confirmado como referencia ativa.");
        await this.callbacks.onStateChanged();
      });
      reconRow.appendChild(keepBtn);
      syncCard.appendChild(reconRow);
    }
    this.root.appendChild(syncCard);

    // Import/Export card
    const ioCard = el("div", "card");
    ioCard.appendChild(el("h3", "card-subtitle", "Importar / Exportar Perfil (JSON e XML)"));

    const pathRow = el("div", "controls-row");
    const pathInput = document.createElement("input");
    pathInput.type = "text";
    pathInput.className = "input-text";
    pathInput.value = this.filePath;
    pathInput.placeholder = "Caminho do arquivo .json ou .xml";
    pathInput.addEventListener("input", () => {
      this.filePath = pathInput.value;
    });
    pathRow.appendChild(pathInput);

    const exportJsonBtn = el("button", "btn btn-primary", "Exportar JSON");
    exportJsonBtn.type = "button";
    exportJsonBtn.addEventListener("click", async () => {
      const res = await rs7Ipc.exportProfile("json", this.filePath);
      if (!res.ok && res.error) {
        renderAlertBanner(this.alertEl, "error", res.error.message);
        this.callbacks.onStatusMessage("error", res.error.message);
      } else {
        const msg = `Perfil JSON exportado para ${res.data?.exported_path ?? this.filePath}.`;
        renderAlertBanner(this.alertEl, "info", msg);
        this.callbacks.onStatusMessage("info", msg);
      }
    });
    pathRow.appendChild(exportJsonBtn);

    const importJsonBtn = el("button", "btn btn-secondary", "Importar JSON");
    importJsonBtn.type = "button";
    importJsonBtn.addEventListener("click", async () => {
      const res = await rs7Ipc.importProfile("json", this.filePath);
      if (!res.ok && res.error) {
        renderAlertBanner(
          this.alertEl,
          "error",
          `Importacao rejeitada (perfil anterior mantido): ${res.error.message}`,
        );
        this.callbacks.onStatusMessage("error", res.error.message);
      } else {
        renderAlertBanner(
          this.alertEl,
          "info",
          "Perfil JSON importado e validado com seguranca.",
        );
        this.callbacks.onStatusMessage("info", "Perfil JSON importado.");
        await this.callbacks.onStateChanged();
      }
    });
    pathRow.appendChild(importJsonBtn);

    const xmlBtn = el(
      "button",
      "btn btn-secondary",
      "Exportar XML (Aguarda T060)",
    );
    xmlBtn.type = "button";
    xmlBtn.addEventListener("click", async () => {
      const res = await rs7Ipc.exportProfile("xml", this.filePath);
      if (!res.ok && res.error) {
        renderAlertBanner(
          this.alertEl,
          "warning",
          `XML ainda nao implementado (depende T009/T060): ${res.error.message}`,
        );
      }
    });
    pathRow.appendChild(xmlBtn);

    ioCard.appendChild(pathRow);
    ioCard.appendChild(this.alertEl);
    this.root.appendChild(ioCard);

    // Factory reset card
    const resetCard = el("div", "card");
    const resetHeader = el("div", "card-header-row");
    resetHeader.appendChild(el("h3", "card-subtitle", "Restauracao de Fabrica (SC-010)"));
    resetHeader.appendChild(createSupportBadge(caps?.factory_reset));
    resetCard.appendChild(resetHeader);

    const confirmLabel = el("label", "checkbox-row");
    const confirmBox = document.createElement("input");
    confirmBox.type = "checkbox";
    confirmBox.checked = this.resetConfirmed;
    confirmBox.addEventListener("change", () => {
      this.resetConfirmed = confirmBox.checked;
      this.render(state);
    });
    confirmLabel.appendChild(confirmBox);
    confirmLabel.appendChild(
      document.createTextNode(
        "Confirmo que desejo restaurar as configuracoes padrao no transporte ativo.",
      ),
    );
    resetCard.appendChild(confirmLabel);

    const resetBtn = el("button", "btn btn-danger", "Restaurar Padroes de Fabrica");
    resetBtn.type = "button";
    resetBtn.disabled = !this.resetConfirmed;
    resetBtn.addEventListener("click", async () => {
      const res = await rs7Ipc.restoreFactoryDefaults(this.resetConfirmed);
      if (!res.ok && res.error) {
        renderAlertBanner(this.alertEl, "error", res.error.message);
        this.callbacks.onStatusMessage("error", res.error.message);
      } else {
        this.resetConfirmed = false;
        renderAlertBanner(
          this.alertEl,
          "info",
          resetSupported
            ? "Restauracao concluida."
            : "Restauracao concluida em modo simulado.",
        );
        this.callbacks.onStatusMessage("info", "Restauracao concluida.");
        await this.callbacks.onStateChanged();
      }
    });
    resetCard.appendChild(resetBtn);
    this.root.appendChild(resetCard);
  }
}
