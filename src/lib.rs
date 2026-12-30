//! Small JSON C ABI for MATLAB. Device ownership and protocol logic stay in omnibci-sdk.
//!
//! ESP32 sessions use the SDK's synchronous `session::Device`; STM32/E73 sessions
//! use the SDK synchronous owner re-exported by [`stm32_session`], which wraps low-level
//! transport spawn APIs. Neither path reimplements a wire protocol here.
mod stm32_session;
mod trigger;

use omnibci_sdk::{
    ADS_CHANNELS, SDK_VERSION,
    acquisition::SampleDecoder,
    device_control::{bridge::BridgeBoards, frontend},
    montage::{
        DeviceTopology, MontageSelection, MontageSpec, MontageState, MontageSummary,
        ResolvedMontage, SignalKind, get_montage, list_montages, parse_and_validate_toml,
    },
    protocol::FrontendConfig,
    session::{Device, MontagedSamples, Samples, discover_ble, serial_ports},
    stm32::Configuration as Stm32Configuration,
    transport::{ComponentFirmware, DeviceMetadata},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

#[cfg(feature = "mex")]
mod mex;

/// SDK baseline compiled into the binding. Update together with the SDK submodule.
const SDK_REVISION: &str = "cdfb17e82de9dcb012ba3c6655d5280dc1811e5c";

#[derive(Deserialize)]
struct Request {
    command: String,
    #[serde(default)]
    code: Option<u16>,
    #[serde(default)]
    endpoint: String,
    #[serde(default)]
    handle: u64,
    #[serde(default)]
    timeout: Option<f64>,
    #[serde(default)]
    device_type: Option<String>,
    #[serde(default)]
    config: Option<Value>,
    #[serde(default)]
    bytes: Vec<u8>,
    #[serde(default)]
    gains: Option<[u8; ADS_CHANNELS]>,
    #[serde(default)]
    montage_id: Option<String>,
    #[serde(default)]
    toml: Option<String>,
    #[serde(default)]
    selection: Option<Value>,
    #[serde(default)]
    topology: Option<String>,
    #[serde(default)]
    query: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    physical_channel: Option<usize>,
    #[serde(default)]
    kind: Option<String>,
}

/// ESP32 ADS1299 frontend configuration. `deny_unknown_fields` prevents
/// STM32-only fields (for example `loff_mask`) from being silently accepted
/// for an ESP32 device at the native boundary. `verified` is accepted and
/// ignored because `getConfig` reports it and callers may pass that struct
/// back unchanged.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigInput {
    reference: u8,
    mode: u8,
    enabled_mask: u8,
    bias_mask: u8,
    srb2_mask: u8,
    gains: [u8; ADS_CHANNELS],
    /// Accepted and ignored, whatever its JSON representation.
    #[serde(default, rename = "verified")]
    _verified: Option<Value>,
}

impl From<ConfigInput> for FrontendConfig {
    fn from(value: ConfigInput) -> Self {
        let ConfigInput {
            reference,
            mode,
            enabled_mask,
            bias_mask,
            srb2_mask,
            gains,
            _verified: _,
        } = value;
        Self {
            reference,
            mode,
            enabled_mask,
            bias_mask,
            srb2_mask,
            gains,
            verified: false,
        }
    }
}

fn default_sample_rate_hz() -> u16 {
    250
}

/// STM32 V3 configuration carried as JSON numbers. `enabled_mask`, `bias_mask`
/// and `loff_mask` must fit `u32`; MATLAB jsonencode emits exact integers for
/// uint32-compatible doubles. `verified` is accepted and ignored so the
/// `getConfig` struct can be passed back unchanged.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stm32ConfigInput {
    mode: u8,
    #[serde(default = "default_sample_rate_hz")]
    sample_rate_hz: u16,
    enabled_mask: u32,
    bias_mask: u32,
    loff_mask: u32,
    gains: [u8; 32],
    /// Accepted and ignored, whatever its JSON representation.
    #[serde(default, rename = "verified")]
    _verified: Option<Value>,
}

impl From<Stm32ConfigInput> for Stm32Configuration {
    fn from(value: Stm32ConfigInput) -> Self {
        let Stm32ConfigInput {
            mode,
            sample_rate_hz,
            enabled_mask,
            bias_mask,
            loff_mask,
            gains,
            _verified: _,
        } = value;
        Self {
            mode,
            sample_rate_hz,
            enabled: enabled_mask,
            bias: bias_mask,
            loff: loff_mask,
            gains,
        }
    }
}

enum Backend {
    Esp32(Device),
    Stm32(stm32_session::Device),
}

impl Backend {
    fn channel_count(&self) -> usize {
        match self {
            Self::Esp32(_) => ADS_CHANNELS,
            Self::Stm32(_) => 32,
        }
    }
    /// ESP32 ADS1299 frames carry three status bytes. STM32 V3 frames carry
    /// twelve bytes: the four genuine ADS1299 status words at frame bytes
    /// 12..24, exactly as exposed by the SDK parser.
    fn status_bytes(&self) -> usize {
        match self {
            Self::Esp32(_) => 3,
            Self::Stm32(_) => 12,
        }
    }
    fn start(&mut self, timeout: Duration) -> Result<(), String> {
        match self {
            Self::Esp32(device) => device.start(timeout).map_err(|e| e.to_string()),
            Self::Stm32(device) => device.start(timeout).map_err(|e| e.to_string()),
        }
    }
    fn stop(&mut self, timeout: Duration) -> Result<(), String> {
        match self {
            Self::Esp32(device) => device.stop(timeout).map_err(|e| e.to_string()),
            Self::Stm32(device) => device.stop(timeout).map_err(|e| e.to_string()),
        }
    }
    fn close(&mut self, timeout: Duration) -> Result<(), String> {
        match self {
            Self::Esp32(device) => device.close(timeout).map_err(|e| e.to_string()),
            Self::Stm32(device) => device.close(timeout).map_err(|e| e.to_string()),
        }
    }
    fn read_with_montage(&mut self, timeout: Duration) -> Result<MontagedSamples, String> {
        match self {
            Self::Esp32(device) => device.read_with_montage(timeout).map_err(|e| e.to_string()),
            Self::Stm32(device) => device.read_with_montage(timeout).map_err(|e| e.to_string()),
        }
    }
    fn available_montages(&self) -> Vec<MontageSummary> {
        match self {
            Self::Esp32(device) => device.available_montages(),
            Self::Stm32(device) => device.available_montages(),
        }
    }
    fn montage(&self) -> Arc<ResolvedMontage> {
        match self {
            Self::Esp32(device) => device.montage(),
            Self::Stm32(device) => device.montage(),
        }
    }
    fn set_montage(&mut self, selection: MontageSelection) -> Result<Arc<ResolvedMontage>, String> {
        match self {
            Self::Esp32(device) => device.set_montage(selection).map_err(|e| e.to_string()),
            Self::Stm32(device) => device.set_montage(selection).map_err(|e| e.to_string()),
        }
    }
    fn configure(&mut self, config: Value, timeout: Duration) -> Result<(), String> {
        match self {
            Self::Esp32(device) => {
                let config: ConfigInput = serde_json::from_value(config)
                    .map_err(|e| format!("invalid ESP32 configuration: {e}"))?;
                device
                    .configure(config.into(), timeout)
                    .map_err(|e| e.to_string())
            }
            Self::Stm32(device) => {
                let config: Stm32ConfigInput = serde_json::from_value(config)
                    .map_err(|e| format!("invalid STM32 configuration: {e}"))?;
                let config: Stm32Configuration = config.into();
                // Reject wrong-pair/untrusted values before any device transaction.
                config
                    .validate()
                    .map_err(|e| format!("invalid STM32 configuration: {e}"))?;
                device.configure(config, timeout).map_err(|e| e.to_string())
            }
        }
    }
    fn snapshot(&self) -> Value {
        match self {
            Self::Esp32(device) => {
                let snapshot = device.snapshot();
                json!({
                    "state": format!("{:?}", snapshot.state),
                    "metadata": snapshot.metadata.map(metadata_json),
                    "config": snapshot.config.map(config_json),
                    "generation": snapshot.generation.to_string(),
                    "samples": snapshot.samples.to_string(),
                    "missing_samples": snapshot.missing_samples.to_string(),
                    "crc_errors": snapshot.crc_errors.to_string(),
                    "ble": {"received": snapshot.ble.received, "delivered": snapshot.ble.delivered,
                        "crc_bad": snapshot.ble.crc_bad, "duplicates": snapshot.ble.duplicates,
                        "out_of_order": snapshot.ble.out_of_order, "gap_markers": snapshot.ble.gap_markers},
                    "error": snapshot.error.map(|e| e.to_string())
                })
            }
            Self::Stm32(device) => {
                let snapshot = device.snapshot();
                json!({
                    "state": format!("{:?}", snapshot.state),
                    "metadata": snapshot.metadata.map(metadata_json),
                    "config": snapshot.config.map(stm32_config_json),
                    "generation": snapshot.generation.to_string(),
                    "samples": snapshot.samples.to_string(),
                    "missing_samples": snapshot.missing_samples.to_string(),
                    "crc_errors": snapshot.crc_errors.to_string(),
                    // BLE/transport metrics are ESP32-specific and unavailable
                    // for STM32. Return an empty object rather than fabricated
                    // zero counters that would look like measured values.
                    "ble": {},
                    "error": snapshot.error.map(|e| e.to_string())
                })
            }
        }
    }
}

#[derive(Default)]
struct Registry {
    next: u64,
    devices: HashMap<u64, Backend>,
}

static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();

fn registry() -> &'static Mutex<Registry> {
    REGISTRY.get_or_init(|| Mutex::new(Registry::default()))
}

fn duration(seconds: Option<f64>, default: f64) -> Result<Duration, String> {
    let value = seconds.unwrap_or(default);
    if !value.is_finite() || !(0.0 < value && value <= 60.0) {
        return Err("timeout must be in (0, 60] seconds".into());
    }
    Ok(Duration::from_secs_f64(value))
}

fn selected_device_type(value: Option<&str>) -> Result<&str, String> {
    let value = value.unwrap_or("esp32");
    match value {
        "esp32" | "stm32" => Ok(value),
        _ => Err("device_type must be esp32 or stm32".into()),
    }
}

fn config_json(config: FrontendConfig) -> Value {
    json!({
        "reference": config.reference, "mode": config.mode,
        "enabled_mask": config.enabled_mask, "bias_mask": config.bias_mask,
        "srb2_mask": config.srb2_mask, "gains": config.gains,
        "verified": config.verified
    })
}

fn stm32_config_json(config: Stm32Configuration) -> Value {
    json!({
        "mode": config.mode,
        "sample_rate_hz": config.sample_rate_hz,
        "enabled_mask": config.enabled,
        "bias_mask": config.bias,
        "loff_mask": config.loff,
        "gains": config.gains,
        "verified": true
    })
}

fn component_json(firmware: ComponentFirmware) -> Value {
    json!({
        "version": firmware.version,
        "revision": firmware.revision,
        "dirty": firmware.dirty,
        "state": firmware.state,
        "protocol": firmware.protocol,
    })
}

/// Legacy metadata fields stay present; component provenance is independently
/// reported and serialized as null when that component is unavailable.
fn metadata_json(metadata: DeviceMetadata) -> Value {
    json!({
        "firmware": metadata.firmware,
        "hardware": metadata.hardware,
        "protocol": metadata.protocol,
        "stm32": metadata.stm32.map(component_json),
        "e73": metadata.e73.map(component_json),
    })
}

fn parse_signal_kind(kind: &str) -> Result<SignalKind, String> {
    match kind.trim().to_ascii_lowercase().as_str() {
        "eeg" => Ok(SignalKind::Eeg),
        "eog" => Ok(SignalKind::Eog),
        "emg" => Ok(SignalKind::Emg),
        "ecg" => Ok(SignalKind::Ecg),
        "aux" => Ok(SignalKind::Aux),
        "bipolar" => Ok(SignalKind::Bipolar),
        "nc" => Ok(SignalKind::Nc),
        "unknown" => Ok(SignalKind::Unknown),
        other => Err(format!("unknown signal kind: {other}")),
    }
}

fn resolve_topology(
    topology: Option<&str>,
    device_type: Option<&str>,
) -> Result<DeviceTopology, String> {
    let key = topology.or(device_type).unwrap_or("stm32");
    match key.trim().to_ascii_lowercase().as_str() {
        "stm32" => Ok(DeviceTopology::stm32()),
        "e73_ble_32" => Ok(DeviceTopology::e73_ble_32()),
        "esp32" => Ok(DeviceTopology::esp32()),
        "emg" | "emg_8ch" => Ok(DeviceTopology::emg_8ch()),
        "bridge64_port_a" => Ok(DeviceTopology::bridge64(BridgeBoards::A)),
        "bridge64_port_b" => Ok(DeviceTopology::bridge64(BridgeBoards::B)),
        "bridge64_both" => Ok(DeviceTopology::bridge64(BridgeBoards::Both)),
        other => Err(format!("unknown topology: {other}")),
    }
}

fn parse_montage_selection(
    selection: Option<Value>,
    montage_id: Option<String>,
    toml: Option<String>,
) -> Result<MontageSelection, String> {
    let selection = match (selection, montage_id, toml) {
        (Some(value), None, None) => value,
        (None, Some(id), None) => Value::String(id),
        (None, None, Some(source)) => json!({"toml": source}),
        _ => return Err("provide exactly one of selection, montage_id or toml".into()),
    };
    let mut map = match selection {
        Value::String(id) => return Ok(MontageSelection::Id(id)),
        Value::Object(map) => map,
        _ => return Err("expected a montage ID or specification object".into()),
    };
    let mut value = if let Some(key) = ["id", "montage_id", "toml", "spec"]
        .into_iter()
        .find(|key| map.contains_key(*key))
    {
        if map.len() != 1 {
            return Err("a selection wrapper must contain exactly one field".into());
        }
        match (key, map.remove(key)) {
            ("id" | "montage_id", Some(Value::String(id))) => return Ok(MontageSelection::Id(id)),
            ("toml", Some(Value::String(text))) => {
                let spec = parse_and_validate_toml(&text).map_err(|e| e.to_string())?;
                return MontageSelection::from_spec(spec).map_err(|e| e.to_string());
            }
            ("spec", Some(value)) => value,
            _ => return Err(format!("invalid {key} selection")),
        }
    } else {
        Value::Object(map)
    };

    // MATLAB jsonencode turns one-element struct arrays into scalar objects.
    // Restore only the schema's sequence fields before strict deserialization.
    for path in ["/layout/channels", "/layout/markers"] {
        if let Some(item) = value.pointer_mut(path).filter(|v| v.is_object()) {
            *item = Value::Array(vec![item.take()]);
        }
    }
    let spec: MontageSpec =
        serde_json::from_value(value).map_err(|e| format!("invalid montage specification: {e}"))?;
    MontageSelection::from_spec(spec).map_err(|e| e.to_string())
}

fn resolved_montage_json(montage: &ResolvedMontage) -> Value {
    let channels: Vec<Value> = montage
        .channels
        .iter()
        .map(|ch| {
            json!({
                "column": ch.index + 1,
                "Index0": ch.index,
                "physical_channel": ch.physical_channel,
                "physical_name": ch.physical_name,
                "name": ch.name,
                "electrode": ch.electrode,
                "kind": ch.kind.label(),
                "position": ch.position.map(|p| json!([p.x, p.y])),
                "ref_electrode": ch.ref_electrode,
                "wiring": ch.wiring,
                "mapped": ch.mapped,
                "bdf_label": ch.bdf_label,
            })
        })
        .collect();
    let channel_names: Vec<&str> = montage.channels.iter().map(|c| c.name.as_str()).collect();
    let physical_channel_names: Vec<&str> = montage
        .channels
        .iter()
        .map(|c| c.physical_name.as_str())
        .collect();
    let display_order: Vec<usize> = montage.display_order.iter().map(|i| i + 1).collect();
    json!({
        "id": montage.id,
        "name": montage.name,
        "origin": montage.origin,
        "selection_origin": montage.selection_origin,
        "revision": montage.revision,
        "description": montage.description,
        "markers": montage.markers,
        "channels": channels,
        "channel_names": channel_names,
        "physical_channel_names": physical_channel_names,
        "display_order": display_order,
        "display_order_index0": montage.display_order,
    })
}

/// MATLAB receives integer counters as decimal strings so jsondecode cannot
/// round values above 2^53. Non-finite STM32 microvolt values become 0 here and
/// are restored to NaN by normalizeBatch for rows marked invalid.
fn samples_json(
    samples: &Samples,
    channel_count: usize,
    status_bytes: usize,
    montage: Option<&ResolvedMontage>,
) -> Result<Value, String> {
    if samples.sample_indices.len() != samples.frames.len() {
        return Err("unexpected device sample index shape".into());
    }
    for frame in &samples.frames {
        if frame.values_uv.len() != channel_count {
            return Err("unexpected device sample channel count".into());
        }
        if frame
            .raw_counts
            .as_ref()
            .is_none_or(|counts| counts.len() != channel_count)
        {
            return Err("unexpected device raw sample shape".into());
        }
        if frame.status.len() != status_bytes {
            return Err("unexpected device sample status shape".into());
        }
    }
    let eeg_uv: Vec<Vec<f32>> = samples
        .frames
        .iter()
        .map(|frame| {
            frame
                .values_uv
                .iter()
                .map(|value| if value.is_finite() { *value } else { 0.0 })
                .collect()
        })
        .collect();
    let raw_counts: Vec<Vec<i32>> = samples
        .frames
        .iter()
        .map(|frame| frame.raw_counts.clone().unwrap_or_default())
        .collect();
    // Serialize every status byte for both backends: three ADS1299 bytes for
    // ESP32 and the four genuine ADS1299 status words (12 bytes) for STM32.
    let status: Vec<&[u8]> = samples
        .frames
        .iter()
        .map(|frame| frame.status.as_slice())
        .collect();
    let mut payload = json!({
        "eeg_uv": eeg_uv,
        "raw_counts": raw_counts,
        "sequence": samples.frames.iter().map(|frame| frame.sequence).collect::<Vec<_>>(),
        "valid": samples.frames.iter().map(|frame| frame.valid).collect::<Vec<_>>(),
        "mode": samples.frames.iter().map(|frame| frame.mode).collect::<Vec<_>>(),
        "status": status,
        "source_timestamp_us": samples.frames.iter().map(|f| f.source_timestamp_us.unwrap_or(0)).collect::<Vec<_>>(),
        "source_timestamp_valid": samples.frames.iter().map(|f| f.source_timestamp_us.is_some()).collect::<Vec<_>>(),
        "sample_indices": samples.sample_indices.iter().map(u64::to_string).collect::<Vec<_>>(),
        "generation": samples.generation.to_string(),
        "sample_rate_hz": samples.sample_rate_hz,
        "received_age_s": samples.received_at.elapsed().as_secs_f64(),
        "channel_count": channel_count,
        "status_bytes": status_bytes
    });
    if let Some(montage) = montage {
        payload["montage"] = resolved_montage_json(montage);
    }
    Ok(payload)
}

fn execute(req: Request) -> Result<Value, String> {
    #[cfg(all(feature = "mex", target_os = "windows"))]
    if matches!(req.command.as_str(), "connect" | "discover_ble") {
        mex::retain_for_background_work()?;
    }
    if req.command.starts_with("trigger_") {
        return trigger::execute(req);
    }
    match req.command.as_str() {
        "read_triggers" => {
            let mut registry = registry().lock().map_err(|e| e.to_string())?;
            match registry
                .devices
                .get_mut(&req.handle)
                .ok_or("invalid device handle")?
            {
                Backend::Stm32(device) => {
                    let (generation, events) = device.read_triggers().map_err(|e| e.to_string())?;
                    Ok(triggers_json(generation, &events))
                }
                Backend::Esp32(_) => {
                    Err("hardware trigger polling currently requires STM32".into())
                }
            }
        }
        "decode_triggers" => {
            let mut parser = omnibci_sdk::stm32::Parser::default();
            parser.feed(&req.bytes, &[24; 32]);
            Ok(triggers_json(0, &parser.events))
        }
        "dispose" => {
            // Destruction must release the registry entry even when a session
            // retains a permanent fault. Explicit close still preserves it for
            // inspection/retry. Drop the registry lock before bounded cleanup.
            let timeout = duration(req.timeout, 6.0)?;
            let device = registry()
                .lock()
                .map_err(|e| e.to_string())?
                .devices
                .remove(&req.handle);
            if let Some(mut device) = device {
                device.close(timeout)?;
            }
            Ok(json!(true))
        }
        "version" => Ok(json!({
            "binding": env!("CARGO_PKG_VERSION"),
            "sdk": SDK_VERSION,
            "sdk_revision": SDK_REVISION
        })),
        "serial_ports" => Ok(json!(serial_ports().map_err(|e| e.to_string())?)),
        "discover_ble" => {
            let device_type = selected_device_type(req.device_type.as_deref())?;
            let timeout = duration(req.timeout, 10.0)?;
            let devices = match device_type {
                "esp32" => discover_ble(timeout),
                "stm32" => stm32_session::discover(timeout),
                _ => unreachable!(),
            }
            .map_err(|e| e.to_string())?;
            Ok(json!(
                devices
                    .into_iter()
                    .map(|d| json!({
                        "endpoint": format!("ble://{}", d.key), "name": d.name,
                        "address": d.address, "rssi_dbm": d.rssi_dbm
                    }))
                    .collect::<Vec<_>>()
            ))
        }
        "connect" => {
            let device_type = selected_device_type(req.device_type.as_deref())?;
            let timeout = duration(req.timeout, 15.0)?;
            let (kind, address) = req
                .endpoint
                .split_once("://")
                .ok_or("endpoint must start with serial:// or ble://")?;
            if address.is_empty() {
                return Err("device address is empty".into());
            }
            let device = match (device_type, kind) {
                ("esp32", "serial") => Device::connect_serial(address, timeout).map(Backend::Esp32),
                ("esp32", "ble") => Device::connect_ble(address, timeout).map(Backend::Esp32),
                ("stm32", "serial") | ("stm32", "ble") => {
                    stm32_session::Device::connect(kind, address, timeout).map(Backend::Stm32)
                }
                _ => return Err("endpoint must start with serial:// or ble://".into()),
            }
            .map_err(|e| e.to_string())?;
            let mut state = registry().lock().map_err(|e| e.to_string())?;
            state.next = state
                .next
                .checked_add(1)
                .ok_or("handle counter exhausted")?;
            let handle = state.next;
            state.devices.insert(handle, device);
            Ok(json!({"handle": handle}))
        }
        "decode_frames" => {
            // Offline decoding remains the eight-channel ESP32 ADS1299 path.
            let gains = req.gains.unwrap_or([24; ADS_CHANNELS]);
            frontend::validate_gains(&gains).map_err(str::to_owned)?;
            let mut decoder = SampleDecoder {
                scale: gains.map(|gain| omnibci_sdk::lsb_uv(f32::from(gain))),
                ..Default::default()
            };
            let frames = decoder.feed(&req.bytes, false).frames;
            Ok(json!({
                "eeg_uv": frames.iter().map(|f| &f.values_uv).collect::<Vec<_>>(),
                "raw_counts": frames.iter().map(|f| &f.raw_counts).collect::<Vec<_>>(),
                "sequence": frames.iter().map(|f| f.sequence).collect::<Vec<_>>(),
                "valid": frames.iter().map(|f| f.valid).collect::<Vec<_>>(),
                "mode": frames.iter().map(|f| f.mode).collect::<Vec<_>>(),
                "source_timestamp_us": frames.iter().map(|f| f.source_timestamp_us.unwrap_or(0)).collect::<Vec<_>>(),
                "source_timestamp_valid": frames.iter().map(|f| f.source_timestamp_us.is_some()).collect::<Vec<_>>(),
                "status": frames.iter().map(|f| &f.status).collect::<Vec<_>>(),
                "crc_errors": decoder.parser.crc_bad,
                "sync_drop": decoder.parser.sync_drop,
                "channel_count": ADS_CHANNELS,
                "status_bytes": 3
            }))
        }
        "list_montages" => serde_json::to_value(list_montages()).map_err(|e| e.to_string()),
        "get_montage" => {
            let id = req.montage_id.ok_or("montage_id is required")?;
            let spec = get_montage(&id).ok_or_else(|| format!("unknown montage: {id}"))?;
            serde_json::to_value(spec).map_err(|e| e.to_string())
        }
        "parse_montage_toml" => {
            let text = req.toml.ok_or("toml is required")?;
            let spec = parse_and_validate_toml(&text).map_err(|e| e.to_string())?;
            serde_json::to_value(spec).map_err(|e| e.to_string())
        }
        "resolve_montage" => {
            let topology = resolve_topology(req.topology.as_deref(), req.device_type.as_deref())?;
            let selection = parse_montage_selection(req.selection, req.montage_id, req.toml)?;
            let mut state = MontageState::new(topology);
            let resolved = state.set_montage(selection).map_err(|e| e.to_string())?;
            Ok(resolved_montage_json(&resolved))
        }
        "montage_channel_index" => {
            let query = req.query.or(req.name).ok_or("query is required")?;
            let topology = resolve_topology(req.topology.as_deref(), req.device_type.as_deref())?;
            let selection = parse_montage_selection(req.selection, req.montage_id, req.toml)?;
            let mut state = MontageState::new(topology);
            let resolved = state.set_montage(selection).map_err(|e| e.to_string())?;
            let idx = resolved.channel_index(&query).map_err(|e| e.to_string())?;
            Ok(json!({
                "column": idx + 1,
                "Index0": idx
            }))
        }
        "snapshot"
        | "start"
        | "stop"
        | "configure"
        | "read"
        | "close"
        | "available_montages"
        | "get_active_montage"
        | "set_montage"
        | "channel_index"
        | "channel_index_by_physical"
        | "indices_by_kind" => {
            let mut state = registry().lock().map_err(|e| e.to_string())?;
            let device = state
                .devices
                .get_mut(&req.handle)
                .ok_or("invalid or closed handle")?;
            match req.command.as_str() {
                "snapshot" => Ok(device.snapshot()),
                "start" => {
                    device.start(duration(req.timeout, 5.0)?)?;
                    Ok(json!(true))
                }
                "stop" => {
                    device.stop(duration(req.timeout, 15.0)?)?;
                    Ok(json!(true))
                }
                "configure" => {
                    let config = req.config.ok_or("config is required")?;
                    device.configure(config, duration(req.timeout, 5.0)?)?;
                    Ok(json!(true))
                }
                "read" => {
                    let batch = device.read_with_montage(duration(req.timeout, 2.0)?)?;
                    let channel_count = device.channel_count();
                    let status_bytes = device.status_bytes();
                    samples_json(
                        &batch.samples,
                        channel_count,
                        status_bytes,
                        Some(&batch.montage),
                    )
                }
                "close" => {
                    // Remove only after successful close; a timed-out session can be retried.
                    device.close(duration(req.timeout, 20.0)?)?;
                    state.devices.remove(&req.handle);
                    Ok(json!(true))
                }
                "available_montages" => {
                    serde_json::to_value(device.available_montages()).map_err(|e| e.to_string())
                }
                "get_active_montage" => Ok(resolved_montage_json(&device.montage())),
                "set_montage" => {
                    let selection =
                        parse_montage_selection(req.selection, req.montage_id, req.toml)?;
                    let resolved = device.set_montage(selection)?;
                    Ok(resolved_montage_json(&resolved))
                }
                "channel_index" => {
                    let query = req.name.or(req.query).ok_or("name or query is required")?;
                    let idx = device
                        .montage()
                        .channel_index(&query)
                        .map_err(|e| e.to_string())?;
                    Ok(json!({
                        "column": idx + 1,
                        "Index0": idx
                    }))
                }
                "channel_index_by_physical" => {
                    let ch = req.physical_channel.ok_or("physical_channel is required")?;
                    let idx = device
                        .montage()
                        .channel_index_by_physical(ch)
                        .map_err(|e| e.to_string())?;
                    Ok(json!({
                        "column": idx + 1,
                        "Index0": idx
                    }))
                }
                "indices_by_kind" => {
                    let kind_str = req.kind.ok_or("kind is required")?;
                    let kind = parse_signal_kind(&kind_str)?;
                    let idxs = device.montage().indices_by_kind(kind);
                    let columns: Vec<usize> = idxs.iter().map(|i| i + 1).collect();
                    Ok(json!({
                        "columns": columns,
                        "Index0": idxs
                    }))
                }
                _ => unreachable!(),
            }
        }
        _ => Err(format!("unknown command: {}", req.command)),
    }
}

/// Returned memory is owned by Rust and must be released with `omnibci_free`.
#[unsafe(no_mangle)]
/// # Safety
/// `request` must point to a valid NUL-terminated C string.
pub unsafe extern "C" fn omnibci_call(request: *const c_char) -> *mut c_char {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if request.is_null() {
            return Err("null request".into());
        }
        // SAFETY: the caller promises a NUL-terminated UTF-8 string.
        let input = unsafe { CStr::from_ptr(request) }
            .to_str()
            .map_err(|e| e.to_string())?;
        let req: Request = serde_json::from_str(input).map_err(|e| e.to_string())?;
        execute(req)
    }));
    let response = match result {
        Ok(Ok(value)) => json!({"ok": true, "value": value}),
        Ok(Err(message)) => json!({"ok": false, "error": message}),
        Err(_) => json!({"ok": false, "error": "native bridge panicked"}),
    };
    CString::new(response.to_string()).unwrap().into_raw()
}

#[unsafe(no_mangle)]
/// # Safety
/// `response` must be a pointer returned by `omnibci_call`, released exactly once.
pub unsafe extern "C" fn omnibci_free(response: *mut c_char) {
    if !response.is_null() {
        // SAFETY: response was returned by omnibci_call and is freed exactly once.
        unsafe {
            drop(CString::from_raw(response));
        }
    }
}

fn triggers_json(
    generation: u64,
    events: &[omnibci_sdk::protocol::EegTrigger],
) -> serde_json::Value {
    serde_json::json!({"generation": generation.to_string(), "events": events.iter().map(|event| {
        serde_json::json!({"code":event.code,"sequence":event.sequence,
            "source_timestamp_ms":event.source_timestamp_ms,
            "timing":event.timing.as_ref().map(|timing| serde_json::json!({
                "trigger_timestamp_us": timing.trigger_timestamp_us.to_string(),
                "anchor_timestamp_us":timing.anchor_timestamp_us
            }))})
    }).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn call(value: Value) -> Value {
        let request = CString::new(value.to_string()).unwrap();
        let response = unsafe { omnibci_call(request.as_ptr()) };
        let answer = unsafe { CStr::from_ptr(response) }
            .to_str()
            .unwrap()
            .to_owned();
        unsafe { omnibci_free(response) };
        serde_json::from_str(&answer).unwrap()
    }

    #[test]
    fn revision_matches_checked_out_sdk() {
        let sdk = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sdk");
        if sdk.join(".git").exists() {
            let output = std::process::Command::new("git")
                .current_dir(sdk)
                .args(["rev-parse", "HEAD"])
                .output()
                .unwrap();
            assert!(output.status.success());
            assert_eq!(
                String::from_utf8(output.stdout).unwrap().trim(),
                SDK_REVISION
            );
        }
    }

    #[test]
    fn reject_conflicting_selection_sources() {
        for key in ["id", "montage_id", "spec", "toml"] {
            let input = json!({(key): "raw", "channels": []});
            assert!(parse_montage_selection(Some(input), None, None).is_err());
        }
        assert!(parse_montage_selection(Some(json!("raw")), Some("auto".into()), None).is_err());
    }

    #[test]
    fn offline_commands_and_errors() {
        let version = call(json!({"command": "version"}));
        assert_eq!(version["value"]["sdk"], SDK_VERSION);
        assert_eq!(version["value"]["sdk_revision"], SDK_REVISION);
        let decoded = call(json!({"command": "decode_frames", "bytes": []}));
        assert_eq!(decoded["value"]["eeg_uv"], json!([]));
        assert_eq!(
            decoded["value"]["channel_count"].as_u64(),
            Some(ADS_CHANNELS as u64)
        );
        assert_eq!(decoded["value"]["status_bytes"].as_u64(), Some(3));
        assert_eq!(
            call(json!({"command": "connect", "endpoint": "invalid"}))["ok"],
            false
        );
        assert_eq!(
            call(json!({"command": "connect", "endpoint": "serial://COM1", "device_type": "bad"}))
                ["ok"],
            false
        );
        assert_eq!(call(json!({"command": "read", "handle": 999}))["ok"], false);
        assert_eq!(
            call(json!({"command": "decode_frames", "gains": [3,24,24,24,24,24,24,24]}))["ok"],
            false
        );
    }

    #[test]
    fn stm32_config_rejects_wrong_device_pair_and_untrusted_values() {
        let valid = json!({
            "mode": 0, "sample_rate_hz": 250, "enabled_mask": 4294967295u32,
            "bias_mask": 4294967295u32, "loff_mask": 0, "gains": vec![24; 32]
        });
        let parsed: Stm32ConfigInput = serde_json::from_value(valid.clone()).unwrap();
        assert!(Stm32Configuration::from(parsed).validate().is_ok());
        for rate in [250u16, 500, 1000] {
            let mut with_rate = valid.clone();
            with_rate["sample_rate_hz"] = json!(rate);
            let parsed: Stm32ConfigInput = serde_json::from_value(with_rate).unwrap();
            let config = Stm32Configuration::from(parsed);
            assert_eq!(config.sample_rate_hz, rate);
            assert!(config.validate().is_ok());
        }
        let omitted_rate = json!({
            "mode": 0, "enabled_mask": 4294967295u32, "bias_mask": 4294967295u32,
            "loff_mask": 0, "gains": vec![24; 32]
        });
        let parsed: Stm32ConfigInput = serde_json::from_value(omitted_rate).unwrap();
        assert_eq!(Stm32Configuration::from(parsed).sample_rate_hz, 250);
        let mut invalid = vec![];
        for (key, value) in [
            ("mode", json!(5)),
            ("sample_rate_hz", json!(0)),
            ("sample_rate_hz", json!(125)),
            ("sample_rate_hz", json!(2000)),
            ("sample_rate_hz", json!(true)),
            ("enabled_mask", json!(true)),
            ("enabled_mask", json!(4294967296u64)),
            ("enabled_mask", json!(-1)),
            ("gains", json!(vec![24; 8])),
            ("gains", json!(vec![3; 32])),
            ("gains", json!(vec![true; 32])),
            ("enabled_mask", json!(1)),
        ] {
            let mut config = valid.clone();
            config[key] = value;
            invalid.push(config);
        }
        for config in invalid {
            let result = serde_json::from_value::<Stm32ConfigInput>(config)
                .map_err(|e| e.to_string())
                .and_then(|config| Stm32Configuration::from(config).validate());
            assert!(result.is_err());
        }
        let esp32 = json!({
            "reference": 0, "mode": 1, "enabled_mask": 255, "bias_mask": 255,
            "srb2_mask": 0, "gains": vec![24; 8]
        });
        assert!(serde_json::from_value::<Stm32ConfigInput>(esp32.clone()).is_err());
        assert!(serde_json::from_value::<ConfigInput>(valid.clone()).is_err());

        // `verified` is reported by getConfig and is accepted but ignored by
        // both native configuration shapes.
        let mut stm32_verified = valid;
        stm32_verified["verified"] = json!(true);
        let parsed: Stm32ConfigInput = serde_json::from_value(stm32_verified).unwrap();
        assert_eq!(
            Stm32Configuration::from(parsed),
            Stm32Configuration::default()
        );
    }

    #[test]
    fn esp32_config_rejects_stm32_only_fields_and_ignores_verified() {
        let esp32 = json!({
            "reference": 0, "mode": 1, "enabled_mask": 255, "bias_mask": 255,
            "srb2_mask": 0, "gains": vec![24; 8]
        });
        let parsed: ConfigInput = serde_json::from_value(esp32.clone()).unwrap();
        let config = FrontendConfig::from(parsed);
        assert!(!config.verified, "input verified is never trusted");
        assert_eq!(config.enabled_mask, 255);

        let mut with_verified = esp32.clone();
        with_verified["verified"] = json!(true);
        let parsed: ConfigInput = serde_json::from_value(with_verified).unwrap();
        assert!(!FrontendConfig::from(parsed).verified);

        // STM32-only and arbitrary unknown fields must not be silently ignored
        // at the native ESP32 boundary.
        for (field, value) in [
            ("loff_mask", json!(0)),
            ("enabled", json!(255)),
            ("srb1", json!(true)),
        ] {
            let mut wrong = esp32.clone();
            wrong[field] = value;
            assert!(
                serde_json::from_value::<ConfigInput>(wrong).is_err(),
                "ESP32 config accepted unknown field {field}"
            );
        }
    }

    #[test]
    fn metadata_keeps_legacy_fields_and_component_provenance() {
        let metadata = DeviceMetadata {
            stm32: Some(ComponentFirmware {
                version: Some("32.1.0".into()),
                revision: Some("012345abcdef".into()),
                dirty: Some(true),
                state: "available".into(),
                protocol: "EEG V3 · Control V1".into(),
            }),
            e73: None,
            firmware: "STM32 32.1.0".into(),
            hardware: "STM32H563".into(),
            protocol: "EEG V3".into(),
        };
        let value = metadata_json(metadata);
        assert_eq!(value["firmware"], "STM32 32.1.0");
        assert_eq!(value["hardware"], "STM32H563");
        assert_eq!(value["protocol"], "EEG V3");
        assert_eq!(value["stm32"]["version"], "32.1.0");
        assert_eq!(value["stm32"]["revision"], "012345abcdef");
        assert_eq!(value["stm32"]["dirty"].as_bool(), Some(true));
        assert_eq!(value["stm32"]["state"], "available");
        assert_eq!(value["stm32"]["protocol"], "EEG V3 · Control V1");
        assert!(value["e73"].is_null());
    }

    fn stm32_samples() -> Samples {
        Samples {
            generation: u64::MAX,
            frames: vec![omnibci_sdk::protocol::EegFrame {
                sequence: 7,
                values_uv: vec![f32::NAN; 32],
                raw_counts: Some(vec![0; 32]),
                valid: false,
                mode: 0,
                status: vec![0xC0; 12],
                source_timestamp_ms: None,
                source_timestamp_us: None,
                triggers: vec![],
            }],
            sample_indices: vec![u64::MAX],
            received_at: Instant::now(),
            sample_rate_hz: 250,
        }
    }

    #[test]
    fn stm32_samples_expose_32_channels_twelve_status_bytes_and_decimal_counters() {
        let value = samples_json(&stm32_samples(), 32, 12, None).unwrap();
        assert_eq!(value["channel_count"].as_u64(), Some(32));
        assert_eq!(value["status_bytes"].as_u64(), Some(12));
        assert_eq!(value["status"][0].as_array().unwrap().len(), 12);
        assert_eq!(value["status"][0][0].as_u64(), Some(0xC0));
        assert_eq!(value["eeg_uv"][0].as_array().unwrap().len(), 32);
        assert_eq!(value["eeg_uv"][0][0].as_f64(), Some(0.0));
        assert_eq!(value["generation"], json!(u64::MAX.to_string()));
        assert_eq!(value["sample_indices"][0], json!(u64::MAX.to_string()));
        assert_eq!(value["valid"][0], json!(false));
    }

    #[test]
    fn stm32_status_rows_are_serialized_for_empty_and_multi_sample_batches() {
        let mut samples = stm32_samples();
        samples.frames.push(samples.frames[0].clone());
        samples.sample_indices.push(8);
        samples.frames[0].status[11] = 1;
        samples.frames[1].status[11] = 2;
        let value = samples_json(&samples, 32, 12, None).unwrap();
        assert_eq!(value["status"].as_array().unwrap().len(), 2);
        assert_eq!(value["status"][0].as_array().unwrap().len(), 12);
        assert_eq!(value["status"][0][11].as_u64(), Some(1));
        assert_eq!(value["status"][1][11].as_u64(), Some(2));

        let empty = Samples {
            generation: 0,
            frames: vec![],
            sample_indices: vec![],
            received_at: Instant::now(),
            sample_rate_hz: 250,
        };
        let value = samples_json(&empty, 32, 12, None).unwrap();
        assert_eq!(value["channel_count"].as_u64(), Some(32));
        assert_eq!(value["status_bytes"].as_u64(), Some(12));
        assert_eq!(value["status"], json!([]));
        assert_eq!(value["eeg_uv"], json!([]));
    }

    #[test]
    fn samples_json_rejects_incomplete_status_payloads() {
        let mut samples = stm32_samples();
        samples.frames[0].status.truncate(3);
        assert!(samples_json(&samples, 32, 12, None).is_err());
        let mut samples = stm32_samples();
        samples.frames[0].values_uv.truncate(8);
        assert!(samples_json(&samples, 32, 12, None).is_err());
        let mut samples = stm32_samples();
        samples.frames[0].raw_counts = None;
        assert!(samples_json(&samples, 32, 12, None).is_err());
    }

    #[test]
    fn offline_montage_commands_cover_all_32_easycap_channels_and_1_based_indices() {
        let list = call(json!({"command": "list_montages"}));
        assert_eq!(list["ok"], true);
        let ids: Vec<&str> = list["value"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].as_str().unwrap())
            .collect();
        assert!(ids.contains(&"easycap-32ch-a71-20261125"));

        let spec = call(json!({
            "command": "get_montage",
            "montage_id": "easycap-32ch-a71-20261125"
        }));
        assert_eq!(spec["ok"], true);
        assert_eq!(spec["value"]["montage"]["id"], "easycap-32ch-a71-20261125");

        let custom_toml = r#"
[montage]
schema = "omni_montage_v1"
id = "custom-8ch"
name = "Custom 8ch"
[compatibility]
channel_count = 8
targets = ["esp32"]
mapping_policy = "partial"
[layout]
channels = [
    { ch = 1, electrode = "Fp1", kind = "EEG" },
    { ch = 2, electrode = "Fp2", kind = "EEG" },
]
"#;
        let parsed = call(json!({"command": "parse_montage_toml", "toml": custom_toml}));
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["value"]["montage"]["id"], "custom-8ch");

        let resolved = call(json!({
            "command": "resolve_montage",
            "montage_id": "easycap-32ch-a71-20261125",
            "topology": "stm32"
        }));
        assert_eq!(resolved["ok"], true);
        let channels = resolved["value"]["channels"].as_array().unwrap();
        assert_eq!(channels.len(), 32);

        let expected = [
            "FP2", "F4", "C4", "P4", "O2", "F8", "T8", "P8", "P7", "T7", "F7", "O1", "P3", "C3",
            "F3", "FP1", "Cz", "IO", "FC2", "CP2", "FC6", "CP6", "FT10", "TP10", "TP9", "FT9",
            "CP5", "FC5", "CP1", "FC1", "Pz", "Fz",
        ];
        for (idx0, name) in expected.iter().enumerate() {
            let ch = &channels[idx0];
            assert_eq!(ch["column"].as_u64(), Some((idx0 + 1) as u64));
            assert_eq!(ch["Index0"].as_u64(), Some(idx0 as u64));
            assert_eq!(ch["physical_channel"].as_u64(), Some((idx0 + 1) as u64));
            assert_eq!(ch["name"].as_str(), Some(*name));
            assert_eq!(ch["mapped"].as_bool(), Some(true));
        }

        let io = call(json!({
            "command": "montage_channel_index",
            "montage_id": "easycap-32ch-a71-20261125",
            "topology": "stm32",
            "query": "IO"
        }));
        assert_eq!(io["ok"], true);
        assert_eq!(io["value"]["column"].as_u64(), Some(18));
        assert_eq!(io["value"]["Index0"].as_u64(), Some(17));

        let fp2 = call(json!({
            "command": "montage_channel_index",
            "montage_id": "easycap-32ch-a71-20261125",
            "topology": "stm32",
            "query": "FP2"
        }));
        assert_eq!(fp2["ok"], true);
        assert_eq!(fp2["value"]["column"].as_u64(), Some(1));
        assert_eq!(fp2["value"]["Index0"].as_u64(), Some(0));

        let display_order = resolved["value"]["display_order"].as_array().unwrap();
        let display_order0 = resolved["value"]["display_order_index0"]
            .as_array()
            .unwrap();
        assert_eq!(display_order.len(), 32);
        assert_eq!(display_order0.len(), 32);
        for (one, zero) in display_order.iter().zip(display_order0.iter()) {
            assert_eq!(one.as_u64().unwrap(), zero.as_u64().unwrap() + 1);
        }
    }

    #[test]
    fn simulated_stm32_session_montage_busy_rejection_and_tail_batch_isolation() {
        use omnibci_sdk::transport::{Command, Event};

        let device = stm32_session::Device::connect_with_driver(
            Duration::from_secs(2),
            |commands, events| {
                std::thread::spawn(move || {
                    events.send(Event::Connected("simulated".into())).unwrap();
                    events
                        .send(Event::Stm32Configured(Ok(Stm32Configuration::default())))
                        .unwrap();
                    let mut seq = 1u32;
                    while let Ok(command) = commands.recv() {
                        match command {
                            Command::Write(b) if b == b"b" => {
                                let _ = events.send(Event::Stm32Started(Ok(())));
                                let mut pkt = vec![0u8; 128];
                                pkt[..4].copy_from_slice(&[0xA5, 0x5A, 3, 1]);
                                pkt[4..8].copy_from_slice(&seq.to_le_bytes());
                                pkt[8..12].copy_from_slice(&12000u32.to_le_bytes());
                                for i in [12, 15, 18, 21] {
                                    pkt[i] = 0xC0;
                                }
                                pkt[24] = 3;
                                pkt[125] = 4;
                                let crc = omnibci_sdk::protocol::crc16_ccitt(&pkt[..126]);
                                pkt[126..].copy_from_slice(&crc.to_le_bytes());
                                seq += 1;
                                let _ = events.send(Event::Bytes(pkt));
                            }
                            Command::StopAndDrain => {
                                let _ = events.send(Event::Stm32Stopped(Ok(())));
                            }
                            Command::Disconnect | Command::Shutdown => {
                                let _ = events.send(Event::Disconnected);
                                break;
                            }
                            _ => {}
                        }
                    }
                })
            },
            None,
        )
        .unwrap();

        let handle = {
            let mut state = registry().lock().unwrap();
            state.next += 1;
            let handle = state.next;
            state.devices.insert(handle, Backend::Stm32(device));
            handle
        };

        // Available montages include raw and EasyCap 32ch.
        let avail = call(json!({"command": "available_montages", "handle": handle}));
        assert_eq!(avail["ok"], true);
        let avail_ids: Vec<&str> = avail["value"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].as_str().unwrap())
            .collect();
        assert!(avail_ids.contains(&"raw"));
        assert!(avail_ids.contains(&"easycap-32ch-a71-20261125"));

        // Set EasyCap montage while Ready.
        let set_res = call(json!({
            "command": "set_montage",
            "handle": handle,
            "selection": "easycap-32ch-a71-20261125"
        }));
        assert_eq!(set_res["ok"], true);
        assert_eq!(set_res["value"]["id"], "easycap-32ch-a71-20261125");

        let io = call(json!({
            "command": "channel_index",
            "handle": handle,
            "name": "IO"
        }));
        assert_eq!(io["ok"], true);
        assert_eq!(io["value"]["column"].as_u64(), Some(18));
        assert_eq!(io["value"]["Index0"].as_u64(), Some(17));

        let phys1 = call(json!({
            "command": "channel_index_by_physical",
            "handle": handle,
            "physical_channel": 1
        }));
        assert_eq!(phys1["ok"], true);
        assert_eq!(phys1["value"]["column"].as_u64(), Some(1));
        assert_eq!(phys1["value"]["Index0"].as_u64(), Some(0));

        let eog = call(json!({
            "command": "indices_by_kind",
            "handle": handle,
            "kind": "EOG"
        }));
        assert_eq!(eog["ok"], true);
        assert_eq!(eog["value"]["columns"], json!([18]));
        assert_eq!(eog["value"]["Index0"], json!([17]));

        // Start streaming; set_montage must be rejected while streaming.
        assert_eq!(
            call(json!({"command": "start", "handle": handle}))["ok"],
            true
        );
        let busy = call(json!({
            "command": "set_montage",
            "handle": handle,
            "selection": "raw"
        }));
        assert_eq!(busy["ok"], false);

        // Stop while tail batch is still queued, then switch montage to raw.
        assert_eq!(
            call(json!({"command": "stop", "handle": handle}))["ok"],
            true
        );
        let switched = call(json!({
            "command": "set_montage",
            "handle": handle,
            "selection": "raw"
        }));
        assert_eq!(switched["ok"], true);
        assert_eq!(switched["value"]["id"], "raw");

        // Active montage is now raw, but the tail batch queued during EasyCap streaming
        // retains its frozen EasyCap montage snapshot.
        let active = call(json!({"command": "get_active_montage", "handle": handle}));
        assert_eq!(active["ok"], true);
        assert_eq!(active["value"]["id"], "raw");

        let batch = call(json!({"command": "read", "handle": handle, "timeout": 1.0}));
        assert_eq!(batch["ok"], true, "{batch}");
        assert_eq!(batch["value"]["montage"]["id"], "easycap-32ch-a71-20261125");
        assert_eq!(batch["value"]["montage"]["channels"][17]["name"], "IO");
        assert_eq!(batch["value"]["montage"]["channels"][17]["column"], 18);
        assert_eq!(batch["value"]["montage"]["channels"][17]["Index0"], 17);

        assert_eq!(
            call(json!({"command": "close", "handle": handle}))["ok"],
            true
        );
    }
}
