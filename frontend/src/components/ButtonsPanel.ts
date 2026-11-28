import {
  type AppSessionStateDto,
  type ButtonMappingDto,
  isFeatureSupported,
} from "../services/contracts.ts";
import { rs7Ipc } from "../services/ipc.ts";
import { PendingChangesTracker, validateButtonMapping } from "../services/validation.ts";
import { createSupportBadge, el, renderAlertBanner } from "./uiHelpers.ts";

const BUTTON_ACTIONS = [
  "PrimaryClick",
  "SecondaryClick",
  "MiddleClick",
  "Forward",
  "Back",
  "ScrollUp",
  "ScrollDown",
  "DpiCycle",
  "DpiUp",
  "DpiDown",
  "KeyCombo",
  "Media",
  "MacroRef",
  "Disabled",
] as const;

export interface ButtonsPanelCallbacks {
  onStateChanged: () => Promise<void>;
  onPendingChange: (pending: boolean) => void;
  onStatusMessage: (severity: "info" | "warning" | "error", msg: string) => void;
}

export class ButtonsPanel {
  public readonly root: HTMLElement;
  private draft: ButtonMappingDto | null = null;
  private readonly pending = new PendingChangesTracker();
  private alertEl: HTMLElement;

  constructor(private readonly callbacks: ButtonsPanelCallbacks) {
    this.root = el("section", "panel-stack");
    this.alertEl = el("div", "alert-banner hidden");
  }

  public syncFromState(state: AppSessionStateDto): void {
    if (!this.pending.isPending() && state.profile) {
      this.draft = structuredClone(state.profile.buttons);
    }
  }

  public render(state: AppSessionStateDto): void {
    this.syncFromState(state);
    this.root.replaceChildren();

    if (!this.draft || !state.profile) {
      this.root.appendChild(el("div", "card", "Carregando mapeamento de botoes..."));
      return;
    }

    const caps = state.session.descriptor?.capabilities;
    const supported = isFeatureSupported(caps?.button_mapping);
    const macroIds = new Set(state.profile.macros.map((m) => m.id));

    const card = el("div", "card");
    const header = el("div", "card-header-row");
    header.appendChild(el("h2", "card-title", "Mapeamento dos Oito Botoes"));
    const badges = el("div", "badge-group");
    if (this.pending.isPending()) {
      badges.appendChild(el("span", "badge badge-pending", "Alteracoes pendentes"));
    }
    badges.appendChild(createSupportBadge(caps?.button_mapping));
    header.appendChild(badges);
    card.appendChild(header);

    card.appendChild(
      el(
        "p",
        "muted-note",
        "Invariante de seguranca: ao menos um botao deve permanecer atribuido a PrimaryClick. O mapeamento fisico dos botoes 7 e 8 permanece pendente de confirmacao na Fase 2 (static-yjxui.md).",
      ),
    );

    const grid = el("div", "buttons-grid");
    for (const slot of this.draft.slots) {
      const row = el("div", "button-slot-row");
      const labelSuffix =
        slot.physical_id >= 7 ? " (posicao pendente de RE)" : "";
      row.appendChild(
        el("span", "stage-label", `Botao ${slot.physical_id}${labelSuffix}`),
      );

      const actionSelect = document.createElement("select");
      actionSelect.className = "input-select";
      for (const act of BUTTON_ACTIONS) {
        const opt = document.createElement("option");
        opt.value = act;
        opt.textContent = act;
        actionSelect.appendChild(opt);
      }
      actionSelect.value = slot.action_kind;
      actionSelect.addEventListener("change", () => {
        slot.action_kind = actionSelect.value;
        if (
          slot.action_kind !== "KeyCombo" &&
          slot.action_kind !== "Media" &&
          slot.action_kind !== "MacroRef"
        ) {
          slot.action_value = null;
        }
        this.markDirty();
        this.render(state);
      });
      row.appendChild(actionSelect);

      if (slot.action_kind === "MacroRef") {
        const macroSel = document.createElement("select");
        macroSel.className = "input-select";
        const emptyOpt = document.createElement("option");
        emptyOpt.value = "";
        emptyOpt.textContent = "-- Selecione Macro --";
        macroSel.appendChild(emptyOpt);
        for (const m of state.profile.macros) {
          const opt = document.createElement("option");
          opt.value = m.id;
          opt.textContent = `${m.name} (${m.id})`;
          macroSel.appendChild(opt);
        }
        macroSel.value = slot.action_value ?? "";
        macroSel.addEventListener("change", () => {
          slot.action_value = macroSel.value || null;
          this.markDirty();
        });
        row.appendChild(macroSel);
      } else if (slot.action_kind === "KeyCombo" || slot.action_kind === "Media") {
        const valInput = document.createElement("input");
        valInput.type = "text";
        valInput.className = "input-text";
        valInput.placeholder =
          slot.action_kind === "KeyCombo" ? "Ex.: Ctrl+C" : "Ex.: PlayPause";
        valInput.value = slot.action_value ?? "";
        valInput.addEventListener("input", () => {
          slot.action_value = valInput.value;
          this.markDirty();
        });
        row.appendChild(valInput);
      } else {
        row.appendChild(el("span", "muted-note", "Sem parametro"));
      }

      grid.appendChild(row);
    }
    card.appendChild(grid);

    const validationErrors = validateButtonMapping(this.draft, macroIds);
    if (validationErrors.length > 0) {
      renderAlertBanner(this.alertEl, "error", validationErrors.join(" "));
    } else if (!supported) {
      renderAlertBanner(
        this.alertEl,
        "warning",
        "Transporte ativo nao suporta gravacao de mapeamento de botoes (Unimplemented).",
      );
    } else {
      renderAlertBanner(this.alertEl, "info", "");
    }
    card.appendChild(this.alertEl);

    const actions = el("div", "actions-row");
    const applyBtn = el("button", "btn btn-primary", "Aplicar");
    applyBtn.type = "button";
    applyBtn.disabled = validationErrors.length > 0;
    applyBtn.addEventListener("click", async () => {
      if (!this.draft) {
        return;
      }
      const res = await rs7Ipc.applyButtonMappings(this.draft);
      if (!res.ok) {
        const msg = res.error?.message ?? "Falha ao aplicar mapeamento de botoes.";
        this.callbacks.onStatusMessage("error", msg);
        renderAlertBanner(this.alertEl, "error", msg);
        return;
      }
      this.pending.markApplied();
      this.callbacks.onPendingChange(false);
      this.callbacks.onStatusMessage(
        "info",
        `Mapeamento de botoes aplicado (${res.data?.execution_origin ?? "Simulated"}).`,
      );
      await this.callbacks.onStateChanged();
    });
    actions.appendChild(applyBtn);
    card.appendChild(actions);

    this.root.appendChild(card);
  }

  private markDirty(): void {
    this.pending.markDirty();
    this.callbacks.onPendingChange(true);
    void rs7Ipc.setPendingChanges(true);
  }
}
