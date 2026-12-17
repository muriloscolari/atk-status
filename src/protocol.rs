use hidapi::{DeviceInfo, HidApi, HidDevice};

pub const ATK_VID: u16 = 0x373B;
pub const COMPX_USAGE_PAGE: u16 = 0xFF02;
pub const COMPX_USAGE: u16 = 0x0002;
pub const REPORT_ID: u8 = 0x08;
pub const IGNORE_REPORT_ID: u8 = 0x0D;

/// Known ATK A9 Ultra Max 2.0 & 8K Nano Dongle PIDs.
pub const KNOWN_MOUSE_PIDS: &[u16] = &[
    0x11FE, // 8K Nano Dongle-L
    0x11DD, // ATK A9 Ultra Max 2.0 (3395U, wired)
    0x11F2, // ATK A9 Ultra Max 2.0 Tri-Mode (3395U)
    0x126F, // ATK A9 Ultra Max 2.0 (3950U)
    0x1270, // ATK A9 Ultra Max 2.0 Tri-Mode (3950U)
];

pub const DONGLE_PIDS: &[u16] = &[0x11FE];

pub const CMD_GET_ONLINE: u8 = 0x03;
pub const CMD_GET_BATTERY: u8 = 0x04;
pub const CMD_REPORT_STATUS: u8 = 0x0A;
pub const CMD_GET_CURRENT_CONFIG: u8 = 0x0E;
pub const CMD_SET_CURRENT_CONFIG: u8 = 0x0F;

#[allow(dead_code)]
pub const STATUS_FLAG_DPI: u8 = 0x01;
#[allow(dead_code)]
pub const STATUS_FLAG_POLL_RATE: u8 = 0x02;
pub const STATUS_FLAG_PROFILE: u8 = 0x04;
pub const STATUS_FLAG_BATTERY: u8 = 0x40;

pub const BASE_OFFSET: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionMode {
    WirelessDongle,
    WiredUsb,
}

impl ConnectionMode {
    pub fn label(self) -> &'static str {
        self.label_for(crate::i18n::detect_system_lang())
    }

    pub fn label_for(self, lang: crate::i18n::Lang) -> &'static str {
        match (lang, self) {
            (crate::i18n::Lang::Pt, Self::WirelessDongle) => "Sem fio (2.4G)",
            (crate::i18n::Lang::En, Self::WirelessDongle) => "Wireless (2.4G)",
            (crate::i18n::Lang::Pt, Self::WiredUsb) => "Cabo USB",
            (crate::i18n::Lang::En, Self::WiredUsb) => "Wired USB",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryInfo {
    pub level: u8,
    pub charging: bool,
    pub voltage_mv: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MouseState {
    pub connected: bool,
    pub online: bool,
    pub connection_mode: Option<ConnectionMode>,
    pub device_name: String,
    pub pid: u16,
    pub profile: Option<u8>,
    pub battery: Option<BatteryInfo>,
    pub active_auto_app: Option<String>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct PendingEvents {
    pub profile_changed: bool,
    pub battery_changed: bool,
}

impl PendingEvents {
    pub fn merge_status_mask(&mut self, mask: u8) {
        if (mask & STATUS_FLAG_PROFILE) != 0 {
            self.profile_changed = true;
        }
        if (mask & STATUS_FLAG_BATTERY) != 0 {
            self.battery_changed = true;
        }
    }
}

pub fn build_packet(cmd: u8, data_len: u8, data: &[u8]) -> [u8; 17] {
    let mut buf = [0u8; 17];
    buf[0] = REPORT_ID;
    buf[1] = cmd;
    buf[5] = data_len;

    let copy_len = data.len().min(10);
    buf[6..6 + copy_len].copy_from_slice(&data[..copy_len]);

    let payload_sum: u32 = buf[1..16].iter().map(|&b| b as u32).sum();
    let checksum = (0x55i32 - ((REPORT_ID as u32 + payload_sum) & 0xFF) as i32) & 0xFF;
    buf[16] = checksum as u8;
    buf
}

pub fn strip_report_id(raw: &[u8]) -> Option<&[u8]> {
    if raw.is_empty() {
        return None;
    }
    if raw[0] == REPORT_ID && raw.len() >= 17 {
        Some(&raw[1..17])
    } else if raw[0] == IGNORE_REPORT_ID {
        None
    } else if raw.len() == 16 {
        Some(raw)
    } else {
        None
    }
}

fn is_candidate_mouse(info: &DeviceInfo, custom_pids: &[u16]) -> bool {
    if info.vendor_id() != ATK_VID {
        return false;
    }
    let pid = info.product_id();
    let pid_known = KNOWN_MOUSE_PIDS.contains(&pid) || custom_pids.contains(&pid);
    if pid_known {
        return true;
    }
    // Fallback for other ATK mice using COMPX vendor interface, avoiding keyboards (e.g. MAD60)
    let product = info.product_string().unwrap_or("").to_ascii_lowercase();
    info.usage_page() == COMPX_USAGE_PAGE
        && info.usage() == COMPX_USAGE
        && product.contains("mouse")
}

pub struct AtkDevice {
    dev: HidDevice,
    pub pid: u16,
    pub product_name: String,
    pub connection_mode: ConnectionMode,
}

impl AtkDevice {
    pub fn open(api: &HidApi, custom_pids: &[u16]) -> Option<Self> {
        let mut candidates: Vec<&DeviceInfo> = api
            .device_list()
            .filter(|d| is_candidate_mouse(d, custom_pids))
            .collect();

        // Prefer exact COMPX usage_page + usage match first.
        candidates.sort_by_key(|d| {
            let exact_usage = d.usage_page() == COMPX_USAGE_PAGE && d.usage() == COMPX_USAGE;
            let known_pid = KNOWN_MOUSE_PIDS.contains(&d.product_id());
            (!exact_usage, !known_pid, d.interface_number())
        });

        for info in candidates {
            // If usage_page is populated (both Windows and modern Linux hidraw), enforce COMPX collection.
            if info.usage_page() != 0
                && (info.usage_page() != COMPX_USAGE_PAGE || info.usage() != COMPX_USAGE)
            {
                continue;
            }
            if let Ok(dev) = info.open_device(api) {
                let pid = info.product_id();
                let product_name = info
                    .product_string()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("ATK Device (0x{pid:04X})"));
                let connection_mode = if DONGLE_PIDS.contains(&pid) {
                    ConnectionMode::WirelessDongle
                } else {
                    ConnectionMode::WiredUsb
                };
                return Some(Self {
                    dev,
                    pid,
                    product_name,
                    connection_mode,
                });
            }
        }
        None
    }

    fn send_and_wait(
        &self,
        cmd: u8,
        data_len: u8,
        data: &[u8],
        pending: &mut PendingEvents,
    ) -> Result<[u8; 16], String> {
        let pkt = build_packet(cmd, data_len, data);
        self.dev.write(&pkt).map_err(|e| format!("HID write: {e}"))?;

        let mut buf = [0u8; 64];
        for _ in 0..10 {
            let n = self
                .dev
                .read_timeout(&mut buf, 150)
                .map_err(|e| format!("HID read: {e}"))?;
            if n == 0 {
                continue;
            }
            if let Some(payload) = strip_report_id(&buf[..n]) {
                if payload[0] == CMD_REPORT_STATUS {
                    pending.merge_status_mask(payload[BASE_OFFSET]);
                    continue;
                }
                if payload[0] == cmd {
                    let mut out = [0u8; 16];
                    out.copy_from_slice(payload);
                    return Ok(out);
                }
            }
        }
        Err(format!("Timeout waiting for command 0x{cmd:02X}"))
    }

    pub fn query_online(&self, pending: &mut PendingEvents) -> Result<bool, String> {
        let res = self.send_and_wait(CMD_GET_ONLINE, 0, &[], pending)?;
        if res[1] != 0x00 {
            return Err(format!("GetOnline status=0x{:02X}", res[1]));
        }
        Ok(res[BASE_OFFSET] == 1)
    }

    pub fn query_current_profile(&self, pending: &mut PendingEvents) -> Result<u8, String> {
        let res = self.send_and_wait(CMD_GET_CURRENT_CONFIG, 0, &[], pending)?;
        if res[1] != 0x00 {
            return Err(format!("GetCurrentConfig status=0x{:02X}", res[1]));
        }
        Ok(res[BASE_OFFSET])
    }

    pub fn set_current_profile(
        &self,
        profile_idx: u8,
        pending: &mut PendingEvents,
    ) -> Result<(), String> {
        let res = self.send_and_wait(CMD_SET_CURRENT_CONFIG, 1, &[profile_idx], pending)?;
        if res[1] != 0x00 {
            return Err(format!("SetCurrentConfig status=0x{:02X}", res[1]));
        }
        Ok(())
    }

    pub fn query_battery(&self, pending: &mut PendingEvents) -> Result<BatteryInfo, String> {
        let res = self.send_and_wait(CMD_GET_BATTERY, 0, &[], pending)?;
        if res[1] != 0x00 {
            return Err(format!("GetBattery status=0x{:02X}", res[1]));
        }
        let level = res[BASE_OFFSET].min(100);
        let charging = res[BASE_OFFSET + 1] != 0;
        let voltage_mv = u16::from_be_bytes([res[BASE_OFFSET + 2], res[BASE_OFFSET + 3]]);
        Ok(BatteryInfo {
            level,
            charging,
            voltage_mv,
        })
    }

    pub fn read_event(&self, timeout_ms: i32) -> Result<Option<PendingEvents>, String> {
        let mut buf = [0u8; 64];
        let n = self
            .dev
            .read_timeout(&mut buf, timeout_ms)
            .map_err(|e| format!("HID read: {e}"))?;
        if n == 0 {
            return Ok(None);
        }
        if let Some(payload) = strip_report_id(&buf[..n]) {
            if payload[0] == CMD_REPORT_STATUS {
                let mut ev = PendingEvents::default();
                ev.merge_status_mask(payload[BASE_OFFSET]);
                return Ok(Some(ev));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_matches_spec_for_get_current_config() {
        let pkt = build_packet(CMD_GET_CURRENT_CONFIG, 0, &[]);
        assert_eq!(pkt[0], 0x08);
        assert_eq!(pkt[1], 0x0E);
        assert_eq!(pkt[16], 0x3F);
    }

    #[test]
    fn strip_report_id_handles_08_and_0d() {
        let mut raw = [0u8; 17];
        raw[0] = 0x08;
        raw[1] = 0x04;
        assert_eq!(strip_report_id(&raw).unwrap()[0], 0x04);

        raw[0] = 0x0D;
        assert!(strip_report_id(&raw).is_none());
    }
}
