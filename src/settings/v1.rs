use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// Dto of `MushclimSettings`.
/// As `MushclimSettings` uses embassy and other local types for ergonomics, so it cannot be serialized easily.
///
/// NOTE: All of duration values in config use seconds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MushclimSettingsDtoV1 {
    /// Time at which settings were created, if it is default config, it will be `ZERO`
    pub created: Timestamp,
    /// Lower bound of humidity threshold, e.g. 86%
    pub humidity_lower_bound: u8,
    /// Upper bound of humidity threshold, e.g. 90%
    pub humidity_upper_bound: u8,
    /// Maximum temperature delta over single tick
    pub max_temp_delta: u16,
    /// Maximum humidity delta over single tick
    pub max_humidity_delta: u16,
    /// Number of calibration samples
    pub calibration_samples: usize,
    /// Lower bound of CO2 ppm threshold
    pub co2ppm_lower_bound: u16,
    /// Upper bound of CO2 ppm threshold
    pub co2ppm_upper_bound: u16,
    /// Minimum time to wait before the exhaust fan can be turned on again after being turned off
    pub exhaust_cooldown: u64,
    /// Maximum time for exhaust to work, trying to hit co2ppm_lower_bound before going into cooldown.
    pub exhaust_timeout: u64,
    /// Lower bound of temperature threshold
    pub temperature_lower_bound: i8,
    /// Upper bound of temperature threshold
    pub temperature_upper_bound: i8,
    /// Tick/loop frequency
    pub loop_delay: u64,
    /// Retry count on any error
    pub retry_count: u16,
}
