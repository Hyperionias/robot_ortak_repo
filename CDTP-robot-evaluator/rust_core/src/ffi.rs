use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::arbiter::MissionArbiter;
use crate::constants::SIM_START_X;
use crate::models::{
    EvaluationReport, MissionType, RobotTelemetry, TelemetryConnectionStatus, VisionSource,
    WifiTransportProtocol,
};
use crate::report::AuditReportVault;
use crate::security::OwaspSecurityGuard;
use crate::simulation::RobotSimulationEngine;
use crate::telemetry::TelemetryStateService;
use crate::transport::{HardwareTransport, TransportEvent};
use crate::vision::AprilTagVisionTracker;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionMode {
    LiveWebSocket,
    MockSimulation,
}

pub struct RobotCoreEngine {
    pub mode: ConnectionMode,
    pub connection_status: TelemetryConnectionStatus,
    pub host: String,
    pub port: u16,
    pub protocol: WifiTransportProtocol,
    pub security: Arc<Mutex<OwaspSecurityGuard>>,
    pub transport: HardwareTransport,
    pub telemetry_state: TelemetryStateService,
    pub vision: AprilTagVisionTracker,
    pub simulation: RobotSimulationEngine,
    pub arbiter: MissionArbiter,
    pub vault: AuditReportVault,
    pub sim_vault: AuditReportVault,
}

impl RobotCoreEngine {
    pub fn new(vault_dir: Option<PathBuf>, shared_secret: Option<String>, require_hmac: bool) -> Result<Self, String> {
        let security = Arc::new(Mutex::new(OwaspSecurityGuard::new(shared_secret, require_hmac)));
        let transport = HardwareTransport::new(security.clone());
        let vault = AuditReportVault::new_with_mode(vault_dir.clone(), None, false)?;
        let sim_dir = vault_dir.map(|d| d.join("sim_reports"));
        let sim_vault = AuditReportVault::new_with_mode(sim_dir, None, true)?;
        Ok(Self {
            mode: ConnectionMode::LiveWebSocket,
            connection_status: TelemetryConnectionStatus::Disconnected,
            host: crate::constants::DEFAULT_WS_HOST.to_string(),
            port: crate::constants::DEFAULT_WS_PORT,
            protocol: WifiTransportProtocol::WebSocket,
            security,
            transport,
            telemetry_state: TelemetryStateService::new(),
            vision: AprilTagVisionTracker::new(),
            simulation: RobotSimulationEngine::new(),
            arbiter: MissionArbiter::new(),
            vault,
            sim_vault,
        })
    }

    pub fn generate_report_for_mode(&mut self, is_sim: bool) -> Result<EvaluationReport, String> {
        let analytics = serde_json::to_value(self.telemetry_state.compute_analytics())
            .unwrap_or(Value::Null);
        let frames = &self.vision.recorded_frame_logs;
        let log_hash = if frames.is_empty() {
            None
        } else {
            Some(AuditReportVault::hash_vision_log(frames))
        };
        if is_sim {
            self.sim_vault.generate_report(
                &self.arbiter.completed_results,
                analytics,
                log_hash,
                frames.len(),
            )
        } else {
            self.vault.generate_report(
                &self.arbiter.completed_results,
                analytics,
                log_hash,
                frames.len(),
            )
        }
    }

    /// Telemetri mesafesinin sıfır noktası moda bağlıdır: robotun odometrisi 0'dan,
    /// uygulama içi simülasyon `SIM_START_X` konumundan başlar. Mod değişmedikçe
    /// kullanıcının ayarladığı başlangıç noktası korunur.
    pub fn set_mode(&mut self, mode: ConnectionMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        let start_x = if mode == ConnectionMode::MockSimulation { SIM_START_X } else { 0.0 };
        self.vision.set_telemetry_origin(start_x, 0.0);
    }

    pub fn process_incoming_telemetry(&mut self, t: RobotTelemetry, world_y: f64) {
        if !self.telemetry_state.ingest(t.clone(), None) {
            return;
        }
        self.vision.odometry_along_track = self.mode != ConnectionMode::MockSimulation;
        let pose = self.vision.sync_with_telemetry(&t, world_y);
        if self.arbiter.is_evaluating {
            self.arbiter.evaluate_tick(&t, Some(&pose), 1.0, None);
        }
    }

    pub fn poll_tick(&mut self) -> Value {
        let events = self.transport.drain_events();
        for ev in events {
            match ev {
                TransportEvent::Connected => {
                    self.connection_status = TelemetryConnectionStatus::Connected;
                    self.telemetry_state
                        .sync_connection_status(TelemetryConnectionStatus::Connected);
                }
                TransportEvent::Connecting => {
                    if self.connection_status == TelemetryConnectionStatus::Connected {
                        self.connection_status = TelemetryConnectionStatus::Connecting;
                        self.telemetry_state
                            .sync_connection_status(TelemetryConnectionStatus::Connecting);
                    }
                }
                TransportEvent::Disconnected => {
                    self.connection_status = TelemetryConnectionStatus::Disconnected;
                    self.telemetry_state
                        .sync_connection_status(TelemetryConnectionStatus::Disconnected);
                    if self.arbiter.is_evaluating {
                        self.arbiter.notify_connection_timeout_violation();
                    }
                }
                TransportEvent::Unhealthy => {
                    self.connection_status = TelemetryConnectionStatus::Disconnected;
                    self.telemetry_state
                        .sync_connection_status(TelemetryConnectionStatus::Disconnected);
                    if self.arbiter.is_evaluating {
                        self.arbiter.notify_connection_timeout_violation();
                    }
                }
                TransportEvent::Telemetry(t) => {
                    if self.mode == ConnectionMode::LiveWebSocket {
                        if self.connection_status != TelemetryConnectionStatus::Connected {
                            self.connection_status = TelemetryConnectionStatus::Connected;
                            self.telemetry_state
                                .sync_connection_status(TelemetryConnectionStatus::Connected);
                        }
                        self.process_incoming_telemetry(t, 0.0);
                    }
                }
            }
        }

        if self.telemetry_state.check_watchdog(None)
            && self.telemetry_state.latest_telemetry.is_some()
            && self.connection_status != TelemetryConnectionStatus::Disconnected
        {
            self.connection_status = TelemetryConnectionStatus::TimeoutAlert;
            if self.arbiter.is_evaluating {
                self.arbiter.notify_connection_timeout_violation();
            }
        }

        self.snapshot_json()
    }

    pub fn snapshot_json(&self) -> Value {
        let metrics = self.transport.metrics();
        serde_json::json!({
            "mode": self.mode,
            "connection_status": self.connection_status,
            "host": self.host,
            "port": self.port,
            "protocol": self.protocol,
            "latest_telemetry": self.telemetry_state.latest_telemetry,
            "telemetry_analytics": self.telemetry_state.compute_analytics(),
            "vision_pose": self.vision.latest_pose,
            "vision_detection_rate": self.vision.detection_rate(),
            "vision_dock_calibrated": self.vision.is_dock_calibrated(),
            "vision_recording": self.vision.is_recording,
            "vision_frame_count": self.vision.recorded_frame_logs.len(),
            "arbiter_progress": self.arbiter.current_progress(),
            "arbiter_results": self.arbiter.completed_results,
            "g4_passed_trials": self.arbiter.g4_passed_trials_count,
            "g4_trial_results": self.arbiter.g4_trial_results,
            "simulation": self.simulation.snapshot(),
            "transport_metrics": {
                "active_protocol": metrics.active_protocol,
                "rtt_ms": metrics.rtt_ms,
                "received_packets": metrics.received_packets,
                "dropped_packets": metrics.dropped_packets,
                "corrupted_packets": metrics.corrupted_packets,
                "packet_loss_rate": metrics.packet_loss_rate(),
                "reconnect_attempts": metrics.reconnect_attempts,
                "is_circuit_breaker_open": metrics.is_circuit_breaker_open,
                "sent_commands": metrics.sent_commands,
                "acked_commands": metrics.acked_commands,
            },
        })
    }
}

// ===========================================================================
// C-ABI FFI Yüzeyi (dart:ffi tarafından doğrudan çağrılır)
// ===========================================================================

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new(r#"{"ok":false,"error":"NUL byte"}"#).unwrap())
        .into_raw()
}

fn ok_json<T: Serialize>(data: T) -> *mut c_char {
    to_c_string(serde_json::json!({ "ok": true, "data": data }).to_string())
}

fn err_json(msg: &str) -> *mut c_char {
    to_c_string(serde_json::json!({ "ok": false, "error": msg }).to_string())
}

unsafe fn cstr_to_str<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    CStr::from_ptr(ptr).to_str().ok()
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_create(
    vault_dir: *const c_char,
    shared_secret: *const c_char,
    require_hmac: bool,
) -> *mut RobotCoreEngine {
    let res = catch_unwind(|| {
        let dir = cstr_to_str(vault_dir)
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        let secret = cstr_to_str(shared_secret)
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string());
        RobotCoreEngine::new(dir, secret, require_hmac)
            .map(|e| Box::into_raw(Box::new(e)))
            .unwrap_or(std::ptr::null_mut())
    });
    res.unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_destroy(ptr: *mut RobotCoreEngine) {
    if !ptr.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            drop(Box::from_raw(ptr));
        }));
    }
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_get_snapshot(ptr: *mut RobotCoreEngine) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        ok_json(engine.poll_tick())
    }))
    .unwrap_or_else(|_| err_json("panic in get_snapshot"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_connect_real(
    ptr: *mut RobotCoreEngine,
    host: *const c_char,
    port: u16,
    protocol: *const c_char,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        let h = cstr_to_str(host)
            .unwrap_or(crate::constants::DEFAULT_WS_HOST)
            .trim()
            .to_string();
        let proto = WifiTransportProtocol::from_name(cstr_to_str(protocol).unwrap_or("ws"));
        engine.host = h.clone();
        engine.port = port;
        engine.protocol = proto;
        engine.set_mode(ConnectionMode::LiveWebSocket);
        engine.simulation.is_running = false;
        engine.connection_status = TelemetryConnectionStatus::Connecting;
        engine
            .telemetry_state
            .sync_connection_status(TelemetryConnectionStatus::Connecting);

        match engine.transport.connect(proto, h, port) {
            Ok(true) => {
                engine.connection_status = TelemetryConnectionStatus::Connected;
                engine
                    .telemetry_state
                    .sync_connection_status(TelemetryConnectionStatus::Connected);
                ok_json(true)
            }
            Ok(false) => {
                engine.connection_status = TelemetryConnectionStatus::Disconnected;
                engine
                    .telemetry_state
                    .sync_connection_status(TelemetryConnectionStatus::Disconnected);
                ok_json(false)
            }
            Err(e) => {
                engine.connection_status = TelemetryConnectionStatus::Disconnected;
                engine
                    .telemetry_state
                    .sync_connection_status(TelemetryConnectionStatus::Disconnected);
                err_json(&e)
            }
        }
    }))
    .unwrap_or_else(|_| err_json("panic in connect_real"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_connect_simulation(ptr: *mut RobotCoreEngine) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        engine.transport.disconnect();
        engine.set_mode(ConnectionMode::MockSimulation);
        engine.vision.set_source(VisionSource::TelemetryDerived);
        engine.simulation.is_running = true;
        engine.connection_status = TelemetryConnectionStatus::Connected;
        engine
            .telemetry_state
            .sync_connection_status(TelemetryConnectionStatus::Connected);
        let pkt = engine.simulation.generate_telemetry_packet();
        let wy = engine.simulation.position_y;
        engine.process_incoming_telemetry(pkt, wy);
        ok_json(engine.snapshot_json())
    }))
    .unwrap_or_else(|_| err_json("panic in connect_simulation"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_disconnect(ptr: *mut RobotCoreEngine) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        engine.transport.disconnect();
        engine.simulation.is_running = false;
        engine.set_mode(ConnectionMode::LiveWebSocket);
        engine.connection_status = TelemetryConnectionStatus::Disconnected;
        engine
            .telemetry_state
            .sync_connection_status(TelemetryConnectionStatus::Disconnected);
        if engine.arbiter.is_evaluating {
            engine.arbiter.notify_connection_timeout_violation();
        }
        ok_json(engine.snapshot_json())
    }))
    .unwrap_or_else(|_| err_json("panic in disconnect"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_sim_step(
    ptr: *mut RobotCoreEngine,
    dt_seconds: f64,
    emit_telemetry: bool,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        engine.simulation.update_physics(dt_seconds);
        if emit_telemetry
            && engine.mode == ConnectionMode::MockSimulation
            && engine.connection_status == TelemetryConnectionStatus::Connected
        {
            let pkt = engine.simulation.generate_telemetry_packet();
            let wy = engine.simulation.position_y;
            engine.process_incoming_telemetry(pkt, wy);
        }
        ok_json(engine.snapshot_json())
    }))
    .unwrap_or_else(|_| err_json("panic in sim_step"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_sim_control(
    ptr: *mut RobotCoreEngine,
    action: *const c_char,
    forward: f64,
    turn: f64,
    brake: bool,
    impulse_deg: f64,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        match cstr_to_str(action).unwrap_or("input") {
            "reset" => engine.simulation.reset(SIM_START_X, 0.0),
            "reset_at" => engine.simulation.reset(forward, turn),
            "impulse" => engine.simulation.apply_impulse(impulse_deg),
            "fall" => engine.simulation.trigger_fall(),
            "start" => engine.simulation.is_running = true,
            "stop" => engine.simulation.is_running = false,
            _ => engine.simulation.set_input(forward, turn, brake),
        }
        ok_json(engine.simulation.snapshot())
    }))
    .unwrap_or_else(|_| err_json("panic in sim_control"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_send_command(
    ptr: *mut RobotCoreEngine,
    command: *const c_char,
    params_json: *const c_char,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        if engine.connection_status != TelemetryConnectionStatus::Connected {
            return err_json("Robota bağlı değilsiniz! Komut göndermek için önce robota bağlanın.");
        }
        let cmd = cstr_to_str(command).unwrap_or("");
        let params: Option<Map<String, Value>> = cstr_to_str(params_json)
            .filter(|s| !s.trim().is_empty())
            .and_then(|s| serde_json::from_str::<Map<String, Value>>(s).ok());

        let env = match engine
            .security
            .lock()
            .unwrap()
            .create_secure_command_envelope(cmd, params, None)
        {
            Ok(e) => e,
            Err(e) => return err_json(&e),
        };

        let pose = engine.vision.latest_pose.as_ref();
        let cur_x = pose.map(|p| p.world_x).unwrap_or(0.0);
        let cur_y = pose.map(|p| p.world_y).unwrap_or(0.0);
        let cur_yaw = pose
            .map(|p| p.heading_deg)
            .or_else(|| engine.telemetry_state.latest_telemetry.as_ref().map(|t| -t.yaw_deg))
            .unwrap_or(0.0);
        engine.arbiter.register_wearable_command(
            cmd,
            Some(Utc::now().timestamp_millis()),
            cur_x,
            cur_y,
            cur_yaw,
            "Uygulama",
        );

        if engine.mode == ConnectionMode::MockSimulation {
            engine.simulation.apply_gateway_command(cmd);
            return ok_json(true);
        }
        let acked = engine.transport.send_command_with_ack(&env, 2, 450);
        ok_json(acked)
    }))
    .unwrap_or_else(|_| err_json("panic in send_command"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_vision_process_frame(
    ptr: *mut RobotCoreEngine,
    bytes: *const u8,
    len: usize,
    width: usize,
    height: usize,
    bytes_per_row: usize,
    format: u8,
) -> *mut c_char {
    if ptr.is_null() || bytes.is_null() {
        return err_json("null pointer");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        let slice = std::slice::from_raw_parts(bytes, len);
        match engine
            .vision
            .process_camera_frame(slice, width, height, bytes_per_row, format, None)
        {
            Ok(pose) => {
                if engine.arbiter.is_evaluating {
                    engine.arbiter.on_vision_pose(&pose, None);
                }
                ok_json(serde_json::json!({
                    "pose": pose,
                    "detection_rate": engine.vision.detection_rate(),
                }))
            }
            Err(e) => err_json(&e),
        }
    }))
    .unwrap_or_else(|_| err_json("panic in vision_process_frame"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_vision_action(
    ptr: *mut RobotCoreEngine,
    action: *const c_char,
    tag_id: i32,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        match cstr_to_str(action).unwrap_or("") {
            "set_camera_source" => {
                engine.vision.set_source(VisionSource::ApriltagCamera);
                ok_json(true)
            }
            "set_telemetry_source" => {
                engine.vision.set_source(VisionSource::TelemetryDerived);
                ok_json(true)
            }
            "reset_origin" => {
                engine.vision.reset_origin(None, None);
                ok_json(true)
            }
            "calibrate_dock" => ok_json(engine.vision.calibrate_dock_at_current_position()),
            "set_tag_id" => {
                if tag_id >= 0 {
                    engine.vision.target_tag_id = tag_id as usize;
                }
                ok_json(engine.vision.target_tag_id)
            }
            "clear_logs" => {
                engine.vision.clear_session_logs();
                ok_json(true)
            }
            _ => err_json("bilinmeyen vision action"),
        }
    }))
    .unwrap_or_else(|_| err_json("panic in vision_action"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_arbiter_start(
    ptr: *mut RobotCoreEngine,
    mission_code: *const c_char,
    reset_g4: bool,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        let m = MissionType::from_code(cstr_to_str(mission_code).unwrap_or("GÖREV_1"));
        // Oturum kare logları korunur (clear_previous = false)
        engine
            .vision
            .start_recording(Some(m.code().to_string()), false);
        engine.arbiter.start_mission(m, reset_g4);
        ok_json(engine.arbiter.current_progress())
    }))
    .unwrap_or_else(|_| err_json("panic in arbiter_start"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_arbiter_stop(ptr: *mut RobotCoreEngine) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        engine.vision.stop_recording();
        let is_sim = engine.mode == ConnectionMode::MockSimulation;
        let res = engine.arbiter.stop_mission_with_mode(is_sim);
        ok_json(res)
    }))
    .unwrap_or_else(|_| err_json("panic in arbiter_stop"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_arbiter_clear_results(
    ptr: *mut RobotCoreEngine,
    is_simulation: bool,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        if engine.arbiter.is_evaluating {
            return err_json("Aktif test devam ederken sonuçlar temizlenemez.");
        }
        let removed = engine.arbiter.clear_results_by_mode(is_simulation);
        if engine.arbiter.completed_results.is_empty()
            || (is_simulation && engine.mode == ConnectionMode::MockSimulation)
        {
            engine.vision.clear_session_logs();
        }
        ok_json(serde_json::json!({
            "removed": removed,
            "snapshot": engine.snapshot_json(),
        }))
    }))
    .unwrap_or_else(|_| err_json("panic in arbiter_clear_results"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_report_generate(ptr: *mut RobotCoreEngine) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        let is_sim = engine.mode == ConnectionMode::MockSimulation;
        match engine.generate_report_for_mode(is_sim) {
            Ok(r) => ok_json(r),
            Err(e) => err_json(&e),
        }
    }))
    .unwrap_or_else(|_| err_json("panic in report_generate"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_report_generate_mode(
    ptr: *mut RobotCoreEngine,
    is_simulation: bool,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        match engine.generate_report_for_mode(is_simulation) {
            Ok(r) => ok_json(r),
            Err(e) => err_json(&e),
        }
    }))
    .unwrap_or_else(|_| err_json("panic in report_generate_mode"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_report_list(ptr: *mut RobotCoreEngine) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &*ptr;
        let map_reports = |vault: &AuditReportVault| -> Vec<Value> {
            vault
                .reports
                .iter()
                .map(|r| {
                    serde_json::json!({
                        "report": r,
                        "signature_valid": AuditReportVault::verify_report_signature(r),
                    })
                })
                .collect()
        };
        let real_reports = map_reports(&engine.vault);
        let sim_reports = map_reports(&engine.sim_vault);
        let mut combined = real_reports.clone();
        combined.extend(sim_reports.iter().cloned());
        ok_json(serde_json::json!({
            "persistent": engine.vault.is_persistent(),
            "chain_valid": engine.vault.verify_chain(),
            "sim_chain_valid": engine.sim_vault.verify_chain(),
            "corrupted_files": engine.vault.corrupted_files,
            "sim_corrupted_files": engine.sim_vault.corrupted_files,
            "real_reports": real_reports,
            "sim_reports": sim_reports,
            "reports": combined,
        }))
    }))
    .unwrap_or_else(|_| err_json("panic in report_list"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_report_export(
    ptr: *mut RobotCoreEngine,
    report_id: *const c_char,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &*ptr;
        let id = cstr_to_str(report_id).unwrap_or("");
        if engine.vault.reports.iter().any(|r| r.report_id == id) {
            match engine.vault.export_report(id) {
                Ok(paths) => ok_json(paths),
                Err(e) => err_json(&e),
            }
        } else {
            match engine.sim_vault.export_report(id) {
                Ok(paths) => ok_json(paths),
                Err(e) => err_json(&e),
            }
        }
    }))
    .unwrap_or_else(|_| err_json("panic in report_export"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_report_delete(
    ptr: *mut RobotCoreEngine,
    report_id: *const c_char,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        let id = cstr_to_str(report_id).unwrap_or("");
        match engine.vault.delete_report(id) {
            Ok(true) => return ok_json(true),
            Ok(false) => {}
            Err(e) => return err_json(&e),
        }
        match engine.sim_vault.delete_report(id) {
            Ok(true) => ok_json(true),
            Ok(false) => err_json(&format!("Rapor bulunamadı: {id}")),
            Err(e) => err_json(&e),
        }
    }))
    .unwrap_or_else(|_| err_json("panic in report_delete"))
}

#[no_mangle]
pub unsafe extern "C" fn robot_core_report_clear_vault(
    ptr: *mut RobotCoreEngine,
    is_simulation: bool,
) -> *mut c_char {
    if ptr.is_null() {
        return err_json("null engine");
    }
    catch_unwind(AssertUnwindSafe(|| {
        let engine = &mut *ptr;
        let res = if is_simulation {
            engine.sim_vault.clear_all()
        } else {
            engine.vault.clear_all()
        };
        match res {
            Ok(deleted) => ok_json(serde_json::json!({ "deleted": deleted })),
            Err(e) => err_json(&e),
        }
    }))
    .unwrap_or_else(|_| err_json("panic in report_clear_vault"))
}
