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
    switch: Relay<P>,
    config: HumidifierSettings,
}

impl<P: OutputPin> Humidifier<P> {
    pub fn new(switch: Relay<P>, config: &HumidifierSettings) -> Self {
        Self {
            switch,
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
        let is_on = self.switch.is_on();

        if humidity <= low && !is_on {
            if !self.switch.is_on() {
                tracing::info!(
                    tag = "humidifier",
                    "humidity {humidity} below low bound {low}, turned humidfier on",
                );
                self.switch.on().ok();
            }
        } else if humidity >= up && is_on {
            if self.switch.is_on() {
                tracing::info!(
                    tag = "humidifier",
                    "humidity {humidity} reached upper bound {low}, turned humidfier off",
                );
                self.switch.off().ok();
            }
        }

        ctx.state.humidifier = self.switch.is_on();
    }

    fn pause_for_exhaust(&mut self, is_exhaust_on: bool) -> bool {
        if is_exhaust_on {
            if self.switch.is_on() {
                tracing::info!(
                    tag = "humidifier",
                    "paused humidifer due to exhaust being on"
                );
            }
            self.switch.off().ok();
            return true;
        }
        false
    }

    pub fn update_settings(&mut self, config: &MushclimSettings) {
        self.config = config.humidifier.clone();
    }

    pub fn off(&mut self) {
        let _ = self.switch.off();
    }
}
