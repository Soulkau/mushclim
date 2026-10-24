use core::ops::RangeInclusive;

use driverse::relay::Relay;
use embedded_hal::digital::OutputPin;

use crate::{
    app::TickContext,
    settings::{MushclimSettings, MushclimSettingsDto},
};

#[derive(Debug, Clone)]
pub struct HeaterSettings {
    pub threshold: RangeInclusive<i8>,
}

impl From<&MushclimSettingsDto> for HeaterSettings {
    fn from(dto: &MushclimSettingsDto) -> Self {
        Self {
            threshold: dto.temperature_lower_bound..=dto.temperature_upper_bound,
        }
    }
}

pub(crate) struct Heater<P: OutputPin> {
    relay: Relay<P>,
    config: HeaterSettings,
}

impl<P: OutputPin> Heater<P> {
    pub fn new(relay: Relay<P>, config: &HeaterSettings) -> Self {
        Self {
            relay,
            config: config.clone(),
        }
    }

    /// Tick, uses live temperature measurements. Can't be interrupted (no exhaust pause) —
    /// just runs until bounds are met.
    pub fn tick(&mut self, ctx: &mut TickContext) {
        let temp = ctx.measurement.normalize_temp();
        let (low, up) = (*self.config.threshold.start(), *self.config.threshold.end());
        let is_on = self.relay.is_on();

        if temp <= low && !is_on {
            tracing::info!(
                tag = "heater",
                "temp {temp} reached low bound {low}, turned heater on"
            );
            self.relay.on().ok();
        } else if temp >= up && is_on {
            tracing::info!(
                tag = "heater",
                "temp {temp} reached upper bound {up}, turned heater off"
            );
            self.relay.off().ok();
        }
        ctx.state.heater = self.relay.is_on();
    }

    pub fn update_settings(&mut self, config: &MushclimSettings) {
        self.config = config.heater.clone();
    }

    pub fn is_on(&self) -> bool {
        self.relay.is_on()
    }

    pub fn off(&mut self) {
        let _ = self.relay.off();
    }
}
