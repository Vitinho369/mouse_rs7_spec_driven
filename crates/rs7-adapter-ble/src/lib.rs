//! Cross-platform Bluetooth LE GATT adapter backed by `btleplug`.
//!
//! Operates strictly in `ConnectedReadOnly` (`TransportCapabilities::all_unimplemented()` for
//! configuration writes) until Phase 2 RE (`T012`) proves any proprietary GATT control channel.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use btleplug::api::{Central, Manager as _, Peripheral as _, ScanFilter};
use btleplug::platform::{Adapter, Manager, Peripheral};
use rs7_domain::{
    ConnectionMode, DeviceDescriptor, FeatureId, TransportCapabilities, TransportError,
};
use rs7_transport::{DeviceTransport, NotificationReceiver};
use tokio::sync::{broadcast, Mutex};

/// Hypothetical Vendor ID associated with Mouse RS7 BLE advertising (`data-model.md §1.1`).
pub const RS7_BLE_VENDOR_ID: u16 = 0x2717;
/// Hypothetical Product ID associated with Mouse RS7 BLE advertising (`data-model.md §1.1`).
pub const RS7_BLE_PRODUCT_ID: u16 = 0x32B0;

/// Standard Bluetooth SIG Battery Service UUID (`0x180F`).
pub const GATT_BATTERY_SERVICE_UUID: u128 = 0x0000_180F_0000_1000_8000_0080_5F9B_34FB;
/// Standard Bluetooth SIG Battery Level Characteristic UUID (`0x2A19`).
pub const GATT_BATTERY_LEVEL_CHAR_UUID: u128 = 0x0000_2A19_0000_1000_8000_0080_5F9B_34FB;

/// Pure metadata representation of a discovered BLE peripheral for hardware-free filtering tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleCandidateInfo {
    /// Stable OS peripheral identifier or Bluetooth address string.
    pub address_or_id: String,
    /// Advertised local device name, if present.
    pub local_name: Option<String>,
    /// Optional advertised vendor ID.
    pub vendor_id: Option<u16>,
    /// Optional advertised product ID.
    pub product_id: Option<u16>,
}

/// Configuration for constructing a `BleAdapter` bound to a discovered peripheral.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleEndpointConfig {
    /// Device descriptor exposed to `DeviceManager`.
    pub descriptor: DeviceDescriptor,
    /// OS peripheral address or identifier.
    pub address_or_id: String,
}

/// Maps `btleplug::Error` into recoverable `TransportError` with OS permission hints.
#[must_use]
pub fn map_btleplug_error(err: &btleplug::Error) -> TransportError {
    let msg = err.to_string();
    let lower = msg.to_ascii_lowercase();
    if lower.contains("permission")
        || lower.contains("denied")
        || lower.contains("unauthorized")
        || lower.contains("not permitted")
    {
        let os_hint = if cfg!(target_os = "linux") {
            "Linux denied Bluetooth/BlueZ access; verify bluetoothd service and user permissions"
                .to_string()
        } else if cfg!(target_os = "macos") {
            "macOS denied Bluetooth access; allow Bluetooth permission in System Settings"
                .to_string()
        } else {
            "Windows denied Bluetooth access; verify Bluetooth radio and app privacy permissions"
                .to_string()
        };
        return TransportError::PermissionDenied { os_hint };
    }
    if lower.contains("timed out") || lower.contains("timeout") {
        return TransportError::Timeout {
            operation: "ble_gatt".to_string(),
        };
    }
    if lower.contains("not connected") || lower.contains("disconnected") {
        return TransportError::NotConnected;
    }
    TransportError::IoFailure { detail: msg }
}

/// Filters BLE scan candidates to probable Mouse RS7 peripherals without inventing commands.
#[must_use]
pub fn filter_rs7_ble_candidates(candidates: &[BleCandidateInfo]) -> Vec<&BleCandidateInfo> {
    candidates
        .iter()
        .filter(|c| {
            let name_match = c
                .local_name
                .as_deref()
                .is_some_and(|n| n.to_ascii_uppercase().contains("RS7"));
            let vid_pid_match =
                c.vendor_id == Some(RS7_BLE_VENDOR_ID) && c.product_id == Some(RS7_BLE_PRODUCT_ID);
            name_match || vid_pid_match
        })
        .collect()
}

/// Cross-platform BLE GATT `DeviceTransport` adapter (`T032`).
///
/// Defaults to `ConnectedReadOnly` (`TransportCapabilities::all_unimplemented()`) when no
/// proprietary GATT control channel is proven, blocking writes safely (`FR-002`, `FR-016`).
pub struct BleAdapter {
    config: BleEndpointConfig,
    peripheral: Arc<Mutex<Option<Peripheral>>>,
    opened: AtomicBool,
    tx: broadcast::Sender<Vec<u8>>,
}

impl BleAdapter {
    /// Creates a new `BleAdapter` from an endpoint configuration and optional `btleplug` peripheral.
    #[must_use]
    pub fn new(config: BleEndpointConfig, peripheral: Option<Peripheral>) -> Self {
        let (tx, _rx) = broadcast::channel(32);
        Self {
            config,
            peripheral: Arc::new(Mutex::new(peripheral)),
            opened: AtomicBool::new(false),
            tx,
        }
    }

    /// Creates a read-only BLE endpoint descriptor enforcing `ConnectedReadOnly` (`T032`).
    #[must_use]
    pub fn read_only_descriptor(
        device_id: impl Into<String>,
        product_name: impl Into<String>,
    ) -> DeviceDescriptor {
        DeviceDescriptor {
            device_id: device_id.into(),
            mode: ConnectionMode::BluetoothLe,
            vendor_id: RS7_BLE_VENDOR_ID,
            product_id: RS7_BLE_PRODUCT_ID,
            product_name: product_name.into(),
            firmware_version: None,
            capabilities: TransportCapabilities::all_unimplemented(),
        }
    }

    /// Returns endpoint configuration.
    #[must_use]
    pub fn config(&self) -> &BleEndpointConfig {
        &self.config
    }
}

#[async_trait]
impl DeviceTransport for BleAdapter {
    fn descriptor(&self) -> &DeviceDescriptor {
        &self.config.descriptor
    }

    fn capabilities(&self) -> &TransportCapabilities {
        &self.config.descriptor.capabilities
    }

    async fn open(&mut self) -> Result<(), TransportError> {
        let guard = self.peripheral.lock().await;
        let Some(peripheral) = guard.as_ref() else {
            return Err(TransportError::DeviceNotFound);
        };
        if !peripheral
            .is_connected()
            .await
            .map_err(|e| map_btleplug_error(&e))?
        {
            peripheral
                .connect()
                .await
                .map_err(|e| map_btleplug_error(&e))?;
        }
        peripheral
            .discover_services()
            .await
            .map_err(|e| map_btleplug_error(&e))?;
        self.opened.store(true, Ordering::SeqCst);
        Ok(())
    }

    async fn close(&mut self) -> Result<(), TransportError> {
        self.opened.store(false, Ordering::SeqCst);
        let guard = self.peripheral.lock().await;
        if let Some(peripheral) = guard.as_ref() {
            if peripheral.is_connected().await.unwrap_or(false) {
                let _ = peripheral.disconnect().await;
            }
        }
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.opened.load(Ordering::SeqCst)
    }

    async fn send_packet(&self, _frame: &[u8]) -> Result<(), TransportError> {
        if !self.is_open() {
            return Err(TransportError::NotConnected);
        }
        Err(TransportError::UnsupportedInMode {
            feature: FeatureId::DpiStages,
            mode: ConnectionMode::BluetoothLe,
        })
    }

    async fn transceive(&self, _frame: &[u8], _timeout_ms: u64) -> Result<Vec<u8>, TransportError> {
        if !self.is_open() {
            return Err(TransportError::NotConnected);
        }
        Err(TransportError::UnsupportedInMode {
            feature: FeatureId::ReadDeviceConfig,
            mode: ConnectionMode::BluetoothLe,
        })
    }

    fn subscribe_notifications(&self) -> NotificationReceiver {
        self.tx.subscribe()
    }
}

async fn scan_adapter_peripherals(
    adapter: &Adapter,
    scan_duration: Duration,
) -> Result<Vec<Box<dyn DeviceTransport>>, TransportError> {
    adapter
        .start_scan(ScanFilter::default())
        .await
        .map_err(|e| map_btleplug_error(&e))?;
    tokio::time::sleep(scan_duration).await;
    let _ = adapter.stop_scan().await;

    let peripherals = adapter
        .peripherals()
        .await
        .map_err(|e| map_btleplug_error(&e))?;

    let mut out = Vec::new();
    for peripheral in peripherals {
        let Ok(Some(props)) = peripheral.properties().await else {
            continue;
        };
        let candidate = BleCandidateInfo {
            address_or_id: peripheral.id().to_string(),
            local_name: props.local_name.clone(),
            vendor_id: None,
            product_id: None,
        };
        if filter_rs7_ble_candidates(std::slice::from_ref(&candidate)).is_empty() {
            continue;
        }
        let name = props
            .local_name
            .unwrap_or_else(|| "Mouse RS7 (BLE ReadOnly)".to_string());
        let device_id = format!("ble://rs7/{}", candidate.address_or_id);
        let descriptor = BleAdapter::read_only_descriptor(device_id, name);
        let cfg = BleEndpointConfig {
            descriptor,
            address_or_id: candidate.address_or_id,
        };
        out.push(Box::new(BleAdapter::new(cfg, Some(peripheral))) as Box<dyn DeviceTransport>);
    }
    Ok(out)
}

/// Discovers Mouse RS7 Bluetooth LE peripherals in `ConnectedReadOnly` mode (`T032`).
pub async fn discover_ble_transports(
    scan_duration: Duration,
) -> Result<Vec<Box<dyn DeviceTransport>>, TransportError> {
    let manager = Manager::new().await.map_err(|e| map_btleplug_error(&e))?;
    let adapters = manager
        .adapters()
        .await
        .map_err(|e| map_btleplug_error(&e))?;

    let mut all = Vec::new();
    for adapter in adapters {
        let mut found = scan_adapter_peripherals(&adapter, scan_duration).await?;
        all.append(&mut found);
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_rs7_ble_candidates_selects_rs7_or_known_ids_only() {
        let candidates = vec![
            BleCandidateInfo {
                address_or_id: "AA:BB:CC:DD:EE:01".to_string(),
                local_name: Some("Mouse RS7 BT".to_string()),
                vendor_id: None,
                product_id: None,
            },
            BleCandidateInfo {
                address_or_id: "AA:BB:CC:DD:EE:02".to_string(),
                local_name: Some("Other Keyboard".to_string()),
                vendor_id: None,
                product_id: None,
            },
            BleCandidateInfo {
                address_or_id: "AA:BB:CC:DD:EE:03".to_string(),
                local_name: None,
                vendor_id: Some(RS7_BLE_VENDOR_ID),
                product_id: Some(RS7_BLE_PRODUCT_ID),
            },
        ];

        let filtered = filter_rs7_ble_candidates(&candidates);
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].address_or_id, "AA:BB:CC:DD:EE:01");
        assert_eq!(filtered[1].address_or_id, "AA:BB:CC:DD:EE:03");
    }

    #[test]
    fn map_btleplug_error_detects_permissions_and_timeouts() {
        let perm = btleplug::Error::PermissionDenied;
        assert!(matches!(
            map_btleplug_error(&perm),
            TransportError::PermissionDenied { .. }
        ));

        let timeout = btleplug::Error::TimedOut(Duration::from_millis(500));
        assert!(matches!(
            map_btleplug_error(&timeout),
            TransportError::Timeout { .. }
        ));
    }

    #[tokio::test]
    async fn ble_adapter_exposes_connected_read_only_and_rejects_unopened_or_writes() {
        let desc = BleAdapter::read_only_descriptor("ble://rs7/test", "Mouse RS7 BLE");
        assert!(!desc.capabilities.has_write_control());

        let mut adapter = BleAdapter::new(
            BleEndpointConfig {
                descriptor: desc,
                address_or_id: "00:11:22:33:44:55".to_string(),
            },
            None,
        );

        assert!(!adapter.is_open());
        assert_eq!(adapter.open().await, Err(TransportError::DeviceNotFound));
        assert_eq!(
            adapter.send_packet(&[0x01]).await,
            Err(TransportError::NotConnected)
        );
        assert_eq!(
            adapter.transceive(&[0x01], 100).await,
            Err(TransportError::NotConnected)
        );
    }
}
