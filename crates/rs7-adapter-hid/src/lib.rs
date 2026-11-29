//! Cross-platform HID adapter (USB and 2.4 GHz wireless) backed by `hidapi`.

pub mod rs7_hid;

pub use rs7_hid::{
    discover_rs7_endpoints, discover_rs7_transports, filter_rs7_endpoints, RawHidDeviceCandidate,
    RS7_24G_PRODUCT_ID, RS7_24G_REPORT_SIZE, RS7_24G_VENDOR_ID, RS7_VENDOR_USAGE,
    RS7_VENDOR_USAGE_PAGE,
};

use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use hidapi::{HidApi, HidDevice, HidError};
use rs7_domain::{DeviceDescriptor, TransportCapabilities, TransportError};
use rs7_transport::{DeviceTransport, NotificationReceiver};
use tokio::sync::{broadcast, Mutex};

/// Transport-level configuration for opening an arbitrary HID endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidEndpointConfig {
    /// Device descriptor supplied by discovery/binding layer.
    pub descriptor: DeviceDescriptor,
    /// OS-specific HID device path (`HidDeviceInfo::path()`).
    pub interface_path: String,
    /// Expected HID report buffer size in bytes.
    pub report_size: usize,
    /// Whether commands use Feature Reports (`send_feature_report`) instead of Output Reports (`write`).
    pub use_feature_report: bool,
    /// Read timeout in milliseconds during `transceive`.
    pub read_timeout_ms: i32,
}

/// Maps `hidapi::HidError` into recoverable `TransportError` with OS permission hints.
#[must_use]
pub fn map_hid_error(err: &HidError) -> TransportError {
    let msg = err.to_string();
    let lower = msg.to_ascii_lowercase();
    if lower.contains("permission")
        || lower.contains("access is denied")
        || lower.contains("eacces")
        || lower.contains("not permitted")
        || lower.contains("iohiddeviceopen")
    {
        let os_hint = if cfg!(target_os = "linux") {
            "Linux denied /dev/hidraw access; install the udev rule for Mouse RS7 and reload udevadm".to_string()
        } else if cfg!(target_os = "macos") {
            "macOS denied HID access; grant Input Monitoring permission in System Settings"
                .to_string()
        } else {
            "Windows denied HID access; close conflicting vendor driver software or check device permissions".to_string()
        };
        return TransportError::PermissionDenied { os_hint };
    }
    TransportError::IoFailure { detail: msg }
}

/// Non-blocking `DeviceTransport` adapter wrapping synchronous `hidapi` calls via `spawn_blocking`.
pub struct HidAdapter {
    config: HidEndpointConfig,
    device: Arc<Mutex<Option<HidDevice>>>,
    opened: AtomicBool,
    tx: broadcast::Sender<Vec<u8>>,
}

impl HidAdapter {
    /// Creates a new closed `HidAdapter` for the supplied endpoint configuration.
    #[must_use]
    pub fn new(config: HidEndpointConfig) -> Self {
        let (tx, _rx) = broadcast::channel(64);
        Self {
            config,
            device: Arc::new(Mutex::new(None)),
            opened: AtomicBool::new(false),
            tx,
        }
    }

    /// Returns endpoint configuration.
    #[must_use]
    pub fn config(&self) -> &HidEndpointConfig {
        &self.config
    }

    fn ensure_open(&self) -> Result<(), TransportError> {
        if !self.opened.load(Ordering::SeqCst) {
            return Err(TransportError::NotConnected);
        }
        Ok(())
    }
}

fn read_single_report(
    device: &HidDevice,
    report_size: usize,
    timeout_ms: i32,
) -> Result<Vec<u8>, TransportError> {
    let mut buf = vec![0u8; report_size + 1];
    match device.read_timeout(&mut buf, timeout_ms) {
        Ok(0) => Err(TransportError::Timeout {
            operation: "hid_read".to_string(),
        }),
        Ok(n) => {
            if n == report_size + 1 && buf[0] == 0x00 {
                Ok(buf[1..].to_vec())
            } else {
                buf.truncate(n);
                Ok(buf)
            }
        }
        Err(err) => Err(map_hid_error(&err)),
    }
}

#[async_trait]
impl DeviceTransport for HidAdapter {
    fn descriptor(&self) -> &DeviceDescriptor {
        &self.config.descriptor
    }

    fn capabilities(&self) -> &TransportCapabilities {
        &self.config.descriptor.capabilities
    }

    async fn open(&mut self) -> Result<(), TransportError> {
        let path_cstr = CString::new(self.config.interface_path.clone()).map_err(|_| {
            TransportError::IoFailure {
                detail: "invalid NUL byte in HID path".to_string(),
            }
        })?;

        let device = tokio::task::spawn_blocking(move || {
            let api = HidApi::new().map_err(|e| map_hid_error(&e))?;
            api.open_path(&path_cstr).map_err(|e| map_hid_error(&e))
        })
        .await
        .map_err(|e| TransportError::IoFailure {
            detail: format!("HID open worker failed: {e}"),
        })??;

        *self.device.lock().await = Some(device);
        self.opened.store(true, Ordering::SeqCst);
        Ok(())
    }

    async fn close(&mut self) -> Result<(), TransportError> {
        self.opened.store(false, Ordering::SeqCst);
        let mut guard = self.device.lock().await;
        let dropped = guard.take();
        drop(guard);
        if let Some(dev) = dropped {
            let _ = tokio::task::spawn_blocking(move || drop(dev)).await;
        }
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.opened.load(Ordering::SeqCst)
    }

    async fn send_packet(&self, frame: &[u8]) -> Result<(), TransportError> {
        self.ensure_open()?;
        let data = frame.to_vec();
        let use_feature = self.config.use_feature_report;
        let dev_arc = Arc::clone(&self.device);

        let mut guard = dev_arc.lock().await;
        let device = guard.take().ok_or(TransportError::NotConnected)?;

        let (result, device_back) = tokio::task::spawn_blocking(move || {
            let res = if use_feature {
                device
                    .send_feature_report(&data)
                    .map(|()| data.len())
                    .map_err(|e| map_hid_error(&e))
            } else {
                device.write(&data).map_err(|e| map_hid_error(&e))
            };
            (res, device)
        })
        .await
        .map_err(|e| TransportError::IoFailure {
            detail: format!("HID write worker panicked: {e}"),
        })?;

        *guard = Some(device_back);
        result.map(|_| ())
    }

    async fn transceive(&self, frame: &[u8], timeout_ms: u64) -> Result<Vec<u8>, TransportError> {
        self.ensure_open()?;
        let data = frame.to_vec();
        let use_feature = self.config.use_feature_report;
        let report_size = self.config.report_size.max(64);
        let timeout = i32::try_from(timeout_ms).unwrap_or(self.config.read_timeout_ms.max(500));
        let dev_arc = Arc::clone(&self.device);
        let tx = self.tx.clone();

        let mut guard = dev_arc.lock().await;
        let device = guard.take().ok_or(TransportError::NotConnected)?;

        let (result, device_back) = tokio::task::spawn_blocking(move || {
            // Drain any stale unsolicited notifications already queued before transmitting.
            for _ in 0..16 {
                let mut drain_buf = vec![0u8; report_size + 1];
                match device.read_timeout(&mut drain_buf, 0) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let pkt = if n == report_size + 1 && drain_buf[0] == 0x00 {
                            drain_buf[1..].to_vec()
                        } else {
                            drain_buf.truncate(n);
                            drain_buf
                        };
                        let _ = tx.send(pkt);
                    }
                }
            }

            let write_res = if use_feature {
                device
                    .send_feature_report(&data)
                    .map_err(|e| map_hid_error(&e))
            } else {
                device
                    .write(&data)
                    .map(|_| ())
                    .map_err(|e| map_hid_error(&e))
            };
            let res = match write_res {
                Err(err) => Err(err),
                Ok(()) => read_single_report(&device, report_size, timeout),
            };
            (res, device)
        })
        .await
        .map_err(|e| TransportError::IoFailure {
            detail: format!("HID transceive worker panicked: {e}"),
        })?;

        *guard = Some(device_back);
        result
    }

    async fn read_next_packet(&self, timeout_ms: u64) -> Result<Vec<u8>, TransportError> {
        self.ensure_open()?;
        let report_size = self.config.report_size.max(64);
        let timeout = i32::try_from(timeout_ms).unwrap_or(self.config.read_timeout_ms.max(500));
        let dev_arc = Arc::clone(&self.device);

        let mut guard = dev_arc.lock().await;
        let device = guard.take().ok_or(TransportError::NotConnected)?;

        let (result, device_back) = tokio::task::spawn_blocking(move || {
            let res = read_single_report(&device, report_size, timeout);
            (res, device)
        })
        .await
        .map_err(|e| TransportError::IoFailure {
            detail: format!("HID read_next_packet worker panicked: {e}"),
        })?;

        *guard = Some(device_back);
        result
    }

    fn subscribe_notifications(&self) -> NotificationReceiver {
        self.tx.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs7_domain::ConnectionMode;

    #[test]
    fn map_hid_error_detects_permission_denied_and_io_failures() {
        let perm_err = HidError::HidApiError {
            message: "Access is denied".to_string(),
        };
        assert!(matches!(
            map_hid_error(&perm_err),
            TransportError::PermissionDenied { .. }
        ));

        let io_err = HidError::HidApiError {
            message: "device unplugged".to_string(),
        };
        assert!(matches!(
            map_hid_error(&io_err),
            TransportError::IoFailure { .. }
        ));
    }

    #[tokio::test]
    async fn closed_hid_adapter_rejects_operations_without_hardware() {
        let adapter = HidAdapter::new(HidEndpointConfig {
            descriptor: DeviceDescriptor {
                device_id: "hid://test".to_string(),
                mode: ConnectionMode::UsbWired,
                vendor_id: 0,
                product_id: 0,
                product_name: "Test HID".to_string(),
                firmware_version: None,
                capabilities: TransportCapabilities::all_unimplemented(),
            },
            interface_path: "nonexistent".to_string(),
            report_size: 64,
            use_feature_report: false,
            read_timeout_ms: 500,
        });

        assert!(!adapter.is_open());
        assert_eq!(
            adapter.send_packet(&[0x00]).await,
            Err(TransportError::NotConnected)
        );
        assert_eq!(
            adapter.transceive(&[0x00], 100).await,
            Err(TransportError::NotConnected)
        );
    }
}
