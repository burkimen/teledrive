//! Interface to the background gateway.
//!
//! The window never owns the engine. Every command is a thin HTTP call so the
//! session can outlive the process that draws the UI.

use serde_json::{json, Value};

pub struct GatewayClient {
    port: u16,
    token: String,
}

impl GatewayClient {
    /// Reads the port and token written by `gateway run`.
    pub fn discover() -> Option<Self> {
        let config = crate::gateway::read_config()?;
        let port = config.get("port")?.as_u64()? as u16;
        let token = config.get("token")?.as_str()?.to_string();
        Some(GatewayClient { port, token })
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{}", self.port, path)
    }

    pub fn get(&self, path: &str) -> Result<Value, String> {
        let response = ureq::get(&self.url(path))
            .set("x-teledrive-token", &self.token)
            .timeout(std::time::Duration::from_secs(30))
            .call()
            .map_err(|error| format!("Gateway bağlantısı kurulamadı: {}", error))?;
        response.into_json::<Value>().map_err(|error| error.to_string())
    }

    pub fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        let response = ureq::post(&self.url(path))
            .set("x-teledrive-token", &self.token)
            .timeout(std::time::Duration::from_secs(180))
            .send_json(body)
            .map_err(|error| format!("Gateway bağlantısı kurulamadı: {}", error))?;
        response.into_json::<Value>().map_err(|error| error.to_string())
    }
}

/// Common unpack: a gateway answer carries either `value` or `error`.
pub fn unpack(answer: Value) -> Result<Value, String> {
    if answer.get("ok").and_then(|flag| flag.as_bool()).unwrap_or(false) {
        Ok(answer.get("value").cloned().unwrap_or(Value::Null))
    } else {
        Err(answer.get("error").and_then(|error| error.as_str())
            .unwrap_or("Gateway isteği başarısız").to_string())
    }
}

pub fn unpack_unit(answer: Value) -> Result<(), String> {
    unpack(answer).map(|_| ())
}

/// Starts the gateway when it is not answering, then returns a client.
/// Starting twice is safe: the second process fails to bind and exits.
/// Zorla sonlandırır; süreç yoksa sessizce geçer.
fn kill_pid(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("taskkill")
        .args(["/f", "/pid", &pid.to_string()])
        .creation_flags(0x08000000)
        .output();
}

pub fn ensure_running() -> Result<GatewayClient, String> {
    if crate::gateway::is_running() {
        if let Some(client) = GatewayClient::discover() { return Ok(client); }
    }

    // Bayat kayıt: önceki motor ölmüş ama gateway.json hâlâ onun pid'ini ve
    // portunu gösteriyor. Temizlenmezse yeni süreç aynı portu açamaz, ölür ve
    // her denemede bir ceset daha birikir.
    if let Some(config) = crate::gateway::read_config() {
        if let Some(pid) = config.get("pid").and_then(|value| value.as_u64()) {
            kill_pid(pid as u32);
        }
        crate::gateway::clear_config();
        std::thread::sleep(std::time::Duration::from_millis(400));
    }

    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut command = std::process::Command::new(exe);
    command.args(["gateway", "run"]);
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command.spawn().map_err(|error| format!("Gateway başlatılamadı: {}", error))?;

    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(120));
        if crate::gateway::is_running() {
            if let Some(client) = GatewayClient::discover() { return Ok(client); }
        }
    }
    Err("Gateway başlatıldı ama yanıt vermiyor. Port 17891 başka bir süreç tarafından kullanılıyor olabilir.".into())
}

/// Health probe used by the shell to render the gateway banner.
pub fn health() -> Value {
    match GatewayClient::discover() {
        Some(client) => match client.get("/health") {
            Ok(_) => json!({ "running": true, "port": client.port }),
            Err(_) => json!({ "running": false, "port": client.port }),
        },
        None => json!({ "running": false, "port": crate::gateway::DEFAULT_PORT }),
    }
}
