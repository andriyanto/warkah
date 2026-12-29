//! Talking to the engine on this computer.

use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use crate::pins;

/// What giving up says.
pub const STOPPED: &str = "stopped";

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(timeout)).http_status_as_error(false).build().new_agent()
}

/// Why the engine said no, from its answer.
fn refusal(status: u16, body: &str) -> String {
    let said = serde_json::from_str::<Value>(body).ok().and_then(|v| match v.get("error") {
        Some(Value::String(s)) => Some(s.clone()),
        Some(e) => e.get("message").and_then(Value::as_str).map(str::to_string),
        None => None,
    });
    format!("the engine answered {status}: {}", said.unwrap_or_else(|| body.chars().take(200).collect()))
}

fn text(mut response: ureq::http::Response<ureq::Body>) -> Result<String, String> {
    let status = response.status().as_u16();
    let body =
        response.body_mut().with_config().limit(64 << 20).read_to_string().map_err(|e| format!("the engine's answer could not be read ({e})"))?;
    if (200..300).contains(&status) { Ok(body) } else { Err(refusal(status, &body)) }
}

/// The engine's version, when it answers at `base`.
pub fn version(base: &str) -> Option<String> {
    let response = agent(Duration::from_secs(3)).get(format!("{base}/api/version")).call().ok()?;
    let body = text(response).ok()?;
    serde_json::from_str::<Value>(&body).ok()?.get("version")?.as_str().map(str::to_string)
}

/// The fingerprint of model `name` as the engine has it, if it has it.
pub fn digest(base: &str, name: &str) -> Result<Option<String>, String> {
    let response = agent(Duration::from_secs(20)).get(format!("{base}/api/tags")).call().map_err(|e| format!("the engine did not answer ({e})"))?;
    let listed: Value = serde_json::from_str(&text(response)?).map_err(|e| format!("the engine's list of models could not be read ({e})"))?;
    let models = listed.get("models").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(models.iter().find_map(|m| {
        let is = [m.get("name"), m.get("model")].into_iter().flatten().any(|n| n.as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)));
        is.then(|| m.get("digest").and_then(Value::as_str).unwrap_or_default().trim_start_matches("sha256:").to_string())
    }))
}

/// Has the engine fetch model `name`, telling how far it is (bytes so far, of how many). The
/// engine checks every piece against its fingerprint and goes on from where it stopped.
pub fn pull(base: &str, name: &str, cancel: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<(), String> {
    let body = json!({"model": name, "stream": true}).to_string();
    let response = agent(Duration::from_secs(24 * 3600))
        .post(format!("{base}/api/pull"))
        .header("Content-Type", "application/json")
        .send(body.as_bytes())
        .map_err(|e| format!("the engine did not answer ({e})"))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(text(response).err().unwrap_or_else(|| format!("the engine answered {status}")));
    }
    let mut layers: Vec<(String, u64, u64)> = Vec::new();
    let mut succeeded = false;
    for line in BufReader::new(response.into_body().into_reader()).lines() {
        if cancel.load(Ordering::Relaxed) {
            return Err(STOPPED.into());
        }
        let line = line.map_err(|e| format!("the download was interrupted ({e})"))?;
        let Ok(said) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(error) = said.get("error").and_then(Value::as_str) {
            return Err(format!("the model could not be fetched: {error}"));
        }
        succeeded |= said.get("status").and_then(Value::as_str) == Some("success");
        let (Some(digest), Some(total)) = (said.get("digest").and_then(Value::as_str), said.get("total").and_then(Value::as_u64)) else { continue };
        let done = said.get("completed").and_then(Value::as_u64).unwrap_or(0).min(total);
        match layers.iter_mut().find(|l| l.0 == digest) {
            Some(layer) => (layer.1, layer.2) = (done.max(layer.1), total),
            None => layers.push((digest.to_string(), done, total)),
        }
        progress(layers.iter().map(|l| l.1).sum(), layers.iter().map(|l| l.2).sum());
    }
    if succeeded { Ok(()) } else { Err("the download ended before the model was complete".into()) }
}

/// Puts the model away (its own process ends), as far as the engine listens.
pub fn unload(base: &str) {
    let body = json!({"model": pins::MODEL.name, "keep_alive": 0}).to_string();
    let _ = agent(Duration::from_secs(10)).post(format!("{base}/api/generate")).header("Content-Type", "application/json").send(body.as_bytes());
}

/// What is said in `wav` (a WAV file's bytes, half a minute at most), in `language` (Whisper's
/// code; empty: the model decides).
pub fn hear(base: &str, wav: &[u8], language: &str) -> Result<String, String> {
    let boundary = "----warkah-minutes-7f3a91c2d4";
    let mut body = Vec::with_capacity(wav.len() + 600);
    let mut field = |name: &str, value: &str| {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
    };
    field("model", pins::MODEL.name);
    if !language.is_empty() {
        field("language", language);
    }
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"piece.wav\"\r\nContent-Type: audio/wav\r\n\r\n")
            .as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let response = agent(Duration::from_secs(1800))
        .post(format!("{base}/v1/audio/transcriptions"))
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .send(&body[..])
        .map_err(|e| format!("the engine did not answer ({e})"))?;
    let said = text(response)?;
    match serde_json::from_str::<Value>(&said) {
        Ok(v) => Ok(v.get("text").and_then(Value::as_str).unwrap_or_default().trim().to_string()),
        Err(_) => Ok(said.trim().to_string()),
    }
}

/// What the model writes for `prompt`, `max` tokens at most, with the trials' settings. It is
/// read as it comes, so giving up (`cancel`) takes effect within a word or two.
pub fn write(base: &str, prompt: &str, max: u32, cancel: &AtomicBool) -> Result<String, String> {
    let body = json!({
        "model": pins::MODEL.name,
        "prompt": prompt,
        "stream": true,
        "think": false,
        "options": {"num_ctx": pins::CONTEXT, "temperature": 0, "num_predict": max},
    })
    .to_string();
    let response = agent(Duration::from_secs(4 * 3600))
        .post(format!("{base}/api/generate"))
        .header("Content-Type", "application/json")
        .send(body.as_bytes())
        .map_err(|e| format!("the engine did not answer ({e})"))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(text(response).err().unwrap_or_else(|| format!("the engine answered {status}")));
    }
    let mut out = String::new();
    for line in BufReader::new(response.into_body().into_reader().take(64 << 20)).lines() {
        if cancel.load(Ordering::Relaxed) {
            return Err(STOPPED.into());
        }
        let line = line.map_err(|e| format!("the engine stopped answering ({e})"))?;
        let Ok(said) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(error) = said.get("error").and_then(Value::as_str) {
            return Err(format!("the model could not write: {error}"));
        }
        out.push_str(said.get("response").and_then(Value::as_str).unwrap_or_default());
        if said.get("done").and_then(Value::as_bool) == Some(true) {
            break;
        }
    }
    Ok(out)
}
