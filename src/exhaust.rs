use crate::{
    app::TickContext,
    measurements::Measurement,
    settings::{MushclimSettings, MushclimSettingsDto},
    timer::{DueTimer, DurationExts},
};
use core::{fmt::Write, ops::RangeInclusive};
use driverse::relay::Relay;
use embassy_time::Duration;
use embedded_hal::digital::OutputPin;
use heapless::String;

#[derive(Debug, Clone)]
pub struct ExhaustSettings {
    pub co2pmm_treshold: RangeInclusive<u16>,
    pub exhaust_cooldown: Duration,
    pub exhaust_timeout: Duration,
}

impl From<&MushclimSettingsDto> for ExhaustSettings {
    fn from(dto: &MushclimSettingsDto) -> Self {
        Self {
            co2pmm_treshold: dto.co2ppm_lower_bound..=dto.co2ppm_upper_bound,
            exhaust_cooldown: Duration::from_secs(dto.exhaust_cooldown),
            exhaust_timeout: Duration::from_secs(dto.exhaust_timeout),
        }
    }
}

#[derive(Default)]
enum ExhaustState {
    /// Default state, meanwhile co2ppm >= upper treshold.
    #[default]
    Idle,
    /// Exhaust is running until either timer ends or co2ppm <= lower treshold.
    Running(DueTimer),
    /// If timeout timer hits while running, this is cooldown state, to avoid instant turning of (because timeout means that fan was not able to achieve co2ppm <= lower treshold)
    Cooldown(DueTimer),
}

impl ExhaustState {
    /// Refreshes exhaust state using measurements.
    pub fn refresh(
        &mut self,
        measurement: &Measurement,
        config: &ExhaustSettings,
        ctx: &TickContext,
    ) -> bool {
        let co2 = measurement.co2_ppm;
        let over = co2 >= *config.co2pmm_treshold.end();
        let under = co2 <= *config.co2pmm_treshold.start();
        let hard_limit = config.co2pmm_treshold.end() + 150; //150 is safe-ish margin for co2 to grow over the limit
        let prevent_run = ctx.state.heater && ctx.state.humidifier && co2 < hard_limit;

        match self {
            //If state is idle and co2 is over or above treshold run exhaust with timeout
            ExhaustState::Idle => {
                if over && !prevent_run {
                    *self = ExhaustState::Running(DueTimer::new(config.exhaust_timeout));
                    tracing::info!(
                        tag = "exhaust",
                        "switched to running, co2 over threshold {co2}"
                    );
                    true
                } else {
                    tracing::debug!(tag = "exhaust", " staying off");
                    false
                }
            }
            // If state is running, check if timeout has passed OR co2ppm has hit the low treshould bound
            ExhaustState::Running(timer) => {
                if timer.due() || under {
                    tracing::info!(
                        tag = "exhaust",
                        "cycle finished running, going on cooldown, co2 {co2}",
                    );
                    *self = ExhaustState::Cooldown(DueTimer::new(config.exhaust_cooldown));
                    false
                } else {
                    tracing::debug!(tag = "exhaust", "running, staying on");
                    true
                }
            }
            //If exhaust is on cooldown, check whether it has passed and rerefresh.
            ExhaustState::Cooldown(timer) => {
                if timer.due() {
                    tracing::debug!(
                        tag = "exhaust",
                        "cooldown finished, switched to idle, re-refreshing"
                    );
                    *self = ExhaustState::Idle;
                    self.refresh(measurement, config, ctx) //Rerefresh as cooldown has passed and co2ppm maybe over the high treshold
                } else {
                    tracing::debug!(tag = "exhaust", "cooldown, waiting");
                    false
                }
            }
        }
    }

    pub fn as_log(&self) -> String<32> {
        let mut buf = String::new();
        match self {
            ExhaustState::Idle => {
                let _ = write!(buf, "Idle");
            }
            ExhaustState::Running(timer) => {
                let _ = write!(
                    buf,
                    "Running (due: {})",
                    timer.time_remaining().pretty_string()
                );
            }
            ExhaustState::Cooldown(timer) => {
                let _ = write!(
                    buf,
                    "Cooldown (due: {})",
                    timer.time_remaining().pretty_string()
                );
            }
        }

        buf
    }
}

pub(crate) struct Exhaust<P: OutputPin> {
    relay: Relay<P>,
    exhaust_config: ExhaustSettings,
    state: ExhaustState,
}

impl<P: OutputPin> Exhaust<P> {
    pub fn new(relay: Relay<P>, config: &ExhaustSettings) -> Self {
        Self {
            relay,
            exhaust_config: config.clone(),
            state: ExhaustState::default(),
        }
    }

    pub fn tick(&mut self, ctx: &mut TickContext) {
        let should_be_on = self
            .state
            .refresh(ctx.measurement, &self.exhaust_config, &ctx);
        ctx.state.exhaust = self.switch(should_be_on);
    }

    fn switch(&mut self, on: bool) -> bool {
        let is_on = self.relay.is_on();
        if on && !is_on {
            self.relay.on().ok();
            tracing::debug!(tag = "exhaust", "turned on");
        } else if !on && is_on {
            self.relay.off().ok();
            tracing::debug!(tag = "exhaust", "turned off");
        }
        on
    }

    pub fn is_on(&self) -> bool {
        self.relay.is_on()
    }
    /// Turns off and resets state of exhaust
    pub fn reset(&mut self) {
        self.state = ExhaustState::Idle;
        self.switch(false);
    }

    pub fn update_settings(&mut self, config: &MushclimSettings) {
        self.exhaust_config = config.exhaust.clone();
    }

    pub fn state_log(&self) -> String<32> {
        self.state.as_log()
    }
}
