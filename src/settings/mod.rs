use embassy_time::Duration;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::{
    exhaust::ExhaustSettings, heater::HeaterSettings, humidifier::HumidifierSettings,
    settings::v1::MushclimSettingsDtoV1,
};

const ZERO: Timestamp = Timestamp::constant(-62_167_219_200, 0);

mod v1;

/// Config structure that is used across whole app.
///
/// IMPORTANT: All durations are in seconds.
#[derive(Debug)]
pub struct MushclimSettings {
    pub humidifier: HumidifierSettings,
    pub exhaust: ExhaustSettings,
    pub heater: HeaterSettings,
    pub loop_delay: Duration,
    pub retry_count: usize,
}

/// Always uses latest dto version
pub type MushclimSettingsDto = v1::MushclimSettingsDtoV1;

/// Only implements default for latest settings version
impl Default for MushclimSettingsDto {
    fn default() -> Self {
        Self {
            created: ZERO,
            humidity_lower_bound: 86,
            humidity_upper_bound: 90,
            temperature_lower_bound: 18,
            temperature_upper_bound: 21,
            retry_count: 10,
            max_temp_delta: 9,
            max_humidity_delta: 30,
            calibration_samples: 10,
            co2ppm_lower_bound: 700,
            co2ppm_upper_bound: 1000,
            exhaust_cooldown: 5 * 60,
            exhaust_timeout: 60 * 3,
            loop_delay: 30,
        }
    }
}
/// Converts latest config version into `MushclimSettings`
impl MushclimSettingsDto {
    /// Converts the DTO into the actual runtime `MushclimSettings`.
    pub fn as_local(&self) -> MushclimSettings {
        MushclimSettings {
            heater: self.into(),
            humidifier: self.into(),
            exhaust: self.into(),
            loop_delay: Duration::from_secs(self.loop_delay),
            retry_count: self.retry_count as usize,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Versioned {
    V1(MushclimSettingsDtoV1),
}

impl Versioned {
    fn from_latest(dto: MushclimSettingsDto) -> Self {
        Versioned::V1(dto)
    }

    fn into_latest(self) -> MushclimSettingsDto {
        match self {
            Versioned::V1(v) => v,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct SettingsUpdate {
    created: Timestamp,
    pub settings: MushclimSettingsDto,
}

impl SettingsUpdate {
    pub(crate) fn into_stored(self) -> StoredSettings {
        StoredSettings {
            created: self.created,
            inner: Versioned::from_latest(self.settings),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct StoredSettings {
    pub created: Timestamp,
    inner: Versioned,
}

impl StoredSettings {
    pub fn is_latest(&self) -> bool {
        matches!(self.inner, Versioned::V1(..))
    }

    pub fn into_latest(self) -> MushclimSettingsDto {
        self.inner.into_latest()
    }
}

impl Default for StoredSettings {
    fn default() -> Self {
        Self {
            created: ZERO,
            inner: Versioned::from_latest(MushclimSettingsDto::default()),
        }
    }
}
