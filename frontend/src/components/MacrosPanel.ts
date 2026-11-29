import {
  type AppSessionStateDto,
  type MacroDefinitionDto,
  type MacroEventKindDto,
  isFeatureSupported,
} from "../services/contracts.ts";
import { rs7Ipc } from "../services/ipc.ts";
import {
  MAX_MACROS,
  canCreateMacro,
  validateMacroDefinition,
} from "../services/validation.ts";
import { createSupportBadge, el, renderAlertBanner } from "./uiHelpers.ts";

export interface MacrosPanelCallbacks {
  onStateChanged: () => Promise<void>;
  onStatusMessage: (severity: "info" | "warning" | "error", msg: string) => void;
}

const REPEAT_SUGGESTIONS = ["Once", "WhileHeld", "Toggle", "Count(3)"] as const;

export class MacrosPanel {
  public readonly root: HTMLElement;
  private editorMacro: MacroDefinitionDto;
  private alertEl: HTMLElement;

  constructor(private readonly callbacks: MacrosPanelCallbacks) {
    this.root = el("section", "panel-stack");
    this.alertEl = el("div", "alert-banner hidden");
    this.editorMacro = this.emptyDraft(1);
  }

  private emptyDraft(seq: number): MacroDefinitionDto {
    return {
      id: `macro-${seq}`,
      name: `Macro ${seq}`,
      repeat_mode: "Once",
      events: [
        {
          kind: "KeyDown",
          code: "KeyE",
          delay_ms: 25,
        },
        {
          kind: "KeyUp",
          code: "KeyE",
          delay_ms: 10,
        },
      ],
    };
  }

  public render(state: AppSessionStateDto): void {
    this.root.replaceChildren();
    const macros = state.profile?.macros ?? [];
    const caps = state.session.descriptor?.capabilities;
    const storageCap = caps?.macro_storage ?? "Unimplemented";
    const execCap = caps?.macro_execution ?? "Unimplemented";

    const card = el("div", "card");
    const header = el("div", "card-header-row");
    const titleStack = el("div", "card-title-stack");
    titleStack.appendChild(
      el("h2", "card-title", `Gerenciador de Macros (${macros.length} / ${MAX_MACROS})`),
    );
    titleStack.appendChild(
      el(
        "p",
        "muted-note",
        "Crie, edite e organize sequencias de teclas e cliques com atraso em milissegundos (limite de 32 macros).",
      ),
    );
    header.appendChild(titleStack);

    const badges = el("div", "badge-group");
    badges.appendChild(createSupportBadge(storageCap));
    badges.appendChild(createSupportBadge(execCap));
    header.appendChild(badges);
    card.appendChild(header);

    const split = el("div", "macros-layout");

    // Left column: stored macros
    const listCol = el("div", "macro-list-col");
    const capacity = canCreateMacro(macros.length);
    const newBtn = el("button", "btn btn-secondary", "Nova Macro");
    newBtn.type = "button";
    newBtn.disabled = !capacity.allowed;
    newBtn.addEventListener("click", () => {
      if (!capacity.allowed && capacity.reason) {
        renderAlertBanner(this.alertEl, "error", capacity.reason);
        return;
      }
      this.editorMacro = this.emptyDraft(macros.length + 1);
      this.render(state);
    });
    listCol.appendChild(newBtn);

    if (!capacity.allowed && capacity.reason) {
      listCol.appendChild(el("p", "error-inline", capacity.reason));
    }

    const listScroll = el("div", "macro-list-scroll");
    if (macros.length === 0) {
      listScroll.appendChild(
        el("p", "muted-note", "Nenhuma macro salva ainda. Use o editor ao lado para criar."),
      );
    }

    for (const m of macros) {
      const isSelected = m.id === this.editorMacro.id;
      const item = el(
        "div",
        isSelected ? "macro-item macro-item-selected" : "macro-item",
      );
      const info = el("div", "macro-item-info");
      info.appendChild(el("strong", "", m.name));
      info.appendChild(
        el("span", "muted-note", `${m.id} | ${m.repeat_mode} | ${m.events.length} eventos`),
      );
      item.appendChild(info);

      const itemBtns = el("div", "macro-item-actions");
      const editBtn = el("button", "btn btn-small btn-secondary", "Editar");
      editBtn.type = "button";
      editBtn.addEventListener("click", () => {
        this.editorMacro = structuredClone(m);
        this.render(state);
      });
      itemBtns.appendChild(editBtn);

      const runBtn = el("button", "btn btn-small btn-primary", "Executar");
      runBtn.type = "button";
      runBtn.disabled = !isFeatureSupported(execCap);
      runBtn.addEventListener("click", async () => {
        const res = await rs7Ipc.executeMacro(m.id);
        if (!res.ok && res.error) {
          this.callbacks.onStatusMessage("error", res.error.message);
        } else {
          this.callbacks.onStatusMessage(
            "info",
            `Macro '${m.name}' executada (${res.data?.execution_origin ?? "Simulated"}).`,
          );
        }
        await this.callbacks.onStateChanged();
      });
      itemBtns.appendChild(runBtn);

      const delBtn = el("button", "btn btn-small btn-danger", "Excluir");
      delBtn.type = "button";
      delBtn.addEventListener("click", async () => {
        const res = await rs7Ipc.deleteMacro(m.id);
        if (!res.ok && res.error) {
          renderAlertBanner(this.alertEl, "error", res.error.message);
          this.callbacks.onStatusMessage("error", res.error.message);
        } else {
          this.callbacks.onStatusMessage("info", `Macro '${m.name}' removida.`);
        }
        await this.callbacks.onStateChanged();
      });
      itemBtns.appendChild(delBtn);

      item.appendChild(itemBtns);
      listScroll.appendChild(item);
    }
    listCol.appendChild(listScroll);
    split.appendChild(listCol);

    // Right column: macro editor
    const editorCol = el("div", "macro-editor-col");
    editorCol.appendChild(el("h3", "card-subtitle", "Editor da Macro"));

    const repeatDatalist = document.createElement("datalist");
    repeatDatalist.id = "rs7-repeat-presets";
    for (const r of REPEAT_SUGGESTIONS) {
      const opt = document.createElement("option");
      opt.value = r;
      repeatDatalist.appendChild(opt);
    }
    editorCol.appendChild(repeatDatalist);

    const metaGrid = el("div", "form-grid");
    const idWrap = el("label", "field-col");
    idWrap.appendChild(el("span", "field-label", "Identificador (ID)"));
    const idInput = document.createElement("input");
    idInput.type = "text";
    idInput.className = "input-text";
    idInput.value = this.editorMacro.id;
    idInput.addEventListener("input", () => {
      this.editorMacro.id = idInput.value;
    });
    idWrap.appendChild(idInput);
    metaGrid.appendChild(idWrap);

    const nameWrap = el("label", "field-col");
    nameWrap.appendChild(el("span", "field-label", "Nome da Macro"));
    const nameInput = document.createElement("input");
    nameInput.type = "text";
    nameInput.className = "input-text";
    nameInput.value = this.editorMacro.name;
    nameInput.addEventListener("input", () => {
      this.editorMacro.name = nameInput.value;
    });
    nameWrap.appendChild(nameInput);
    metaGrid.appendChild(nameWrap);

    const repeatWrap = el("label", "field-col");
    repeatWrap.appendChild(el("span", "field-label", "Modo de Repeticao"));
    const repeatInput = document.createElement("input");
    repeatInput.type = "text";
    repeatInput.className = "input-text";
    repeatInput.setAttribute("list", "rs7-repeat-presets");
    repeatInput.value = this.editorMacro.repeat_mode;
    repeatInput.placeholder = "Once | WhileHeld | Toggle | Count(3)";
    repeatInput.addEventListener("input", () => {
      this.editorMacro.repeat_mode = repeatInput.value;
    });
    repeatWrap.appendChild(repeatInput);
    metaGrid.appendChild(repeatWrap);
    editorCol.appendChild(metaGrid);

    editorCol.appendChild(el("span", "field-label", "Sequencia de Eventos"));
    const eventsBox = el("div", "events-list");
    this.editorMacro.events.forEach((ev, idx) => {
      const evRow = el("div", "event-row");
      evRow.appendChild(el("span", "event-index", `#${idx + 1}`));

      const kindSel = document.createElement("select");
      kindSel.className = "input-select";
      const kinds: MacroEventKindDto[] = ["KeyDown", "KeyUp", "MouseDown", "MouseUp"];
      for (const k of kinds) {
        const opt = document.createElement("option");
        opt.value = k;
        opt.textContent = k;
        kindSel.appendChild(opt);
      }
      kindSel.value = ev.kind;
      kindSel.addEventListener("change", () => {
        ev.kind = kindSel.value as MacroEventKindDto;
      });
      evRow.appendChild(kindSel);

      const codeInput = document.createElement("input");
      codeInput.type = "text";
      codeInput.className = "input-text";
      codeInput.placeholder = "Ex.: KeyE, Space, Left";
      codeInput.value = ev.code;
      codeInput.addEventListener("input", () => {
        ev.code = codeInput.value;
      });
      evRow.appendChild(codeInput);

      const delayInput = document.createElement("input");
      delayInput.type = "number";
      delayInput.min = "0";
      delayInput.className = "input-number";
      delayInput.value = String(ev.delay_ms);
      delayInput.addEventListener("input", () => {
        ev.delay_ms = Number(delayInput.value);
      });
      evRow.appendChild(delayInput);
      evRow.appendChild(el("span", "muted-note", "ms"));

      const rmBtn = el("button", "btn btn-small btn-secondary", "Remover");
      rmBtn.type = "button";
      rmBtn.addEventListener("click", () => {
        this.editorMacro.events.splice(idx, 1);
        this.render(state);
      });
      evRow.appendChild(rmBtn);
      eventsBox.appendChild(evRow);
    });
    editorCol.appendChild(eventsBox);

    const editorActions = el("div", "actions-row");
    const addEvBtn = el("button", "btn btn-secondary", "Adicionar Evento");
    addEvBtn.type = "button";
    addEvBtn.addEventListener("click", () => {
      this.editorMacro.events.push({ kind: "KeyDown", code: "Space", delay_ms: 15 });
      this.render(state);
    });
    editorActions.appendChild(addEvBtn);

    const saveBtn = el("button", "btn btn-primary", "Salvar Macro");
    saveBtn.type = "button";
    saveBtn.addEventListener("click", async () => {
      const errors = validateMacroDefinition(this.editorMacro);
      if (errors.length > 0) {
        renderAlertBanner(this.alertEl, "error", errors.join(" "));
        return;
      }
      const isExisting = macros.some((m) => m.id === this.editorMacro.id);
      if (!isExisting) {
        const capCheck = canCreateMacro(macros.length);
        if (!capCheck.allowed && capCheck.reason) {
          renderAlertBanner(this.alertEl, "error", capCheck.reason);
          return;
        }
      }
      const res = await rs7Ipc.saveMacro(this.editorMacro);
      if (!res.ok && res.error) {
        renderAlertBanner(this.alertEl, "error", res.error.message);
        this.callbacks.onStatusMessage("error", res.error.message);
        return;
      }
      renderAlertBanner(this.alertEl, "info", "Macro salva no perfil com sucesso.");
      this.callbacks.onStatusMessage("info", `Macro '${this.editorMacro.name}' salva.`);
      await this.callbacks.onStateChanged();
    });
    editorActions.appendChild(saveBtn);
    editorCol.appendChild(editorActions);
    split.appendChild(editorCol);

    card.appendChild(split);
    card.appendChild(this.alertEl);
    this.root.appendChild(card);
  }
}
