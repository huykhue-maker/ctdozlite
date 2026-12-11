//! Local performance policy. Hardware observations do not alter Windows settings.

use serde::{Deserialize, Serialize};

const MIB: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Eco,
    #[default]
    Balanced,
    Performance,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hardware {
    pub logical_processors: Option<usize>,
    pub total_memory_bytes: Option<u64>,
    pub memory_load_percent: Option<u32>,
    pub on_ac: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub texture_bytes: u64,
    pub animate: bool,
    pub faster_transitions: bool,
}

impl Profile {
    pub fn policy(self, hardware: Hardware) -> Policy {
        let memory_pressure = hardware.memory_load_percent.is_some_and(|load| load >= 90);
        let texture_bytes = if memory_pressure {
            8 * MIB
        } else if self == Self::Eco {
            12 * MIB
        } else {
            24 * MIB
        };
        Policy {
            texture_bytes,
            animate: self != Self::Eco,
            faster_transitions: self == Self::Performance && hardware.on_ac == Some(true),
        }
    }
}

impl Hardware {
    pub fn read() -> Self {
        let mut hardware = Self::default();
        hardware.logical_processors = std::thread::available_parallelism().ok().map(usize::from);
        hardware.read_platform();
        hardware
    }

    #[cfg(not(windows))]
    fn read_platform(&mut self) {}

    #[cfg(windows)]
    fn read_platform(&mut self) {
        use windows_sys::Win32::System::{
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        };
        let mut memory = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        let mut power = SYSTEM_POWER_STATUS::default();

        // SAFETY: Each call writes into its initialized, correctly sized output struct.
        unsafe {
            if GlobalMemoryStatusEx(&mut memory) != 0 {
                self.total_memory_bytes = Some(memory.ullTotalPhys);
                self.memory_load_percent = Some(memory.dwMemoryLoad);
            }
            if GetSystemPowerStatus(&mut power) != 0 {
                self.on_ac = match power.ACLineStatus {
                    0 => Some(false),
                    1 => Some(true),
                    _ => None,
                };
            }
        }
    }
}
