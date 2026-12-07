import {
  type AppSessionStateDto,
  type ButtonMappingDto,
  isFeatureSupported,
} from "../services/contracts.ts";
import { rs7Ipc } from "../services/ipc.ts";
import { PendingChangesTracker, validateButtonMapping } from "../services/validation.ts";
import { createSupportBadge, el, renderAlertBanner } from "./uiHelpers.ts";

const BUTTON_ACTION_OPTIONS: { value: string; label: string }[] = [
  { value: "PrimaryClick", label: "Clique Principal (PrimaryClick)" },
  { value: "SecondaryClick", label: "Clique Secundario (SecondaryClick)" },
  { value: "MiddleClick", label: "Botao do Meio (MiddleClick)" },
  { value: "Forward", label: "Avancar (Forward)" },
  { value: "Back", label: "Voltar (Back)" },
  { value: "ScrollUp", label: "Rolar para Cima (ScrollUp)" },
  { value: "ScrollDown", label: "Rolar para Baixo (ScrollDown)" },
  { value: "DpiCycle", label: "Alternar DPI (DpiCycle)" },
  { value: "DpiUp", label: "Aumentar DPI (DpiUp)" },
  { value: "DpiDown", label: "Diminuir DPI (DpiDown)" },
  { value: "KeyCombo", label: "Atalho de Teclado (KeyCombo)" },
  { value: "Media", label: "Controle Multimidia (Media)" },
  { value: "MacroRef", label: "Macro (MacroRef)" },
  { value: "Disabled", label: "Desativado (Disabled)" },
];

const PHYSICAL_SLOT_META: Record<
  number,
  { title: string; hint: string; pinX: number; pinY: number; anchorX: number; anchorY: number }
> = {
  1: {
    title: "Botao 1",
    hint: "Clique esquerdo",
    pinX: 46,
    pinY: 64,
    anchorX: 105,
    anchorY: 78,
  },
  2: {
    title: "Botao 2",
    hint: "Clique direito",
    pinX: 254,
    pinY: 64,
    anchorX: 195,
    anchorY: 78,
  },
  3: {
    title: "Botao 3",
    hint: "Clique da roda",
    pinX: 254,
    pinY: 110,
    anchorX: 150,
    anchorY: 88,
  },
  4: {
    title: "Botao 4",
    hint: "Lateral traseiro (Voltar)",
    pinX: 46,
    pinY: 208,
    anchorX: 93,
    anchorY: 204,
  },
  5: {
    title: "Botao 5",
    hint: "Lateral frontal (Avancar)",
    pinX: 46,
    pinY: 162,
    anchorX: 93,
    anchorY: 162,
  },
  6: {
    title: "Botao 6",
    hint: "Topo / DPI Loop",
    pinX: 254,
    pinY: 154,
    anchorX: 150,
    anchorY: 132,
  },
  7: {
    title: "Botao 7",
    hint: "Rolar para cima",
    pinX: 150,
    pinY: 26,
    anchorX: 150,
    anchorY: 66,
  },
  8: {
    title: "Botao 8",
    hint: "Rolar para baixo",
    pinX: 254,
    pinY: 198,
    anchorX: 156,
    anchorY: 104,
  },
};

const MEDIA_SUGGESTIONS = [
  "PlayPause",
  "VolumeUp",
  "VolumeDown",
  "Mute",
  "NextTrack",
  "PrevTrack",
  "Stop",
] as const;

const SVG_NS = "http://www.w3.org/2000/svg";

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
  private selectedSlotId = 1;
  private isApplying = false;
  private applyErrorMessage: string | null = null;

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
    const isReal24g = caps?.button_mapping === "Proven";
    const macroIds = new Set(state.profile.macros.map((m) => m.id));

    const card = el("div", "card");
    const header = el("div", "card-header-row");
    const titleStack = el("div", "card-title-stack");
    titleStack.appendChild(el("h2", "card-title", "Personalizacao dos Botoes (1 a 8)"));
    titleStack.appendChild(
      el(
        "p",
        "muted-note",
        "Clique em um pino do mouse ou escolha a funcao na lista. Ao menos um botao deve permanecer como Clique Principal (PrimaryClick).",
      ),
    );
    header.appendChild(titleStack);

    const badges = el("div", "badge-group");
    if (this.pending.isPending()) {
      badges.appendChild(el("span", "badge badge-pending", "Alteracoes pendentes"));
    }
    badges.appendChild(createSupportBadge(caps?.button_mapping));
    header.appendChild(badges);
    card.appendChild(header);

    // Media datalist for quick hints without blocking custom values
    const mediaDatalist = document.createElement("datalist");
    mediaDatalist.id = "rs7-media-presets";
    for (const preset of MEDIA_SUGGESTIONS) {
      const opt = document.createElement("option");
      opt.value = preset;
      mediaDatalist.appendChild(opt);
    }
    card.appendChild(mediaDatalist);

    const workspace = el("div", "buttons-workspace");

    // Left column: interactive mouse SVG diagram inspired by MouseCtrl + img_mouse.png
    const diagramBox = el("div", "mouse-diagram-box");
    diagramBox.appendChild(this.createInteractiveMouseSvg(state));
    const selectedSlot = this.draft.slots.find((s) => s.physical_id === this.selectedSlotId);
    const selectedMeta = PHYSICAL_SLOT_META[this.selectedSlotId];
    if (selectedSlot && selectedMeta) {
      diagramBox.appendChild(
        el(
          "p",
          "muted-note",
          `Selecionado: ${selectedMeta.title} (${selectedMeta.hint}) -> ${selectedSlot.action_kind}${selectedSlot.action_value ? ` (${selectedSlot.action_value})` : ""}`,
        ),
      );
    }
    workspace.appendChild(diagramBox);

    // Right column: 8 slot rows
    const grid = el("div", "buttons-grid");
    for (const slot of this.draft.slots) {
      const meta = PHYSICAL_SLOT_META[slot.physical_id] ?? {
        title: `Botao ${slot.physical_id}`,
        hint: "Slot fisico",
        pinX: 0,
        pinY: 0,
        anchorX: 0,
        anchorY: 0,
      };
      const isActiveRow = slot.physical_id === this.selectedSlotId;
      const row = el(
        "div",
        isActiveRow ? "button-slot-row button-slot-row-active" : "button-slot-row",
      );
      row.addEventListener("click", () => {
        if (this.selectedSlotId !== slot.physical_id) {
          this.selectedSlotId = slot.physical_id;
          this.render(state);
        }
      });

      const identity = el("div", "slot-identity");
      identity.appendChild(el("span", "slot-num-badge", String(slot.physical_id)));
      const nameStack = el("div", "slot-name-stack");
      nameStack.appendChild(el("span", "slot-title", meta.title));
      nameStack.appendChild(el("span", "slot-hint", meta.hint));
      identity.appendChild(nameStack);
      row.appendChild(identity);

      const actionSelect = document.createElement("select");
      actionSelect.className = "input-select";
      for (const optDef of BUTTON_ACTION_OPTIONS) {
        const opt = document.createElement("option");
        opt.value = optDef.value;
        opt.textContent =
          isReal24g && optDef.value === "MacroRef"
            ? `${optDef.label} [Unimplemented em 2.4G]`
            : optDef.label;
        actionSelect.appendChild(opt);
      }
      actionSelect.value = slot.action_kind;
      actionSelect.addEventListener("change", () => {
        this.selectedSlotId = slot.physical_id;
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
        emptyOpt.textContent = "-- Selecione uma Macro --";
        macroSel.appendChild(emptyOpt);
        for (const m of state.profile.macros) {
          const opt = document.createElement("option");
          opt.value = m.id;
          opt.textContent = `${m.name} (${m.id})`;
          macroSel.appendChild(opt);
        }
        macroSel.value = slot.action_value ?? "";
        macroSel.addEventListener("change", () => {
          this.selectedSlotId = slot.physical_id;
          slot.action_value = macroSel.value || null;
          this.markDirty();
        });
        row.appendChild(macroSel);
      } else if (slot.action_kind === "KeyCombo" || slot.action_kind === "Media") {
        const valInput = document.createElement("input");
        valInput.type = "text";
        valInput.className = "input-text";
        if (slot.action_kind === "Media") {
          valInput.setAttribute("list", "rs7-media-presets");
        }
        valInput.placeholder =
          slot.action_kind === "KeyCombo" ? "Ex.: Ctrl+C ou Alt+Tab" : "Ex.: PlayPause";
        valInput.value = slot.action_value ?? "";
        valInput.addEventListener("input", () => {
          this.selectedSlotId = slot.physical_id;
          slot.action_value = valInput.value;
          this.markDirty();
        });
        row.appendChild(valInput);
      } else if (slot.action_kind === "PrimaryClick") {
        row.appendChild(el("span", "badge badge-proven", "Clique Principal"));
      } else {
        row.appendChild(el("span", "muted-note", "Acao direta (sem parametro)"));
      }

      grid.appendChild(row);
    }
    workspace.appendChild(grid);
    card.appendChild(workspace);

    const validationErrors = validateButtonMapping(this.draft, macroIds);
    if (this.applyErrorMessage) {
      renderAlertBanner(this.alertEl, "error", this.applyErrorMessage);
    } else if (validationErrors.length > 0) {
      renderAlertBanner(this.alertEl, "error", validationErrors.join(" "));
    } else if (!supported) {
      renderAlertBanner(
        this.alertEl,
        "warning",
        "Transporte ativo nao suporta gravacao de mapeamento de botoes (Unimplemented).",
      );
    } else if (
      isReal24g &&
      this.draft.slots.some((s) => s.action_kind === "MacroRef")
    ) {
      renderAlertBanner(
        this.alertEl,
        "warning",
        "No receptor 2.4 GHz (A8A5:2255), acoes diretas, DPI, KeyCombo e Media usam o protocolo real 0x08/0x09; MacroRef em botao ainda retorna Unimplemented.",
      );
    } else {
      renderAlertBanner(this.alertEl, "info", "");
    }
    card.appendChild(this.alertEl);

    const actionBar = el("div", "action-bar-sticky");
    actionBar.appendChild(
      el(
        "span",
        "muted-note",
        isReal24g
          ? "Protocolo real 2.4 GHz (0x08 leitura / 0x09 escrita) ativo para os 8 botoes."
          : "As alteracoes permanecem locais ate voce clicar em Aplicar.",
      ),
    );

    const actions = el("div", "actions-row");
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
    actions.appendChild(revertBtn);

    const applyBtn = el(
      "button",
      "btn btn-primary",
      this.isApplying ? "Aplicando..." : "Aplicar",
    );
    applyBtn.type = "button";
    applyBtn.disabled = validationErrors.length > 0 || this.isApplying;
    applyBtn.addEventListener("click", async () => {
      if (!this.draft) {
        return;
      }
      this.isApplying = true;
      this.applyErrorMessage = null;
      this.render(state);
      try {
        const res = await rs7Ipc.applyButtonMappings(this.draft);
        if (!res.ok) {
          const msg = res.error?.message ?? "Falha ao aplicar mapeamento de botoes.";
          this.applyErrorMessage = msg;
          this.callbacks.onStatusMessage("error", msg);
          return;
        }
        this.pending.markApplied();
        this.callbacks.onPendingChange(false);
        this.callbacks.onStatusMessage(
          "info",
          `Mapeamento de botoes aplicado (${res.data?.execution_origin ?? "Simulated"}).`,
        );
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
    });
    actions.appendChild(applyBtn);

    actionBar.appendChild(actions);
    card.appendChild(actionBar);

    this.root.appendChild(card);
  }

  private createInteractiveMouseSvg(state: AppSessionStateDto): SVGSVGElement {
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 300 320");
    svg.setAttribute("class", "mouse-diagram-svg");
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", "Diagrama interativo dos oito botoes do Mouse RS7");

    // Mouse silhouette (inspired by Skin/device/img_mouse.png)
    const shell = document.createElementNS(SVG_NS, "path");
    shell.setAttribute(
      "d",
      "M150 44 C106 44 92 78 92 132 L88 228 C88 274 114 296 150 296 C186 296 212 274 212 228 L208 132 C208 78 194 44 150 44 Z",
    );
    shell.setAttribute("fill", "#e8edf3");
    shell.setAttribute("stroke", "#88a9bc");
    shell.setAttribute("stroke-width", "2.5");
    svg.appendChild(shell);

    // Button splits & scroll wheel
    const splits = document.createElementNS(SVG_NS, "path");
    splits.setAttribute("d", "M94 126 L206 126 M150 44 L150 126");
    splits.setAttribute("stroke", "#94a3b8");
    splits.setAttribute("stroke-width", "1.8");
    splits.setAttribute("fill", "none");
    svg.appendChild(splits);

    const wheel = document.createElementNS(SVG_NS, "rect");
    wheel.setAttribute("x", "141");
    wheel.setAttribute("y", "72");
    wheel.setAttribute("width", "18");
    wheel.setAttribute("height", "36");
    wheel.setAttribute("rx", "6");
    wheel.setAttribute("fill", "#212d3a");
    wheel.setAttribute("stroke", "#3d556d");
    wheel.setAttribute("stroke-width", "1.5");
    svg.appendChild(wheel);

    // Side thumb buttons silhouette (slots 4 and 5)
    const sideFront = document.createElementNS(SVG_NS, "rect");
    sideFront.setAttribute("x", "85");
    sideFront.setAttribute("y", "148");
    sideFront.setAttribute("width", "7");
    sideFront.setAttribute("height", "28");
    sideFront.setAttribute("rx", "3");
    sideFront.setAttribute("fill", "#3d556d");
    svg.appendChild(sideFront);

    const sideBack = document.createElementNS(SVG_NS, "rect");
    sideBack.setAttribute("x", "85");
    sideBack.setAttribute("y", "190");
    sideBack.setAttribute("width", "7");
    sideBack.setAttribute("height", "28");
    sideBack.setAttribute("rx", "3");
    sideBack.setAttribute("fill", "#3d556d");
    svg.appendChild(sideBack);

    // Top DPI button silhouette (slot 6)
    const dpiBtn = document.createElementNS(SVG_NS, "rect");
    dpiBtn.setAttribute("x", "144");
    dpiBtn.setAttribute("y", "130");
    dpiBtn.setAttribute("width", "12");
    dpiBtn.setAttribute("height", "16");
    dpiBtn.setAttribute("rx", "4");
    dpiBtn.setAttribute("fill", "#3c82b8");
    svg.appendChild(dpiBtn);

    // Callout lines & numbered pins 1..8
    for (let id = 1; id <= 8; id += 1) {
      const m = PHYSICAL_SLOT_META[id];
      if (!m) {
        continue;
      }
      const isSelected = this.selectedSlotId === id;

      const line = document.createElementNS(SVG_NS, "line");
      line.setAttribute("x1", String(m.pinX));
      line.setAttribute("y1", String(m.pinY));
      line.setAttribute("x2", String(m.anchorX));
      line.setAttribute("y2", String(m.anchorY));
      line.setAttribute("stroke", isSelected ? "#5ca4d6" : "#64748b");
      line.setAttribute("stroke-width", isSelected ? "2" : "1.2");
      svg.appendChild(line);

      const dot = document.createElementNS(SVG_NS, "circle");
      dot.setAttribute("cx", String(m.anchorX));
      dot.setAttribute("cy", String(m.anchorY));
      dot.setAttribute("r", "3");
      dot.setAttribute("fill", isSelected ? "#5ca4d6" : "#475569");
      svg.appendChild(dot);

      const g = document.createElementNS(SVG_NS, "g");
      g.setAttribute(
        "class",
        isSelected ? "mouse-pin mouse-pin-active" : "mouse-pin",
      );
      g.addEventListener("click", () => {
        this.selectedSlotId = id;
        this.render(state);
      });

      const circle = document.createElementNS(SVG_NS, "circle");
      circle.setAttribute("cx", String(m.pinX));
      circle.setAttribute("cy", String(m.pinY));
      circle.setAttribute("r", "14");
      circle.setAttribute("class", "mouse-pin-circle");
      g.appendChild(circle);

      const text = document.createElementNS(SVG_NS, "text");
      text.setAttribute("x", String(m.pinX));
      text.setAttribute("y", String(m.pinY));
      text.setAttribute("class", "mouse-pin-label");
      text.textContent = String(id);
      g.appendChild(text);

      svg.appendChild(g);
    }

    return svg;
  }

  private markDirty(): void {
    this.applyErrorMessage = null;
    this.pending.markDirty();
    this.callbacks.onPendingChange(true);
    void rs7Ipc.setPendingChanges(true);
  }
}
