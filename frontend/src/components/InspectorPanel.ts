import {
  type PacketInspectionEntryDto,
  formatConnectionModeLabel,
} from "../services/contracts.ts";
import { rs7Ipc } from "../services/ipc.ts";
import { formatExecutionOriginBadge } from "../services/validation.ts";
import { el } from "./uiHelpers.ts";

export class InspectorPanel {
  public readonly root: HTMLElement;
  private entries: PacketInspectionEntryDto[] = [];
  private directionFilter: "All" | "Outbound" | "Inbound" = "All";
  private checksumFilter: "All" | "Valid" | "Invalid" | "NotApplicable" = "All";
  private originFilter: "All" | "RealHardware" | "Simulated" = "All";

  constructor() {
    this.root = el("section", "panel-stack");
  }

  public setEntries(entries: PacketInspectionEntryDto[]): void {
    this.entries = entries;
  }

  public appendEntry(entry: PacketInspectionEntryDto): void {
    this.entries.push(entry);
    if (this.entries.length > 500) {
      this.entries.shift();
    }
  }

  public async refreshFromBackend(): Promise<void> {
    const res = await rs7Ipc.getPacketLog(500);
    if (res.ok && res.data) {
      this.entries = res.data;
    }
  }

  public render(): void {
    this.root.replaceChildren();
    const card = el("div", "card");
    const header = el("div", "card-header-row");
    const titleStack = el("div", "card-title-stack");
    titleStack.appendChild(el("h2", "card-title", "Inspetor de Comunicacao HID"));
    titleStack.appendChild(
      el(
        "p",
        "muted-note",
        "Registro em tempo real de pacotes enviados e recebidos, origem de execucao e validacao de checksum.",
      ),
    );
    header.appendChild(titleStack);

    const actions = el("div", "actions-row");
    const refreshBtn = el("button", "btn btn-secondary", "Atualizar");
    refreshBtn.type = "button";
    refreshBtn.addEventListener("click", async () => {
      await this.refreshFromBackend();
      this.render();
    });
    actions.appendChild(refreshBtn);

    const clearBtn = el("button", "btn btn-secondary", "Limpar Log");
    clearBtn.type = "button";
    clearBtn.addEventListener("click", async () => {
      await rs7Ipc.clearPacketLog();
      this.entries = [];
      this.render();
    });
    actions.appendChild(clearBtn);
    header.appendChild(actions);
    card.appendChild(header);

    const filtered = this.entries.filter((entry) => {
      if (this.directionFilter !== "All" && entry.direction !== this.directionFilter) {
        return false;
      }
      if (this.originFilter !== "All" && entry.execution_mode !== this.originFilter) {
        return false;
      }
      if (this.checksumFilter !== "All") {
        const statusKind =
          typeof entry.checksum_status === "string"
            ? entry.checksum_status
            : "Invalid";
        if (statusKind !== this.checksumFilter) {
          return false;
        }
      }
      return true;
    });

    // Summary counters
    const invalidCount = this.entries.filter(
      (e) => typeof e.checksum_status !== "string",
    ).length;
    const realCount = this.entries.filter(
      (e) => e.execution_mode === "RealHardware",
    ).length;

    const statsGrid = el("div", "kv-grid");
    const statItems: [string, string][] = [
      ["Total Registrado", `${this.entries.length} pacotes`],
      ["Exibidos (Filtro)", `${filtered.length} pacotes`],
      ["Hardware Real", `${realCount} pacotes`],
      ["Checksum Invalido", `${invalidCount} pacotes`],
    ];
    for (const [k, v] of statItems) {
      const box = el("div", "kv-item");
      box.appendChild(el("span", "kv-label", k));
      box.appendChild(el("strong", "kv-value", v));
      statsGrid.appendChild(box);
    }
    card.appendChild(statsGrid);

    // Labeled filter controls
    const filterRow = el("div", "controls-row");
    filterRow.appendChild(
      this.makeLabeledSelect(
        "Direcao",
        ["All", "Outbound", "Inbound"],
        this.directionFilter,
        (val) => {
          this.directionFilter = val as typeof this.directionFilter;
          this.render();
        },
      ),
    );
    filterRow.appendChild(
      this.makeLabeledSelect(
        "Checksum",
        ["All", "Valid", "Invalid", "NotApplicable"],
        this.checksumFilter,
        (val) => {
          this.checksumFilter = val as typeof this.checksumFilter;
          this.render();
        },
      ),
    );
    filterRow.appendChild(
      this.makeLabeledSelect(
        "Origem",
        ["All", "RealHardware", "Simulated"],
        this.originFilter,
        (val) => {
          this.originFilter = val as typeof this.originFilter;
          this.render();
        },
      ),
    );
    card.appendChild(filterRow);

    const scrollBox = el("div", "inspector-scroll");
    const table = document.createElement("table");
    table.className = "inspector-table";
    const thead = document.createElement("thead");
    const hr = document.createElement("tr");
    for (const h of ["Seq", "Dir", "Modo", "Origem", "Comando", "Checksum", "Hex", "Resumo"]) {
      const th = document.createElement("th");
      th.textContent = h;
      hr.appendChild(th);
    }
    thead.appendChild(hr);
    table.appendChild(thead);

    const tbody = document.createElement("tbody");
    for (const entry of [...filtered].reverse()) {
      const tr = document.createElement("tr");
      const isInvalid = typeof entry.checksum_status !== "string";
      if (isInvalid) {
        tr.className = "packet-invalid";
      }

      const checksumText =
        typeof entry.checksum_status === "string"
          ? entry.checksum_status
          : `Invalid (exp=${entry.checksum_status.Invalid.expected}, act=${entry.checksum_status.Invalid.actual})`;

      const cells = [
        String(entry.seq_id),
        entry.direction,
        formatConnectionModeLabel(entry.transport),
        formatExecutionOriginBadge(entry.execution_mode),
        entry.command_code ?? "-",
        checksumText,
        entry.raw_bytes_hex || "(vazio)",
        entry.summary,
      ];
      cells.forEach((txt, i) => {
        const td = document.createElement("td");
        if (i === 6) {
          td.className = "mono-hex";
        }
        td.textContent = txt;
        tr.appendChild(td);
      });
      tbody.appendChild(tr);
    }
    table.appendChild(tbody);
    scrollBox.appendChild(table);
    card.appendChild(scrollBox);

    this.root.appendChild(card);
  }

  private makeLabeledSelect(
    labelText: string,
    options: string[],
    current: string,
    onChange: (value: string) => void,
  ): HTMLElement {
    const wrap = el("label", "field-col");
    wrap.appendChild(el("span", "field-label", labelText));
    const sel = document.createElement("select");
    sel.className = "input-select";
    for (const optVal of options) {
      const opt = document.createElement("option");
      opt.value = optVal;
      opt.textContent = optVal;
      sel.appendChild(opt);
    }
    sel.value = current;
    sel.addEventListener("change", () => onChange(sel.value));
    wrap.appendChild(sel);
    return wrap;
  }
}
