import type {
  ButtonMappingDto,
  DpiConfigurationDto,
  ExecutionOriginDto,
  MacroDefinitionDto,
  PerformanceSettingsDto,
  PollingRateHz,
} from "./contracts.ts";

export const MIN_DPI = 50;
export const MAX_DPI = 26_000;
export const DPI_STEP = 50;
export const MAX_DPI_STAGES = 6;
export const MAX_DEBOUNCE_MS = 20;
export const PHYSICAL_BUTTON_COUNT = 8;
export const MAX_MACROS = 32;
export const MAX_MACRO_NAME_LEN = 64;
export const ALLOWED_POLLING_RATES: readonly PollingRateHz[] = [
  125, 250, 500, 1000, 2000, 4000, 8000,
];

const HEX_COLOR_RE = /^#[0-9a-fA-F]{6}$/;

export function validateDpiConfiguration(cfg: DpiConfigurationDto): string[] {
  const errors: string[] = [];
  if (cfg.stages.length === 0 || cfg.stages.length > MAX_DPI_STAGES) {
    errors.push(`Quantidade de estagios DPI deve estar entre 1 e ${MAX_DPI_STAGES}.`);
  }
  const seen = new Set<number>();
  let anyEnabled = false;
  for (const stage of cfg.stages) {
    if (stage.index < 1 || stage.index > MAX_DPI_STAGES) {
      errors.push(`Indice de estagio invalido: ${stage.index}.`);
    }
    if (seen.has(stage.index)) {
      errors.push(`Estagio DPI duplicado: ${stage.index}.`);
    }
    seen.add(stage.index);
    if (
      !Number.isInteger(stage.dpi) ||
      stage.dpi < MIN_DPI ||
      stage.dpi > MAX_DPI ||
      stage.dpi % DPI_STEP !== 0
    ) {
      errors.push(
        `Estagio ${stage.index}: DPI ${stage.dpi} fora da faixa (${MIN_DPI}..${MAX_DPI}, passo ${DPI_STEP}).`,
      );
    }
    if (!HEX_COLOR_RE.test(stage.color_hex)) {
      errors.push(`Estagio ${stage.index}: cor RGB '${stage.color_hex}' invalida (use #RRGGBB).`);
    }
    if (stage.enabled) {
      anyEnabled = true;
    }
  }
  if (!anyEnabled) {
    errors.push("Pelo menos um estagio DPI deve permanecer habilitado.");
  }
  if (cfg.active_stage_index < 0 || cfg.active_stage_index >= cfg.stages.length) {
    errors.push("Indice do estagio ativo fora dos limites.");
  }
  return errors;
}

export function validatePerformanceSettings(perf: PerformanceSettingsDto): string[] {
  const errors: string[] = [];
  if (!ALLOWED_POLLING_RATES.includes(perf.polling_rate_hz)) {
    errors.push(`Polling rate nao suportado: ${perf.polling_rate_hz} Hz.`);
  }
  if (
    !Number.isInteger(perf.debounce_ms) ||
    perf.debounce_ms < 0 ||
    perf.debounce_ms > MAX_DEBOUNCE_MS
  ) {
    errors.push(`Debounce deve estar entre 0 e ${MAX_DEBOUNCE_MS} ms.`);
  }
  if (
    perf.lod !== "Low" &&
    perf.lod !== "Medium" &&
    perf.lod !== "High" &&
    !/^Unknown\(\d+\)$/.test(perf.lod)
  ) {
    errors.push(`Valor de LOD invalido: ${perf.lod}.`);
  }
  return errors;
}

export function validateButtonMapping(
  mapping: ButtonMappingDto,
  availableMacroIds: ReadonlySet<string>,
): string[] {
  const errors: string[] = [];
  if (mapping.slots.length !== PHYSICAL_BUTTON_COUNT) {
    errors.push(`Mapeamento deve conter exatamente ${PHYSICAL_BUTTON_COUNT} botoes.`);
  }
  const seen = new Set<number>();
  let primaryCount = 0;

  for (const slot of mapping.slots) {
    if (slot.physical_id < 1 || slot.physical_id > PHYSICAL_BUTTON_COUNT) {
      errors.push(`Botao fisico invalido: ${slot.physical_id}.`);
    }
    if (seen.has(slot.physical_id)) {
      errors.push(`Botao fisico duplicado: ${slot.physical_id}.`);
    }
    seen.add(slot.physical_id);

    if (slot.action_kind === "PrimaryClick") {
      primaryCount += 1;
    }
    if (slot.action_kind === "KeyCombo" && (!slot.action_value || !slot.action_value.trim())) {
      errors.push(`Botao ${slot.physical_id}: informe teclas para KeyCombo.`);
    }
    if (slot.action_kind === "Media" && (!slot.action_value || !slot.action_value.trim())) {
      errors.push(`Botao ${slot.physical_id}: informe comando para Media.`);
    }
    if (slot.action_kind === "MacroRef") {
      const target = slot.action_value?.trim() ?? "";
      if (!target) {
        errors.push(`Botao ${slot.physical_id}: selecione uma macro.`);
      } else if (!availableMacroIds.has(target)) {
        errors.push(`Botao ${slot.physical_id}: macro '${target}' nao encontrada.`);
      }
    }
  }

  if (primaryCount === 0) {
    errors.push(
      "Protecao do clique principal (PrimaryButtonProtected): ao menos um botao deve permanecer como PrimaryClick.",
    );
  }
  return errors;
}

export function canCreateMacro(existingCount: number): {
  allowed: boolean;
  reason: string | null;
} {
  if (existingCount >= MAX_MACROS) {
    return {
      allowed: false,
      reason: `Limite maximo de ${MAX_MACROS} macros atingido (MacroLimitExceeded).`,
    };
  }
  return { allowed: true, reason: null };
}

export function validateMacroDefinition(macro: MacroDefinitionDto): string[] {
  const errors: string[] = [];
  if (!macro.id.trim()) {
    errors.push("Identificador da macro nao pode ser vazio.");
  }
  const nameLen = macro.name.trim().length;
  if (nameLen === 0 || nameLen > MAX_MACRO_NAME_LEN) {
    errors.push(`Nome da macro deve ter entre 1 e ${MAX_MACRO_NAME_LEN} caracteres.`);
  }
  if (macro.events.length === 0) {
    errors.push("A macro deve conter pelo menos um evento.");
  }
  for (let i = 0; i < macro.events.length; i += 1) {
    const ev = macro.events[i];
    if (!ev.code.trim()) {
      errors.push(`Evento #${i + 1}: codigo de tecla/botao obrigatorio.`);
    }
    if (!Number.isInteger(ev.delay_ms) || ev.delay_ms < 0) {
      errors.push(`Evento #${i + 1}: atraso em ms deve ser >= 0.`);
    }
  }
  if (
    macro.repeat_mode !== "Once" &&
    macro.repeat_mode !== "WhileHeld" &&
    macro.repeat_mode !== "Toggle" &&
    !/^Count\([1-9]\d*\)$/.test(macro.repeat_mode)
  ) {
    errors.push(`Modo de repeticao invalido: ${macro.repeat_mode}.`);
  }
  return errors;
}

export function formatExecutionOriginBadge(origin: ExecutionOriginDto): string {
  return origin === "RealHardware" ? "Hardware Real" : "Simulado";
}

export class PendingChangesTracker {
  private pending = false;

  public markDirty(): boolean {
    this.pending = true;
    return this.pending;
  }

  public markApplied(): boolean {
    this.pending = false;
    return this.pending;
  }

  public isPending(): boolean {
    return this.pending;
  }
}
