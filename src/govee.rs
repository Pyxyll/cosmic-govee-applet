use serde::Deserialize;

const BASE: &str = "https://developer-api.govee.com/v1";

#[derive(Debug, Clone, Deserialize)]
pub struct Device {
    pub device: String,
    #[serde(rename = "deviceName")]
    pub device_name: String,
    pub model: String,
}

#[derive(Debug, Clone, Default)]
pub struct DeviceState {
    pub on: bool,
    pub brightness: u8,
    pub color: Option<(u8, u8, u8)>,
}

#[derive(Deserialize)]
struct DevicesResponse {
    data: DevicesData,
}
#[derive(Deserialize)]
struct DevicesData {
    devices: Vec<Device>,
}

#[derive(Deserialize)]
struct StateResponse {
    data: StateData,
}
#[derive(Deserialize)]
struct StateData {
    properties: Vec<serde_json::Value>,
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .expect("client")
}

pub async fn list_devices(api_key: String) -> Result<Vec<Device>, String> {
    let resp = client()
        .get(format!("{BASE}/devices"))
        .header("Govee-API-Key", &api_key)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let parsed: DevicesResponse = resp.json().await.map_err(|e| e.to_string())?;
    Ok(parsed.data.devices)
}

pub async fn get_state(
    api_key: String,
    device: String,
    model: String,
) -> (String, Result<DeviceState, String>) {
    let result = async {
        let resp = client()
            .get(format!("{BASE}/devices/state"))
            .query(&[("device", &device), ("model", &model)])
            .header("Govee-API-Key", &api_key)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let parsed: StateResponse = resp.json().await.map_err(|e| e.to_string())?;
        let mut state = DeviceState::default();
        for prop in parsed.data.properties {
            if let Some(power) = prop.get("powerState").and_then(|v| v.as_str()) {
                state.on = power == "on";
            }
            if let Some(b) = prop.get("brightness").and_then(|v| v.as_u64()) {
                state.brightness = b as u8;
            }
            if let Some(c) = prop.get("color") {
                let r = c.get("r").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let g = c.get("g").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let b = c.get("b").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                state.color = Some((r, g, b));
            }
        }
        Ok(state)
    }
    .await;
    (device, result)
}

pub async fn turn(
    api_key: String,
    device: String,
    model: String,
    on: bool,
) -> Result<(), String> {
    control(
        &api_key,
        &device,
        &model,
        "turn",
        serde_json::json!(if on { "on" } else { "off" }),
    )
    .await
}

pub async fn set_brightness(
    api_key: String,
    device: String,
    model: String,
    brightness: u8,
) -> Result<(), String> {
    control(
        &api_key,
        &device,
        &model,
        "brightness",
        serde_json::json!(brightness),
    )
    .await
}

pub async fn set_color(
    api_key: String,
    device: String,
    model: String,
    r: u8,
    g: u8,
    b: u8,
) -> Result<(), String> {
    control(
        &api_key,
        &device,
        &model,
        "color",
        serde_json::json!({ "r": r, "g": g, "b": b }),
    )
    .await
}

async fn control(
    api_key: &str,
    device: &str,
    model: &str,
    name: &str,
    value: serde_json::Value,
) -> Result<(), String> {
    let body = serde_json::json!({
        "device": device,
        "model": model,
        "cmd": { "name": name, "value": value }
    });
    let resp = client()
        .put(format!("{BASE}/devices/control"))
        .header("Govee-API-Key", api_key)
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    Ok(())
}
