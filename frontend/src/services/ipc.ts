import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type {
  ApiResponse,
  AppNotificationDto,
  AppSessionStateDto,
  ApplyOutcomeDto,
  BatteryStateDto,
  ButtonMappingDto,
  DeviceDescriptorDto,
  DeviceProfileDto,
  DeviceSessionSnapshotDto,
  DpiConfigurationDto,
  MacroDefinitionDto,
  PacketInspectionEntryDto,
  PerformanceSettingsDto,
  SimulationFaultDto,
} from "./contracts.ts";

function hasTauriInternals(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in (window as unknown as Record<string, unknown>)
  );
}

async function safeInvoke<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<ApiResponse<T>> {
  if (!hasTauriInternals()) {
    return {
      ok: false,
      data: null,
      error: {
        code: "NOT_CONNECTED",
        message: "Runtime Tauri desktop indisponivel neste contexto.",
        recoverable: true,
        preserved_local_state: true,
      },
    };
  }
  try {
    return await invoke<ApiResponse<T>>(command, args);
  } catch (err) {
    return {
      ok: false,
      data: null,
      error: {
        code: "IO_FAILURE",
        message: err instanceof Error ? err.message : String(err),
        recoverable: true,
        preserved_local_state: true,
      },
    };
  }
}

async function safeListen<T>(
  event: string,
  handler: (payload: T) => void,
): Promise<UnlistenFn> {
  if (!hasTauriInternals()) {
    return () => {};
  }
  return listen<T>(event, (ev) => handler(ev.payload));
}

export const rs7Ipc = {
  scanDevices(includeSimulated: boolean): Promise<ApiResponse<DeviceDescriptorDto[]>> {
    return safeInvoke<DeviceDescriptorDto[]>("scan_devices", {
      include_simulated: includeSimulated,
    });
  },

  connectDevice(deviceId?: string): Promise<ApiResponse<DeviceSessionSnapshotDto>> {
    return safeInvoke<DeviceSessionSnapshotDto>("connect_device", {
      device_id: deviceId ?? null,
    });
  },

  disconnectDevice(): Promise<ApiResponse<{ disconnected: boolean }>> {
    return safeInvoke<{ disconnected: boolean }>("disconnect_device");
  },

  getSessionState(): Promise<ApiResponse<AppSessionStateDto>> {
    return safeInvoke<AppSessionStateDto>("get_session_state");
  },

  setSimulationFault(fault: SimulationFaultDto): Promise<ApiResponse<{ active: boolean }>> {
    return safeInvoke<{ active: boolean }>("set_simulation_fault", { fault });
  },

  applyDpiConfig(config: DpiConfigurationDto): Promise<ApiResponse<ApplyOutcomeDto>> {
    return safeInvoke<ApplyOutcomeDto>("apply_dpi_config", { config });
  },

  applyPerformanceConfig(
    settings: PerformanceSettingsDto,
  ): Promise<ApiResponse<ApplyOutcomeDto>> {
    return safeInvoke<ApplyOutcomeDto>("apply_performance_config", { settings });
  },

  applyButtonMappings(mapping: ButtonMappingDto): Promise<ApiResponse<ApplyOutcomeDto>> {
    return safeInvoke<ApplyOutcomeDto>("apply_button_mappings", { mapping });
  },

  listMacros(): Promise<ApiResponse<MacroDefinitionDto[]>> {
    return safeInvoke<MacroDefinitionDto[]>("list_macros");
  },

  saveMacro(macroDef: MacroDefinitionDto): Promise<ApiResponse<MacroDefinitionDto>> {
    return safeInvoke<MacroDefinitionDto>("save_macro", { macro_def: macroDef });
  },

  deleteMacro(macroId: string): Promise<ApiResponse<{ deleted: boolean }>> {
    return safeInvoke<{ deleted: boolean }>("delete_macro", { macro_id: macroId });
  },

  executeMacro(macroId: string): Promise<ApiResponse<ApplyOutcomeDto>> {
    return safeInvoke<ApplyOutcomeDto>("execute_macro", { macro_id: macroId });
  },

  exportProfile(
    format: "xml" | "json",
    targetPath: string,
  ): Promise<ApiResponse<{ exported_path: string }>> {
    return safeInvoke<{ exported_path: string }>("export_profile", {
      format,
      target_path: targetPath,
    });
  },

  importProfile(
    format: "xml" | "json",
    sourcePath: string,
  ): Promise<ApiResponse<DeviceProfileDto>> {
    return safeInvoke<DeviceProfileDto>("import_profile", {
      format,
      source_path: sourcePath,
    });
  },

  restoreFactoryDefaults(confirmed: boolean): Promise<ApiResponse<DeviceProfileDto>> {
    return safeInvoke<DeviceProfileDto>("restore_factory_defaults", { confirmed });
  },

  reconcileKeepLocal(): Promise<ApiResponse<AppSessionStateDto>> {
    return safeInvoke<AppSessionStateDto>("reconcile_keep_local");
  },

  setPendingChanges(pending: boolean): Promise<ApiResponse<boolean>> {
    return safeInvoke<boolean>("set_pending_changes", { pending });
  },

  getPacketLog(limit?: number): Promise<ApiResponse<PacketInspectionEntryDto[]>> {
    return safeInvoke<PacketInspectionEntryDto[]>("get_packet_log", {
      limit: limit ?? null,
    });
  },

  clearPacketLog(): Promise<ApiResponse<{ cleared: boolean }>> {
    return safeInvoke<{ cleared: boolean }>("clear_packet_log");
  },

  onConnectionChanged(
    handler: (payload: DeviceSessionSnapshotDto) => void,
  ): Promise<UnlistenFn> {
    return safeListen<DeviceSessionSnapshotDto>("device://connection-changed", handler);
  },

  onBatteryUpdated(handler: (payload: BatteryStateDto) => void): Promise<UnlistenFn> {
    return safeListen<BatteryStateDto>("device://battery-updated", handler);
  },

  onPacketLogged(
    handler: (payload: PacketInspectionEntryDto) => void,
  ): Promise<UnlistenFn> {
    return safeListen<PacketInspectionEntryDto>("protocol://packet-logged", handler);
  },

  onNotification(handler: (payload: AppNotificationDto) => void): Promise<UnlistenFn> {
    return safeListen<AppNotificationDto>("app://notification", handler);
  },
};
