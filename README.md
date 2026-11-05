<p align="center">
  <img src="assets/icon.png" alt="Mushclim icon" width="125">
</p>

<h1 align="center">Mushclim</h1>

<p align="center">
  <a href="https://github.com/Soulkau/mushclim/releases">
    <img src="https://img.shields.io/github/v/release/Soulkau/mushclim?include_prereleases&label=Version&color=green" alt="Latest Version">
  </a>
</p>

----

Firmware for keeping a mushroom grow tent's climate stable. It is:
* **Closed-loop**: Reads humidity, temperature and CO2, compares to setpoints, and switches actuators to match.
* **Observable**: Publishes telemetry over MQTT via [Ivy](https://github.com/Soulkau/ivy.git).

## Notice
This project is still in development, and so is [Ivy](https://github.com/Soulkau/ivy.git), which it depends on. Many features are incomplete and things will break. You also can't build it yourself yet, since some of the repos it uses are private. I'm working on it.

## Overview
Mushclim is written in Rust on top of [Embassy](https://github.com/embassy-rs/embassy), so it isn't tied to one chip. It's primarily developed and tested on the esp32c5. At a high level, it provides:
* A control loop that runs every `settings.loop_delay` seconds.
* Sensor drivers for humidity, temperature and CO2.
* Actuator switching driven by your setpoints.
* MQTT telemetry.

## Hardware

| Part      | What                                              |
|-----------|---------------------------------------------------|
| Sensor    | Sensirion STCC4, used to measure CO2, humidity and temperature, hardcoded for now          |
| Chip      | Any chip Embassy supports. Only tested on esp32c5 so far |
| Actuators | 4 relay outputs: humidifier, heater, exhaust, light |

> **Warning:** Relays may switch mains voltage. Use modules rated for your load and unplug everything before wiring.

## Configuration
Mushclim has two kinds of config: runtime settings and build-time config.

### Build-time config
Set at compile time using [confie](https://github.com/Soulkau/confie.git), a small n simple config crate of mine. It currently covers MQTT, wifi, and dev mode. See [`mushclim_example.toml`](mushclim_example.toml) for a starting point.

### Settings
These are used at runtime by the control loop and define how Mushclim behaves: humidity, temperature and CO2 bounds, the delay between ticks (`loop_delay`), and more. They can be changed over MQTT, and changes are saved to flash and restored on reboot. All durations are in seconds. The main ones:

| Field | Unit | Description |
|-------|------|-------------|
| `humidity_lower_bound` / `humidity_upper_bound` | % | Target humidity range |
| `temperature_lower_bound` / `temperature_upper_bound` | °C | Target temperature range |
| `co2ppm_lower_bound` / `co2ppm_upper_bound` | ppm | Target CO2 range |
| `exhaust_cooldown` | s | Minimum wait before the exhaust can restart |
| `exhaust_timeout` | s | Max exhaust run time before cooldown |
| `loop_delay` | s | Time between ticks |

_See [`MushclimSettingsDto`](src/settings/v1.rs) for the full list._


## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
