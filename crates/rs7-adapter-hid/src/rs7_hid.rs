use hidapi::HidApi;
use rs7_domain::{ConnectionMode, DeviceDescriptor, TransportCapabilities, TransportError};
use rs7_transport::DeviceTransport;

use crate::{map_hid_error, HidAdapter, HidEndpointConfig};

/// Confirmed Vendor ID for Mouse RS7 2.4 GHz wireless dongle (`A8A5:2255`).
pub const RS7_24G_VENDOR_ID: u16 = 0xA8A5;

/// Confirmed Product ID for Mouse RS7 2.4 GHz wireless dongle (`A8A5:2255`).
pub const RS7_24G_PRODUCT_ID: u16 = 0x2255;

/// Standard 64-byte HID payload report size for `A8A5:2255`.
pub const RS7_24G_REPORT_SIZE: usize = 64;

/// Vendor-defined HID Usage Page used by the Mouse RS7 `MI_02` configuration collection (`0xFF01`).
pub const RS7_VENDOR_USAGE_PAGE: u16 = 0xFF01;

/// Vendor-defined HID Usage ID for the RS7 `MI_02` control collection (`0x0010`).
pub const RS7_VENDOR_USAGE: u16 = 0x0010;

/// Pure metadata representation of an enumerated OS HID interface for hardware-free filtering tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawHidDeviceCandidate {
    /// USB/HID Vendor ID.
    pub vendor_id: u16,
    /// USB/HID Product ID.
    pub product_id: u16,
    /// HID Usage Page (`0xFF00..=0xFFFF` for vendor-defined interfaces).
    pub usage_page: u16,
    /// HID Usage ID within `usage_page`.
    pub usage: u16,
    /// USB interface number (`MI_02` on Windows).
    pub interface_number: i32,
    /// OS HID device path.
    pub path: String,
    /// Human-readable product name.
    pub product_name: String,
}

fn is_vendor_control_collection(candidate: &RawHidDeviceCandidate) -> bool {
    if candidate.usage_page == RS7_VENDOR_USAGE_PAGE && candidate.usage == RS7_VENDOR_USAGE {
        return true;
    }
    // On platforms/backends where usage_page/usage are zeroed or generic vendor-defined on MI_02:
    candidate.interface_number == 2 && (candidate.usage_page >= 0xFF00 || candidate.usage_page == 0)
}

/// Filters enumerated HID interfaces to keep only verified Mouse RS7 control endpoints (`A8A5:2255`).
///
/// USB wired (`A8A4:2255`) remains unverified until dynamic captures are performed (`T010`).
#[must_use]
pub fn filter_rs7_endpoints(candidates: &[RawHidDeviceCandidate]) -> Vec<&RawHidDeviceCandidate> {
    let mut matching: Vec<&RawHidDeviceCandidate> = candidates
        .iter()
        .filter(|c| {
            c.vendor_id == RS7_24G_VENDOR_ID
                && c.product_id == RS7_24G_PRODUCT_ID
                && is_vendor_control_collection(c)
        })
        .collect();

    matching.sort_by_key(|c| {
        (
            u8::from(!(c.usage_page == RS7_VENDOR_USAGE_PAGE && c.usage == RS7_VENDOR_USAGE)),
            u8::from(c.interface_number != 2),
            c.interface_number,
        )
    });
    matching
}

/// Enumerates OS HID interfaces via `hidapi` and returns endpoint configs for verified RS7 devices.
pub fn discover_rs7_endpoints(
    capabilities: &TransportCapabilities,
) -> Result<Vec<HidEndpointConfig>, TransportError> {
    let api = HidApi::new().map_err(|err| map_hid_error(&err))?;
    let candidates: Vec<RawHidDeviceCandidate> = api
        .device_list()
        .map(|info| RawHidDeviceCandidate {
            vendor_id: info.vendor_id(),
            product_id: info.product_id(),
            usage_page: info.usage_page(),
            usage: info.usage(),
            interface_number: info.interface_number(),
            path: info.path().to_string_lossy().into_owned(),
            product_name: info
                .product_string()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Mouse RS7 2.4 GHz Receiver")
                .to_string(),
        })
        .collect();

    let mut configs = Vec::new();
    for (idx, cand) in filter_rs7_endpoints(&candidates).into_iter().enumerate() {
        let device_id = format!(
            "hid://rs7-24g/{:04X}:{:04X}/{}",
            cand.vendor_id, cand.product_id, idx
        );
        configs.push(HidEndpointConfig {
            descriptor: DeviceDescriptor {
                device_id,
                mode: ConnectionMode::Wireless24Ghz,
                vendor_id: cand.vendor_id,
                product_id: cand.product_id,
                product_name: cand.product_name.clone(),
                firmware_version: None,
                capabilities: capabilities.clone(),
            },
            interface_path: cand.path.clone(),
            report_size: RS7_24G_REPORT_SIZE,
            use_feature_report: false,
            read_timeout_ms: 500,
        });
    }
    Ok(configs)
}

/// Discovers real RS7 HID transports wrapped behind `DeviceTransport`.
pub fn discover_rs7_transports(
    capabilities: &TransportCapabilities,
) -> Result<Vec<Box<dyn DeviceTransport>>, TransportError> {
    let configs = discover_rs7_endpoints(capabilities)?;
    Ok(configs
        .into_iter()
        .map(|cfg| Box::new(HidAdapter::new(cfg)) as Box<dyn DeviceTransport>)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_rs7_endpoints_selects_only_24g_vendor_collection() {
        let candidates = vec![
            RawHidDeviceCandidate {
                vendor_id: 0xA8A5,
                product_id: 0x2255,
                usage_page: 0x0001,
                usage: 0x0002,
                interface_number: 0,
                path: "mouse-boot".to_string(),
                product_name: "USB Receiver".to_string(),
            },
            RawHidDeviceCandidate {
                vendor_id: 0xA8A5,
                product_id: 0x2255,
                usage_page: 0xFFA5,
                usage: 0x0088,
                interface_number: 0,
                path: "non-mi02-vendor".to_string(),
                product_name: "USB Receiver".to_string(),
            },
            RawHidDeviceCandidate {
                vendor_id: 0xA8A5,
                product_id: 0x2255,
                usage_page: 0xFF01,
                usage: 0x0010,
                interface_number: 2,
                path: "vendor-ctrl".to_string(),
                product_name: "USB Receiver".to_string(),
            },
            RawHidDeviceCandidate {
                vendor_id: 0xA8A4,
                product_id: 0x2255,
                usage_page: 0xFF00,
                usage: 0x0001,
                interface_number: 2,
                path: "usb-unverified".to_string(),
                product_name: "Mouse RS7 USB".to_string(),
            },
            RawHidDeviceCandidate {
                vendor_id: 0x1234,
                product_id: 0x5678,
                usage_page: 0xFF00,
                usage: 0x0001,
                interface_number: 2,
                path: "other-vendor".to_string(),
                product_name: "Other Mouse".to_string(),
            },
        ];

        let filtered = filter_rs7_endpoints(&candidates);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].path, "vendor-ctrl");
    }
}
