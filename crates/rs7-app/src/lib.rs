//! Application service layer, device manager, macro manager, and packet inspector.

pub mod device_manager;
pub mod dto_mapper;
pub mod inspector;
pub mod ipc;
pub mod macro_manager;
pub mod service;

pub use device_manager::{DeviceManager, PROVISIONAL_BATTERY_POLL_INTERVAL};
pub use inspector::{format_hex, to_inspector_dto, PacketInspectionEntry, PacketInspector};
pub use ipc::{
    ApiErrorCode, ApiErrorDto, ApiResponse, AppNotificationDto, AppSessionStateDto,
    ApplyOutcomeDto, BatteryReadStatusDto, BatteryStateDto, ButtonMappingDto, ButtonSlotDto,
    DeviceDescriptorDto, DeviceProfileDto, DeviceSessionSnapshotDto, DpiConfigurationDto,
    DpiStageDto, MacroDefinitionDto, MacroEventDto, PacketInspectionEntryDto,
    PerformanceSettingsDto, SimulationFaultDto, SyncStatusDto, TransportCapabilitiesDto,
};
pub use macro_manager::MacroManager;
pub use service::{AppState, ApplicationService};
