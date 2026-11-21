use std::fs::OpenOptions;
use std::io::ErrorKind;

use hidapi::{DeviceInfo, HidApi, HidDevice};

use crate::vial::{Transport, VialError};

const VENDOR_ID: u16 = 0xBEAF;
const PRODUCT_ID: u16 = 0x0004;
const USAGE_PAGE: u16 = 0xFF60;
const USAGE: u16 = 0x61;
const RAW_INTERFACE: i32 = 1;
const VIAL_SERIAL: &str = "vial:f64c2b3c";
const REPORT_LEN: usize = 32;
const REPORT_TIMEOUT_MS: i32 = 500;
const EXCHANGE_ATTEMPTS: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    PermissionDenied(String),
    Failed(String),
}

impl OpenError {
    pub fn message(&self) -> &str {
        match self {
            Self::PermissionDenied(message) | Self::Failed(message) => message,
        }
    }
}

pub struct HidTransport {
    device: HidDevice,
}

impl HidTransport {
    pub fn new(device: HidDevice) -> Self {
        Self { device }
    }
}

fn drain(device: &HidDevice) -> Result<(), VialError> {
    let mut buffer = [0u8; REPORT_LEN];
    loop {
        match device.read_timeout(&mut buffer, 0) {
            Ok(0) => return Ok(()),
            Ok(_) => continue,
            Err(error) => return Err(VialError::Transport(error.to_string())),
        }
    }
}

fn exchange(device: &HidDevice, request: &[u8; REPORT_LEN]) -> Result<[u8; REPORT_LEN], VialError> {
    let mut output = [0u8; REPORT_LEN + 1];
    output[1..].copy_from_slice(request);
    for _ in 0..EXCHANGE_ATTEMPTS {
        drain(device)?;
        match device.write(&output) {
            Ok(written) if written == output.len() => {}
            Ok(written) => {
                return Err(VialError::Transport(format!(
                    "short HID write: {written} of {} bytes",
                    output.len()
                )))
            }
            Err(error) => return Err(VialError::Transport(error.to_string())),
        }
        let mut buffer = [0u8; REPORT_LEN];
        match device.read_timeout(&mut buffer, REPORT_TIMEOUT_MS) {
            Ok(0) => continue,
            Ok(read) => {
                let mut response = [0u8; REPORT_LEN];
                let take = read.min(REPORT_LEN);
                response[..take].copy_from_slice(&buffer[..take]);
                return Ok(response);
            }
            Err(error) => return Err(VialError::Transport(error.to_string())),
        }
    }
    Err(VialError::Transport(
        "the pad did not answer after 3 attempts".to_string(),
    ))
}

impl Transport for HidTransport {
    fn xfer(&mut self, req: &[u8; REPORT_LEN]) -> Result<[u8; REPORT_LEN], VialError> {
        exchange(&self.device, req)
    }
}

pub fn find_device(api: &HidApi) -> Option<DeviceInfo> {
    let mut matches: Vec<DeviceInfo> = api
        .device_list()
        .filter(|info| {
            let serial_matches = info
                .serial_number()
                .is_some_and(|serial| serial.contains(VIAL_SERIAL));
            let raw_interface = info.usage_page() == USAGE_PAGE && info.usage() == USAGE;
            let vendor_fallback = info.vendor_id() == VENDOR_ID
                && info.product_id() == PRODUCT_ID
                && info.usage_page() == 0
                && info.interface_number() == RAW_INTERFACE;
            (raw_interface && serial_matches) || vendor_fallback
        })
        .cloned()
        .collect();
    matches.sort_by(|left, right| left.path().to_bytes().cmp(right.path().to_bytes()));
    matches.into_iter().next()
}

fn permission_denied(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    matches!(
        OpenOptions::new().read(true).write(true).open(path),
        Err(error) if error.kind() == ErrorKind::PermissionDenied
    )
}

pub fn open(api: &HidApi, info: &DeviceInfo) -> Result<HidTransport, OpenError> {
    match info.open_device(api) {
        Ok(device) => Ok(HidTransport::new(device)),
        Err(error) => {
            let path = info.path().to_string_lossy();
            if permission_denied(&path) {
                Err(OpenError::PermissionDenied(format!(
                    "{path} is only accessible to root. Install a udev rule for 0xBEAF:0x0004 or adjust the device permissions."
                )))
            } else {
                Err(OpenError::Failed(error.to_string()))
            }
        }
    }
}

pub struct Opened {
    pub transport: HidTransport,
    pub name: Option<String>,
    pub path: String,
}

pub fn open_default() -> Result<Opened, String> {
    let mut api = HidApi::new().map_err(|error| error.to_string())?;
    api.refresh_devices().map_err(|error| error.to_string())?;
    let info = find_device(&api).ok_or_else(|| "no Padlet HID interface found".to_string())?;
    let name = info.product_string().map(str::to_string);
    let path = info.path().to_string_lossy().into_owned();
    let transport = open(&api, &info).map_err(|error| error.message().to_string())?;
    Ok(Opened {
        transport,
        name,
        path,
    })
}
