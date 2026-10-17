#![no_std]

use serde::{Deserialize, Serialize};

pub mod app;
pub mod exhaust;
mod heater;
mod humidifier;
mod measurements;
pub mod settings;
mod timer;
extern crate alloc;

pub use ivy;

#[derive(Deserialize)]
struct MushclimConfig {
    pub dev: bool,
}

pub mod configs {
    use ivy::{mqtt::MqttConfig, wifi::WifiCredentials};

    use super::MushclimConfig;

    confie::load!("./muhsclim.toml", {
        mqtt: MqttConfig,
        wifi: WifiCredentials,
        mushclim: MushclimConfig
    });
}

pub mod topics {
    use crate::configs;

    const PREFIX: &str = if configs::MUSHCLIM.dev { "dev/" } else { "" };

    macro_rules! topic {
        ($t:expr) => {
            const_format::concatcp!(PREFIX, $t)
        };
    }

    pub const STATUS: &str = topic!("mushclim/state");
    pub const SETTINGS: &str = topic!("mushclim/settings");
    pub const LOGS: &str = topic!("mushclim/logs");
}

#[derive(Debug, Serialize)]
pub struct MushclimStatus {
    pub temperature: i16,
    pub humidity: u16,
    pub co2ppm: u16,
    pub humidifier_on: bool,
    pub exhaust_on: bool,
    pub heater_on: bool,
}

pub const METRIC_SNAPSHOT_AMOUNT: usize = 10;
