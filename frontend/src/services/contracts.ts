export type SupportLevel = "Proven" | "Simulated" | "Unimplemented";

export type ConnectionMode = "UsbWired" | "Wireless24Ghz" | "BluetoothLe";

export type ApiErrorCode =
  | "UNIMPLEMENTED_IN_MODE"
  | "CHECKSUM_MISMATCH"
  | "COMMUNICATION_TIMEOUT"
  | "PERMISSION_DENIED"
  | "VALIDATION_ERROR"
  | "NOT_CONNECTED"
  | "IO_FAILURE";

export interface ApiErrorDto {
  code: ApiErrorCode;
  message: string;
  recoverable: boolean;
  preserved_local_state: boolean;
}

export interface ApiResponse<T> {
  ok: boolean;
  data: T | null;
  error: ApiErrorDto | null;
}

export interface TransportCapabilitiesDto {
  battery_telemetry: SupportLevel;
  read_device_config: SupportLevel;
  dpi_stages: SupportLevel;
  polling_rate: SupportLevel;
  sensor_settings: SupportLevel;
  debounce: SupportLevel;
  button_mapping: SupportLevel;
  macro_storage: SupportLevel;
  macro_execution: SupportLevel;
  factory_reset: SupportLevel;
}

export interface DeviceDescriptorDto {
  device_id: string;
  mode: ConnectionMode;
  vendor_id: number;
  product_id: number;
  product_name: string;
  firmware_version: string | null;
  capabilities: TransportCapabilitiesDto;
}

export type BatteryReadStatusDto =
  | "WaitingInitialReading"
  | "Valid"
  | "Unavailable"
  | "Unsupported";

export interface BatteryStateDto {
  status: BatteryReadStatusDto;
  percentage: number | null;
  is_charging: boolean | null;
  raw_percentage: number | null;
  updated_at_ms: number | null;
}

export type DeviceConnectionStateDto =
  | "Disconnected"
  | "Connecting"
  | "ConnectedControllable"
  | "ConnectedReadOnly"
  | { ErrorPreservingConfig: { reason: string } };

export interface DeviceSessionSnapshotDto {
  descriptor: DeviceDescriptorDto | null;
  connection_state: DeviceConnectionStateDto;
  last_error: string | null;
}

export type SyncStatusDto =
  | "LocalOnly"
  | "InSync"
  | "Diverged"
  | "UnverifiedHardwareState";

export interface DpiStageDto {
  index: number;
  dpi: number;
  color_hex: string;
  enabled: boolean;
}

export interface DpiConfigurationDto {
  stages: DpiStageDto[];
  active_stage_index: number;
}

export type PollingRateHz = 125 | 250 | 500 | 1000 | 2000 | 4000 | 8000;

export interface PerformanceSettingsDto {
  polling_rate_hz: PollingRateHz;
  lod: string;
  motion_sync: boolean;
  angle_snap: boolean;
  ripple_control: boolean;
  debounce_ms: number;
}

export interface ButtonSlotDto {
  physical_id: number;
  action_kind: string;
  action_value: string | null;
}

export interface ButtonMappingDto {
  slots: ButtonSlotDto[];
}

export type MacroEventKindDto = "KeyDown" | "KeyUp" | "MouseDown" | "MouseUp";

export interface MacroEventDto {
  kind: MacroEventKindDto;
  code: string;
  delay_ms: number;
}

export interface MacroDefinitionDto {
  id: string;
  name: string;
  repeat_mode: string;
  events: MacroEventDto[];
}

export type ProfileOriginDto =
  | "HardwareRead"
  | "LocalSaved"
  | "ImportedXml"
  | "ImportedJson"
  | "FactoryDefault";

export interface DeviceProfileDto {
  schema_version: string;
  profile_name: string;
  dpi: DpiConfigurationDto;
  performance: PerformanceSettingsDto;
  buttons: ButtonMappingDto;
  macros: MacroDefinitionDto[];
  source_origin: ProfileOriginDto;
}

export interface AppSessionStateDto {
  session: DeviceSessionSnapshotDto;
  battery: BatteryStateDto;
  profile: DeviceProfileDto | null;
  sync_status: SyncStatusDto;
  has_pending_changes: boolean;
}

export type ExecutionOriginDto = "RealHardware" | "Simulated";

export interface ApplyOutcomeDto {
  applied: boolean;
  execution_origin: ExecutionOriginDto;
  message: string;
}

export type ChecksumStatusDto =
  | "Valid"
  | { Invalid: { expected: number; actual: number } }
  | "NotApplicable";

export interface PacketInspectionEntryDto {
  seq_id: number;
  timestamp_ms: number;
  direction: "Outbound" | "Inbound";
  transport: ConnectionMode;
  command_code: string | null;
  raw_bytes_hex: string;
  checksum_status: ChecksumStatusDto;
  execution_mode: ExecutionOriginDto;
  summary: string;
}

export interface SimulationFaultDto {
  kind:
    | "None"
    | "Timeout"
    | "Disconnected"
    | "InvalidChecksumResponse"
    | "IoFailure";
  detail: string | null;
}

export interface AppNotificationDto {
  severity: "info" | "warning" | "error";
  title: string;
  message: string;
}

export function formatSupportLevelLabel(level: SupportLevel): string {
  switch (level) {
    case "Proven":
      return "Proven (Hardware Real)";
    case "Simulated":
      return "Simulated (Offline)";
    case "Unimplemented":
      return "Unimplemented";
  }
}

export function formatConnectionModeLabel(mode: ConnectionMode): string {
  switch (mode) {
    case "UsbWired":
      return "USB com fio";
    case "Wireless24Ghz":
      return "Dongle 2.4 GHz";
    case "BluetoothLe":
      return "Bluetooth LE";
  }
}

export function formatSyncStatusLabel(status: SyncStatusDto): string {
  switch (status) {
    case "LocalOnly":
      return "LocalOnly (somente perfil local)";
    case "InSync":
      return "InSync (sincronizado)";
    case "Diverged":
      return "Diverged (local difere ou aguarda decisao)";
    case "UnverifiedHardwareState":
      return "UnverifiedHardwareState (leitura de hardware nao comprovada)";
  }
}

export function formatBatteryDisplay(battery: BatteryStateDto): {
  text: string;
  detail: string;
} {
  switch (battery.status) {
    case "WaitingInitialReading":
      return {
        text: "--%",
        detail: "Aguardando primeira leitura valida",
      };
    case "Valid": {
      const pct = battery.percentage ?? 0;
      const charge = battery.is_charging ? "Carregando" : "Em bateria";
      return {
        text: `${pct}%`,
        detail: charge,
      };
    }
    case "Unavailable":
      return {
        text: "--%",
        detail: "Telemetria indisponivel no momento",
      };
    case "Unsupported":
      return {
        text: "N/D",
        detail: "Nao suportado no modo de conexao ativo",
      };
  }
}

export function formatConnectionStateLabel(
  state: DeviceConnectionStateDto,
): string {
  if (typeof state === "string") {
    switch (state) {
      case "Disconnected":
        return "Desconectado";
      case "Connecting":
        return "Conectando";
      case "ConnectedControllable":
        return "Conectado (Controlavel)";
      case "ConnectedReadOnly":
        return "ConnectedReadOnly (Somente leitura)";
    }
  }
  return `Erro recuperavel: ${state.ErrorPreservingConfig.reason}`;
}

export function isFeatureSupported(level: SupportLevel | undefined): boolean {
  return level === "Proven" || level === "Simulated";
}
