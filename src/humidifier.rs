use core::ops::RangeInclusive;

use driverse::relay::Relay;
use embedded_hal::digital::OutputPin;

use crate::{
    app::TickContext,
    settings::{MushclimSettings, MushclimSettingsDto},
};

#[derive(Debug, Clone)]
pub struct HumidifierSettings {
    pub threshold: RangeInclusive<u8>,
}

impl From<&MushclimSettingsDto> for HumidifierSettings {
    fn from(dto: &MushclimSettingsDto) -> Self {
        Self {
            threshold: dto.humidity_lower_bound..=dto.humidity_upper_bound,
        }
    }
}

pub(crate) struct Humidifier<P: OutputPin> {
    relay: Relay<P>,
    config: HumidifierSettings,
}

impl<P: OutputPin> Humidifier<P> {
    pub fn new(relay: Relay<P>, config: &HumidifierSettings) -> Self {
        Self {
            relay,
            config: config.clone(),
        }
    }

    /// Tick, uses live humidity measurements.
    pub fn tick(&mut self, ctx: &mut TickContext) {
        if self.pause_for_exhaust(ctx.state.exhaust) {
            return;
        }

        let humidity = ctx.measurement.normalize_hum();
        let (low, up) = (*self.config.threshold.start(), *self.config.threshold.end());
        let is_on = self.relay.is_on();

        if humidity <= low && !is_on {
            if !self.relay.is_on() {
                tracing::info!(
                    tag = "humidifier",
                    "humidity {humidity} below low bound {low}, turned humidfier on",
                );
                self.relay.on().ok();
            }
        } else if humidity >= up && is_on {
            if self.relay.is_on() {
                tracing::info!(
                    tag = "humidifier",
                    "humidity {humidity} reached upper bound {low}, turned humidfier off",
                );
                self.relay.off().ok();
            }
        }

        ctx.state.humidifier = self.relay.is_on();
    }

    fn pause_for_exhaust(&mut self, is_exhaust_on: bool) -> bool {
        if is_exhaust_on {
            if self.relay.is_on() {
                tracing::info!(
                    tag = "humidifier",
                    "paused humidifer due to exhaust being on"
                );
            }
            self.relay.off().ok();
            return true;
        }
        false
    }

    pub fn update_settings(&mut self, config: &MushclimSettings) {
        self.config = config.humidifier.clone();
    }

    pub fn is_on(&self) -> bool {
        self.relay.is_on()
    }

    pub fn off(&mut self) {
        let _ = self.relay.off();
    }
}
