use driverse::{relay::Relay, stcc4::Stcc4};
use embassy_futures::select::{Either, select};
use embassy_time::{Duration, Ticker, Timer};
use embedded_hal::digital::OutputPin;
use embedded_hal_async::{delay::DelayNs, i2c::I2c};
use embedded_storage::nor_flash::NorFlash;
use ivy::{
    codecs::Json,
    flash::storage::{FlashStorage, StorageError, StorageKey},
    logger::ResultExt,
    mqtt::{SizedMqttHandle, subscription::Subscription},
};

use crate::{
    MushclimStatus,
    exhaust::Exhaust,
    heater::Heater,
    humidifier::Humidifier,
    measurements::{Measurement, MeasurementError, MeasurementManager},
    settings::{MushclimSettings, MushclimSettingsDto, StoredSettings},
    topics,
};

const SETTINGS_KEY: StorageKey = StorageKey::new(101);

pub const MUSHCLIM_MQTT_PAYLOAD: usize = 512;

pub type MushclimMqttHandle = SizedMqttHandle<MUSHCLIM_MQTT_PAYLOAD>;

macro_rules! create_relay {
    ($pin:expr) => {
        Relay::new($pin, driverse::relay::ActiveLevel::Low, false).unwrap()
    };
}

/// Used by chips to provide support for mushclim.
pub trait MushclimPlatform {
    type ExhaustPin: OutputPin;
    type LightPin: OutputPin;
    type HeaterPin: OutputPin;
    type HumidifierPin: OutputPin;
    // Persistent(nvs) flash region
    type NvsStorage: NorFlash + 'static;
    // Stcc4
    type Sensor: I2c;
    type Delay: DelayNs;
}

pub struct MushclimPins<P: MushclimPlatform> {
    pub exhaust: P::ExhaustPin,
    pub light: P::LightPin,
    pub heater: P::HeaterPin,
    pub humidifier: P::HumidifierPin,
    pub sensor: P::Sensor,
    pub delay: P::Delay,
}

pub struct MushclimApp<P: MushclimPlatform> {
    measurement_manager: MeasurementManager<P::Sensor, P::Delay>,
    exhaust: Exhaust<P::ExhaustPin>,
    config: MushclimSettings,
    lights: Relay<P::LightPin>,
    humidifier: Humidifier<P::HumidifierPin>,
    heater: Heater<P::HeaterPin>,
    settings_sub: Subscription<MushclimSettingsDto>,
    mqtt_handle: MushclimMqttHandle,
    storage: FlashStorage<P::NvsStorage>,
}

#[derive(Clone, Copy)]
pub(crate) struct State {
    pub exhaust: bool,
    pub humidifier: bool,
    pub heater: bool,
}

pub(crate) struct TickContext<'a> {
    pub measurement: &'a Measurement,
    pub state: State,
}

impl<P: MushclimPlatform> MushclimApp<P> {
    pub async fn init(
        pins: MushclimPins<P>,
        storage: FlashStorage<P::NvsStorage>,
        mqtt_handle: MushclimMqttHandle,
        settings_sub: Subscription<MushclimSettingsDto>,
    ) -> Self {
        let config = Self::load_settings(&storage).await;

        tracing::info!(
            tag = "app",
            "mushclim v{} initilized",
            env!("CARGO_PKG_VERSION"),
        );

        Self {
            measurement_manager: MeasurementManager::new(Stcc4::new(pins.sensor, pins.delay)),
            exhaust: Exhaust::new(create_relay!(pins.exhaust), &config.exhaust),
            lights: create_relay!(pins.light),
            humidifier: Humidifier::new(create_relay!(pins.humidifier), &config.humidifier),
            heater: Heater::new(create_relay!(pins.heater), &config.heater),
            config,
            settings_sub,
            mqtt_handle,
            storage,
        }
    }

    async fn load_settings(storage: &FlashStorage<P::NvsStorage>) -> MushclimSettings {
        tracing::info!(tag = "app", "loading settings from flash");

        let settings = match storage.get::<StoredSettings>(SETTINGS_KEY).await {
            Ok(Some(s)) => s,
            Ok(None) => StoredSettings::default(),
            Err(StorageError::Decode(e)) => {
                tracing::error!(tag = "app", "error decoding settings: {e}");
                StoredSettings::default()
            }
            Err(e) => {
                tracing::error!(
                    tag = "app",
                    "flash error occured while loading settings: {e}"
                );
                StoredSettings::default()
            }
        };

        tracing::info!(
            tag = "app",
            "loaded settings (created: {})",
            settings.created
        );

        let settings_dto = if !settings.is_latest() {
            let settings_dto = settings.into_latest();
            storage
                .set(SETTINGS_KEY, &settings_dto)
                .await
                .ok_logged_ctx("app", "failed to save updated setting version");
            tracing::info!(tag = "app", "updated settings to new version");
            settings_dto
        } else {
            settings.into_latest()
        };

        settings_dto.as_local()
    }

    pub async fn run(&mut self) -> ! {
        self.lights.on().ok();

        tracing::info!(tag = "app", "starting sensor calibration");
        self.measurement_manager.init().await;
        tracing::info!(tag = "app", "finished sensor calibration");
        let mut ticker = Ticker::every(self.config.loop_delay);

        loop {
            self.tick_step().await;

            // Wait for either the next timer tick or an incoming config update
            match select(ticker.next(), self.settings_sub.next()).await {
                Either::First(_) => {
                    // Timer expired normally, loop around for next tick
                }
                Either::Second(settings_dto) => {
                    tracing::info!(tag = "app", "settings update received");
                    self.update_settings(settings_dto.as_local()).await;
                    self.storage
                        .set(SETTINGS_KEY, &settings_dto)
                        .await
                        .ok_logged("app");
                    ticker = Ticker::every(self.config.loop_delay);
                    tracing::info!(tag = "app", "settings update applied");
                }
            }
        }
    }
    /// Update settings for each controller
    async fn update_settings(&mut self, config: MushclimSettings) {
        self.config = config;
        self.exhaust.update_settings(&self.config);
        self.humidifier.update_settings(&self.config);
        self.heater.update_settings(&self.config);
    }
    ///Crates `State` using current controllers states
    fn create_state(&self) -> State {
        State {
            exhaust: self.exhaust.is_on(),
            humidifier: self.humidifier.is_on(),
            heater: self.heater.is_on(),
        }
    }

    ///Tick app single time.
    ///
    /// NOTE: Order matters here.
    ///
    /// Each controller can change `ctx.state`, and the ones ticked after it see that change.
    /// So if the heater needs to know whether the exhaust is on, tick the exhaust first.
    async fn tick_step(&mut self) {
        match self.acquire_measurement().await {
            Some(measurements) => {
                let mut ctx = TickContext {
                    measurement: &measurements,
                    state: self.create_state(),
                };
                self.heater.tick(&mut ctx);
                self.exhaust.tick(&mut ctx);
                self.humidifier.tick(&mut ctx);
                self.log_app_state(&mut ctx).await;
            }
            None => {
                tracing::warn!(tag = "app", "failed to get measurements");
                self.sensor_failure_mode().await;
            }
        }

        tracing::info!(tag = "ping", "ok");
    }

    /// Attempts to get measurement, will retry `config.retry_count` times, before giving up.
    async fn acquire_measurement(&mut self) -> Option<Measurement> {
        let retry_delay = Duration::from_secs(3);
        for attempt in 1..=self.config.retry_count {
            match self.measurement_manager.measure().await {
                Ok(stats) => {
                    return Some(stats);
                }
                Err(MeasurementError::Sensor) => {
                    tracing::warn!(
                        tag = "app",
                        "hardware read error on attempt {}. Retrying...",
                        attempt
                    );
                    Timer::after(retry_delay).await;
                }
                Err(MeasurementError::Crc) => {
                    tracing::warn!(
                        tag = "app",
                        "sensor crc mismatch {}. Retrying shortly.",
                        attempt
                    );
                    Timer::after(retry_delay).await;
                }
            }
        }
        None
    }

    async fn sensor_failure_mode(&mut self) {
        self.exhaust.off();
        self.humidifier.off();
        self.heater.off();
        tracing::error!(tag = "fatal", "sensor failed");
        loop {
            Timer::after(self.config.loop_delay).await;
            if self.measurement_manager.measure().await.is_ok() {
                tracing::info!(tag = "app", "sensor recovered");
                break;
            }
        }
    }

    async fn log_app_state<'a>(&self, ctx: &mut TickContext<'a>) {
        let stats = MushclimStatus {
            temperature: ctx.measurement.normalize_temp(),
            humidity: ctx.measurement.normalize_hum(),
            co2ppm: ctx.measurement.co2_ppm,
            exhaust_on: ctx.state.exhaust,
            humidifier_on: ctx.state.humidifier,
            heater_on: ctx.state.heater,
        };
        tracing::debug!(
            tag = "app",
            "temp: {}°C, humidity: {}% humidifier: {}, heater: {}, exhaust: {}",
            stats.temperature,
            stats.humidity,
            stats.humidifier_on,
            stats.heater_on,
            self.exhaust.state_log()
        );
        self.mqtt_handle
            .publish::<Json>(topics::STATE, stats)
            .await
            .ok();
    }
}
