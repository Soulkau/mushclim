use alloc::string::ToString;
use embassy_time::Timer;
use esp_radio::wifi::{Config, WifiController, sta::StationConfig};
use mushclim::ivy::wifi::WifiCredentials;

#[embassy_executor::task]
pub async fn wifi_task(mut controller: WifiController<'static>, creds: WifiCredentials) {
    tracing::debug!(tag = "wifi", "starting wifi task");

    let client_config = Config::Station(
        StationConfig::default()
            .with_ssid(creds.ssid.to_string())
            .with_password(creds.password.to_string()),
    );

    if let Err(e) = controller.set_config(&client_config) {
        tracing::warn!(tag = "wifi", "failed to set config {e:?}");
        return;
    }

    loop {
        tracing::debug!(tag = "wifi", "connecting");
        match controller.connect_async().await {
            Ok(_) => {
                tracing::debug!(tag = "wifi", "connected to wifi");
                // Hang here until hardware reports disconnection
                let _ = controller.wait_for_disconnect_async().await;
                tracing::error!(tag = "wifi", "connection lost");
            }
            Err(e) => {
                tracing::warn!(tag = "wifi", "connection attempt failed {e:?}");
            }
        }

        tracing::debug!(tag = "wifi", "waiting 15s before reconnecting");
        Timer::after_secs(15).await;
    }
}
