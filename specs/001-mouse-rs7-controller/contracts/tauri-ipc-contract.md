# Contracts: Tauri 2.0 IPC (Commands & Events)

**Feature**: `001-mouse-rs7-controller` | **Date**: 2026-11-27

Define a fronteira entre o backend Rust (`Application Layer` / `src-tauri`) e o frontend Web (Tauri 2.0). Todas as respostas seguem envelope estruturado para que falhas de comunicação ou validação jamais provoquem exceções não tratadas ou crashes na interface.

---

## 1. Envelope de Resposta IPC

```json
{
  "ok": true,
  "data": {},
  "error": null
}
```

Em caso de erro:
```json
{
  "ok": false,
  "data": null,
  "error": {
    "code": "UNIMPLEMENTED_IN_MODE | CHECKSUM_MISMATCH | COMMUNICATION_TIMEOUT | PERMISSION_DENIED | VALIDATION_ERROR | NOT_CONNECTED | IO_FAILURE",
    "message": "Mensagem clara em português para exibição ao usuário",
    "recoverable": true,
    "preserved_local_state": true
  }
}
```

---

## 2. Schemas DTO Completos (`T023`)

### 2.1 `TransportCapabilitiesDto` & `DeviceDescriptorDto`
- `SupportLevel`: `"Proven" | "Simulated" | "Unimplemented"`
- `ConnectionMode`: `"UsbWired" | "Wireless24Ghz" | "BluetoothLe"`
- `TransportCapabilitiesDto`:
  - `battery_telemetry: SupportLevel`
  - `read_device_config: SupportLevel`
  - `dpi_stages: SupportLevel`
  - `polling_rate: SupportLevel`
  - `sensor_settings: SupportLevel`
  - `debounce: SupportLevel`
  - `button_mapping: SupportLevel`
  - `macro_storage: SupportLevel`
  - `macro_execution: SupportLevel`
  - `factory_reset: SupportLevel`
- `DeviceDescriptorDto`:
  - `device_id: string`
  - `mode: ConnectionMode`
  - `vendor_id: number`
  - `product_id: number`
  - `product_name: string`
  - `firmware_version: string | null`
  - `capabilities: TransportCapabilitiesDto`

### 2.2 `BatteryStateDto`, `DeviceSessionSnapshotDto` & `AppSessionStateDto`
- `BatteryStateDto`:
  - `status: "WaitingInitialReading" | "Valid" | "Unavailable" | "Unsupported"`
  - `percentage: number | null`
  - `is_charging: boolean | null`
  - `raw_percentage: number | null`
  - `updated_at_ms: number | null`
- `DeviceSessionSnapshotDto`:
  - `descriptor: DeviceDescriptorDto | null`
  - `connection_state: "Disconnected" | "Connecting" | "ConnectedControllable" | "ConnectedReadOnly" | { ErrorPreservingConfig: { reason: string } }`
  - `last_error: string | null`
- `AppSessionStateDto`:
  - `session: DeviceSessionSnapshotDto`
  - `battery: BatteryStateDto`
  - `profile: DeviceProfileDto`
  - `sync_status: "LocalOnly" | "InSync" | "Diverged" | "UnverifiedHardwareState"`
  - `has_pending_changes: boolean`

### 2.3 `DpiConfigurationDto` & `PerformanceSettingsDto`
- `DpiStageDto`: `{ index: number, dpi: number, color_hex: string, enabled: boolean }`
- `DpiConfigurationDto`: `{ stages: DpiStageDto[], active_stage_index: number }`
- `PerformanceSettingsDto`:
  - `polling_rate_hz: 125 | 250 | 500 | 1000 | 2000 | 4000 | 8000`
  - `lod: "Low" | "Medium" | "High" | { Unknown: number }`
  - `motion_sync: boolean`
  - `angle_snap: boolean`
  - `ripple_control: boolean`
  - `debounce_ms: number`

### 2.4 `ButtonMappingDto`, `MacroDefinitionDto` & `DeviceProfileDto`
- `ButtonSlotDto`: `{ physical_id: number, action_kind: string, action_value: string | null }`
- `ButtonMappingDto`: `{ slots: ButtonSlotDto[] }` *(exatamente 8 slots)*
- `MacroEventDto`: `{ kind: "KeyDown" | "KeyUp" | "MouseDown" | "MouseUp", code: string, delay_ms: number }`
- `MacroDefinitionDto`: `{ id: string, name: string, repeat_mode: "Once" | { Count: number } | "WhileHeld" | "Toggle", events: MacroEventDto[] }`
- `DeviceProfileDto`:
  - `schema_version: string`
  - `profile_name: string`
  - `dpi: DpiConfigurationDto`
  - `performance: PerformanceSettingsDto`
  - `buttons: ButtonMappingDto`
  - `macros: MacroDefinitionDto[]`
  - `source_origin: "HardwareRead" | "LocalSaved" | "ImportedXml" | "ImportedJson" | "FactoryDefault"`

### 2.5 `ApplyOutcomeDto`, `PacketInspectionEntryDto` & `SimulationFaultDto`
- `ApplyOutcomeDto`: `{ applied: boolean, execution_origin: "RealHardware" | "Simulated", message: string }`
- `PacketInspectionEntryDto`:
  - `seq_id: number`
  - `timestamp_ms: number`
  - `direction: "Outbound" | "Inbound"`
  - `transport: ConnectionMode`
  - `command_code: string | null`
  - `raw_bytes_hex: string`
  - `checksum_status: "Valid" | { Invalid: { expected: number, actual: number } } | "NotApplicable"`
  - `execution_mode: "RealHardware" | "Simulated"`
  - `summary: string`
- `SimulationFaultDto`: `{ kind: "None" | "Timeout" | "Disconnected" | "InvalidChecksumResponse" | "IoFailure", detail: string | null }`

---

## 3. Tauri Commands (`invoke`)

| Command | Entrada | Saída (`data`) | Requisito |
|---|---|---|---|
| `scan_devices` | `{ include_simulated: boolean }` | `DeviceDescriptorDto[]` | RF01 |
| `connect_device` | `{ device_id?: string }` | `DeviceSessionSnapshotDto` | RF01 |
| `disconnect_device` | `{}` | `{ disconnected: true }` | RF01, RNF03 |
| `get_session_state` | `{}` | `AppSessionStateDto` | RF01–RF10 |
| `apply_dpi_config` | `DpiConfigurationDto` | `ApplyOutcomeDto` | RF03 |
| `apply_performance_config` | `PerformanceSettingsDto` | `ApplyOutcomeDto` | RF04–RF06 |
| `apply_button_mappings` | `ButtonMappingDto` | `ApplyOutcomeDto` | RF07 |
| `list_macros` | `{}` | `MacroDefinitionDto[]` | RF08 |
| `save_macro` | `MacroDefinitionDto` | `MacroDefinitionDto` | RF08 |
| `delete_macro` | `{ macro_id: string }` | `{ deleted: true }` | RF08 |
| `execute_macro` | `{ macro_id: string }` | `ApplyOutcomeDto` | RF08 |
| `export_profile` | `{ format: "xml" \| "json", target_path: string }` | `{ exported_path: string }` | RF09 |
| `import_profile` | `{ format: "xml" \| "json", source_path: string }` | `DeviceProfileDto` | RF09 |
| `restore_factory_defaults` | `{ confirmed: boolean }` | `DeviceProfileDto` | RF10 |
| `get_packet_log` | `{ limit?: number }` | `PacketInspectionEntryDto[]` | RF11 |
| `clear_packet_log` | `{}` | `{ cleared: true }` | RF11 |
| `set_simulation_fault` | `{ fault: SimulationFaultDto }` | `{ active: true }` | RNF04 |

---

## 4. Tauri Events (`Backend -> Frontend`)

| Evento | Payload | Disparo |
|---|---|---|
| `device://connection-changed` | `DeviceSessionSnapshotDto` | Conexão, desconexão, troca de transporte ou erro de I/O |
| `device://battery-updated` | `BatteryStateDto` | Primeira leitura válida, mudança estabilizada ou mudança de carregamento |
| `protocol://packet-logged` | `PacketInspectionEntryDto` | Cada pacote enviado ou recebido (real ou simulado) |
| `app://notification` | `{ severity: "info" \| "warning" \| "error", title: string, message: string }` | Falhas recuperáveis, alertas de permissão (`udev`/Input Monitoring) ou status |
