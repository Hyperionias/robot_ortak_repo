use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::constants::{
    GROUP_NAME, MAX_ALLOWED_VOLTAGE, MAX_PITCH_FAIL_DEG, MODULE_RESPONSIBLE,
    TOTAL_EVALUATION_SCORE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RobotState {
    Idle,
    Balancing,
    MovingForward,
    MovingBackward,
    TurningLeft,
    TurningRight,
    StationDocking,
    Charging,
    Recovering,
    Fallen,
    EmergencyStop,
}

impl RobotState {
    pub fn wire_name(&self) -> &'static str {
        match self {
            Self::Idle => "IDLE",
            Self::Balancing => "BALANCING",
            Self::MovingForward => "MOVING_FORWARD",
            Self::MovingBackward => "MOVING_BACKWARD",
            Self::TurningLeft => "TURNING_LEFT",
            Self::TurningRight => "TURNING_RIGHT",
            Self::StationDocking => "STATION_DOCKING",
            Self::Charging => "CHARGING",
            Self::Recovering => "RECOVERING",
            Self::Fallen => "FALLEN",
            Self::EmergencyStop => "EMERGENCY_STOP",
        }
    }

    pub fn from_str_flexible(s: Option<&str>) -> Self {
        match s.map(|v| v.trim().to_uppercase()).as_deref() {
            Some("BALANCING") => Self::Balancing,
            Some("MOVING_FORWARD") => Self::MovingForward,
            Some("MOVING_BACKWARD") => Self::MovingBackward,
            Some("TURNING_LEFT") => Self::TurningLeft,
            Some("TURNING_RIGHT") => Self::TurningRight,
            Some("STATION_DOCKING") => Self::StationDocking,
            Some("CHARGING") => Self::Charging,
            Some("RECOVERING") => Self::Recovering,
            Some("FALLEN") => Self::Fallen,
            Some("EMERGENCY_STOP") => Self::EmergencyStop,
            _ => Self::Idle,
        }
    }

    pub fn is_moving(&self) -> bool {
        matches!(
            self,
            Self::MovingForward | Self::MovingBackward | Self::TurningLeft | Self::TurningRight
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MissionType {
    #[serde(rename = "GÖREV_1")]
    StaticBalance,
    #[serde(rename = "GÖREV_2")]
    WearableControl,
    #[serde(rename = "GÖREV_3")]
    AutoDockingCharge,
    #[serde(rename = "GÖREV_4")]
    IntegratedMission,
}

impl MissionType {
    pub fn code(&self) -> &'static str {
        match self {
            Self::StaticBalance => "GÖREV_1",
            Self::WearableControl => "GÖREV_2",
            Self::AutoDockingCharge => "GÖREV_3",
            Self::IntegratedMission => "GÖREV_4",
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            Self::StaticBalance => "Statik Denge & Temel Hareket",
            Self::WearableControl => "Giyilebilir Komut Doğrulama",
            Self::AutoDockingCharge => "Otomatik Şarj Doğrulama",
            Self::IntegratedMission => "Bütünleşik Görev & Tekrarlanabilirlik",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code.trim().to_uppercase().as_str() {
            "GÖREV_2" | "GOREV_2" | "WEARABLE_CONTROL" | "WEARABLECONTROL" => Self::WearableControl,
            "GÖREV_3" | "GOREV_3" | "AUTO_DOCKING_CHARGE" | "AUTODOCKINGCHARGE" => {
                Self::AutoDockingCharge
            }
            "GÖREV_4" | "GOREV_4" | "INTEGRATED_MISSION" | "INTEGRATEDMISSION" => {
                Self::IntegratedMission
            }
            _ => Self::StaticBalance,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MotionClassification {
    StaticBalance,
    MovingForward,
    MovingBackward,
    TurningRight,
    TurningLeft,
    Recovering,
    Lost,
}

impl MotionClassification {
    pub fn label(&self) -> &'static str {
        match self {
            Self::StaticBalance => "STATİK DENGE",
            Self::MovingForward => "İLERİ HAREKET",
            Self::MovingBackward => "GERİ HAREKET",
            Self::TurningRight => "SAĞA DÖNÜŞ",
            Self::TurningLeft => "SOLA DÖNÜŞ",
            Self::Recovering => "TOPARLANMA",
            Self::Lost => "HEDEF KAYIP",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VisionSource {
    ApriltagCamera,
    TelemetryDerived,
}

impl VisionSource {
    pub fn label(&self) -> &'static str {
        match self {
            Self::ApriltagCamera => "KAMERA (AprilTag)",
            Self::TelemetryDerived => "SİMÜLASYON (telemetri)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TelemetryConnectionStatus {
    Disconnected,
    Connecting,
    Connected,
    TimeoutAlert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WifiTransportProtocol {
    WebSocketSecure,
    WebSocket,
    UdpDatagram,
    TcpSocket,
    RestHttp,
}

impl WifiTransportProtocol {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_lowercase().as_str() {
            "websocketsecure" | "wss" => Self::WebSocketSecure,
            "udpdatagram" | "udp" => Self::UdpDatagram,
            "tcpsocket" | "tcp" => Self::TcpSocket,
            "resthttp" | "rest" => Self::RestHttp,
            _ => Self::WebSocket,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryValidationResult {
    pub is_valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RobotTelemetry {
    pub timestamp_ms: i64,
    pub packet_id: i64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
    pub yaw_deg: f64,
    pub battery_pct: i32,
    pub battery_voltage_v: f64,
    pub is_charging: bool,
    pub hardware_chg_pin: i32,
    pub robot_state: RobotState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command_latency_ms: Option<i64>,
    pub distance_traveled_m: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crc: Option<u16>,
}

impl RobotTelemetry {
    pub fn from_json_map(map: &Map<String, Value>) -> Self {
        fn get_val<'a>(m: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
            keys.iter().find_map(|k| m.get(*k))
        }
        fn as_f64(v: Option<&Value>, def: f64) -> f64 {
            match v {
                Some(Value::Number(n)) => n.as_f64().unwrap_or(def),
                Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(def),
                _ => def,
            }
        }
        fn as_i64(v: Option<&Value>, def: i64) -> i64 {
            match v {
                Some(Value::Number(n)) => n
                    .as_i64()
                    .or_else(|| n.as_f64().map(|f| f as i64))
                    .unwrap_or(def),
                Some(Value::String(s)) => s.trim().parse::<i64>().unwrap_or(def),
                _ => def,
            }
        }
        fn as_bool(v: Option<&Value>, def: bool) -> bool {
            match v {
                Some(Value::Bool(b)) => *b,
                Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
                Some(Value::String(s)) => {
                    let t = s.trim().to_lowercase();
                    t == "true" || t == "1"
                }
                _ => def,
            }
        }

        let now_ms = Utc::now().timestamp_millis();
        let timestamp_ms = as_i64(
            get_val(map, &["timestamp_ms", "timestamp", "timestampMs"]),
            now_ms,
        );
        let packet_id = as_i64(get_val(map, &["packet_id", "packetId"]), 0);
        let pitch_deg = as_f64(get_val(map, &["pitch_deg", "pitch"]), 0.0);
        let roll_deg = as_f64(get_val(map, &["roll_deg", "roll"]), 0.0);
        let yaw_deg = as_f64(get_val(map, &["yaw_deg", "yaw"]), 0.0);
        let battery_pct = as_i64(
            get_val(map, &["battery_pct", "battery_level", "batteryLevel"]),
            0,
        ) as i32;
        let battery_voltage_v = as_f64(
            get_val(
                map,
                &["battery_voltage_v", "battery_voltage", "batteryVoltage"],
            ),
            12.0,
        );
        let is_charging = as_bool(get_val(map, &["is_charging", "isCharging"]), false);
        let hardware_chg_pin = as_i64(
            get_val(map, &["hardware_chg_pin", "hardwareChgPin"]),
            if is_charging { 1 } else { 0 },
        ) as i32;
        let state_str = get_val(map, &["robot_state", "robotState", "state"]).and_then(|v| v.as_str());
        let robot_state = RobotState::from_str_flexible(state_str);
        let last_command = get_val(map, &["last_command", "lastCommand"])
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let command_latency_ms =
            get_val(map, &["command_latency_ms", "commandLatencyMs"]).map(|v| as_i64(Some(v), 0));
        let distance_traveled_m = as_f64(
            get_val(
                map,
                &["distance_traveled_m", "distance_traveled", "distanceTraveled"],
            ),
            0.0,
        );
        let crc = map.get("crc").map(|v| as_i64(Some(v), 0) as u16);

        Self {
            timestamp_ms,
            packet_id,
            pitch_deg,
            roll_deg,
            yaw_deg,
            battery_pct,
            battery_voltage_v,
            is_charging,
            hardware_chg_pin,
            robot_state,
            last_command,
            command_latency_ms,
            distance_traveled_m,
            crc,
        }
    }

    pub fn to_wire_map_without_crc(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("timestamp_ms".into(), Value::from(self.timestamp_ms));
        m.insert("packet_id".into(), Value::from(self.packet_id));
        m.insert("pitch_deg".into(), Value::from(round_to(self.pitch_deg, 2)));
        m.insert("roll_deg".into(), Value::from(round_to(self.roll_deg, 2)));
        m.insert("yaw_deg".into(), Value::from(round_to(self.yaw_deg, 2)));
        m.insert("battery_pct".into(), Value::from(self.battery_pct));
        m.insert(
            "battery_voltage_v".into(),
            Value::from(round_to(self.battery_voltage_v, 2)),
        );
        m.insert("is_charging".into(), Value::from(self.is_charging));
        m.insert("hardware_chg_pin".into(), Value::from(self.hardware_chg_pin));
        m.insert(
            "robot_state".into(),
            Value::from(self.robot_state.wire_name()),
        );
        if let Some(ref cmd) = self.last_command {
            m.insert("last_command".into(), Value::from(cmd.clone()));
        }
        if let Some(lat) = self.command_latency_ms {
            m.insert("command_latency_ms".into(), Value::from(lat));
        }
        m.insert(
            "distance_traveled_m".into(),
            Value::from(round_to(self.distance_traveled_m, 3)),
        );
        m
    }

    pub fn calculate_crc16(map: &Map<String, Value>) -> u16 {
        let mut keys: Vec<&String> = map.keys().collect();
        keys.sort();
        let mut buf = String::new();
        for k in keys {
            if k == "crc" {
                continue;
            }
            let val_str = match &map[k] {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            buf.push_str(&format!("{k}:{val_str};"));
        }
        let mut crc: u16 = 0xFFFF;
        for byte in buf.as_bytes() {
            crc ^= *byte as u16;
            for _ in 0..8 {
                if (crc & 0x0001) != 0 {
                    crc = (crc >> 1) ^ 0xA001;
                } else {
                    crc >>= 1;
                }
            }
        }
        crc & 0xFFFF
    }

    pub fn validate(&self) -> TelemetryValidationResult {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        if self.timestamp_ms <= 0 {
            errors.push(format!("Geçersiz zaman damgası: {}", self.timestamp_ms));
        }
        if !self.pitch_deg.is_finite() || self.pitch_deg < -90.0 || self.pitch_deg > 90.0 {
            errors.push(format!(
                "Eğim açısı (pitch) fiziksel sınırların dışında: {}°",
                self.pitch_deg
            ));
        }
        if self.pitch_deg.abs() >= MAX_PITCH_FAIL_DEG {
            warnings.push(format!(
                "Robot gövde açısı devrilme eşiğini aştı: {:.1}°",
                self.pitch_deg
            ));
        }
        if self.battery_pct < 0 || self.battery_pct > 100 {
            errors.push(format!(
                "Batarya şarj yüzdesi 0-100 aralığında değil: {}%",
                self.battery_pct
            ));
        }
        if !self.battery_voltage_v.is_finite()
            || self.battery_voltage_v < 0.0
            || self.battery_voltage_v > MAX_ALLOWED_VOLTAGE
        {
            errors.push(format!(
                "Sistem gerilimi şartname azami limitini (24V) aştı veya negatif: {:.2}V",
                self.battery_voltage_v
            ));
        }
        if self.is_charging && self.hardware_chg_pin == 0 {
            warnings.push(
                "Donanımsal CHG Uyarısı: Yazılımsal şarj bayrağı aktif fakat donanımsal CHG pini LOW (0)."
                    .into(),
            );
        }
        if let Some(crc) = self.crc {
            let expected = Self::calculate_crc16(&self.to_wire_map_without_crc());
            if crc != expected {
                errors.push(format!(
                    "CRC16 sağlama toplamı uyuşmuyor: beklenen={expected}, gelen={crc}"
                ));
            }
        }

        TelemetryValidationResult {
            is_valid: errors.is_empty(),
            errors,
            warnings,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestResult {
    pub test_id: String,
    pub mission_code: String,
    pub mission_title: String,
    pub is_passed: bool,
    pub score: i32,
    pub elapsed_seconds: f64,
    pub measured_distance_m: Option<f64>,
    pub max_pitch_deviation_deg: Option<f64>,
    pub summary_notes: String,
    pub executed_at: String, // Always UTC ISO-8601 (RFC3339 Z)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_simulation: bool,
}

impl TestResult {
    pub fn mission_type(&self) -> MissionType {
        MissionType::from_code(&self.mission_code)
    }

    pub fn new_utc(
        test_id: String,
        mission: MissionType,
        is_passed: bool,
        score: i32,
        elapsed_seconds: f64,
        measured_distance_m: Option<f64>,
        max_pitch_deviation_deg: Option<f64>,
        summary_notes: String,
    ) -> Self {
        Self {
            test_id,
            mission_code: mission.code().to_string(),
            mission_title: mission.title().to_string(),
            is_passed,
            score,
            elapsed_seconds: round_to(elapsed_seconds, 2),
            measured_distance_m: measured_distance_m.map(|d| round_to(d, 3)),
            max_pitch_deviation_deg: max_pitch_deviation_deg.map(|p| round_to(p, 2)),
            summary_notes,
            executed_at: Utc::now().to_rfc3339(),
            is_simulation: false,
        }
    }

    pub fn with_simulation(mut self, is_simulation: bool) -> Self {
        self.is_simulation = is_simulation;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationReport {
    pub schema_version: i32,
    pub report_id: String,
    pub group_name: String,
    pub module_responsible: String,
    pub created_at: String,
    pub results: Vec<TestResult>,
    pub total_score: i32,
    pub max_score: i32,
    pub is_overall_passed: bool,
    pub telemetry_summary: Value,
    pub vision_log_sha256: Option<String>,
    pub vision_frame_count: usize,
    pub previous_report_hash: Option<String>,
    pub digital_seal_hash: String,
    pub signature_ed25519: Option<String>,
    pub public_key_ed25519: Option<String>,
    #[serde(default)]
    pub is_simulation: bool,
}

impl EvaluationReport {
    #[allow(clippy::too_many_arguments)]
    pub fn new_unsigned(
        report_id: String,
        created_at: DateTime<Utc>,
        results: Vec<TestResult>,
        total_score: i32,
        max_score: i32,
        is_overall_passed: bool,
        telemetry_summary: Value,
        vision_log_sha256: Option<String>,
        vision_frame_count: usize,
        previous_report_hash: Option<String>,
    ) -> Self {
        Self::new_unsigned_internal(
            2,
            report_id,
            created_at,
            results,
            total_score,
            max_score,
            is_overall_passed,
            telemetry_summary,
            vision_log_sha256,
            vision_frame_count,
            previous_report_hash,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_unsigned_with_mode(
        report_id: String,
        created_at: DateTime<Utc>,
        results: Vec<TestResult>,
        total_score: i32,
        max_score: i32,
        is_overall_passed: bool,
        telemetry_summary: Value,
        vision_log_sha256: Option<String>,
        vision_frame_count: usize,
        previous_report_hash: Option<String>,
        is_simulation: bool,
    ) -> Self {
        Self::new_unsigned_internal(
            3,
            report_id,
            created_at,
            results,
            total_score,
            max_score,
            is_overall_passed,
            telemetry_summary,
            vision_log_sha256,
            vision_frame_count,
            previous_report_hash,
            is_simulation,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn new_unsigned_internal(
        schema_version: i32,
        report_id: String,
        created_at: DateTime<Utc>,
        results: Vec<TestResult>,
        total_score: i32,
        max_score: i32,
        is_overall_passed: bool,
        telemetry_summary: Value,
        vision_log_sha256: Option<String>,
        vision_frame_count: usize,
        previous_report_hash: Option<String>,
        is_simulation: bool,
    ) -> Self {
        let mut r = Self {
            schema_version,
            report_id,
            group_name: GROUP_NAME.to_string(),
            module_responsible: MODULE_RESPONSIBLE.to_string(),
            created_at: created_at.to_rfc3339(),
            results,
            total_score,
            max_score: if max_score > 0 {
                max_score
            } else {
                TOTAL_EVALUATION_SCORE
            },
            is_overall_passed,
            telemetry_summary,
            vision_log_sha256,
            vision_frame_count,
            previous_report_hash,
            digital_seal_hash: String::new(),
            signature_ed25519: None,
            public_key_ed25519: None,
            is_simulation,
        };
        r.digital_seal_hash = Self::compute_seal_hash(&r.sealed_payload_value());
        r
    }

    pub fn sealed_payload_value(&self) -> Value {
        let mut obj = serde_json::json!({
            "schema_version": self.schema_version,
            "report_id": self.report_id,
            "group_name": self.group_name,
            "module_responsible": self.module_responsible,
            "created_at": self.created_at,
            "results": self.results,
            "total_score": self.total_score,
            "max_score": self.max_score,
            "is_overall_passed": self.is_overall_passed,
            "telemetry_summary": self.telemetry_summary,
            "vision_log_sha256": self.vision_log_sha256,
            "vision_frame_count": self.vision_frame_count,
            "previous_report_hash": self.previous_report_hash,
        });
        if self.schema_version >= 3 {
            if let Some(map) = obj.as_object_mut() {
                map.insert("is_simulation".into(), Value::Bool(self.is_simulation));
            }
        }
        obj
    }

    pub fn canonical_json(val: &Value) -> String {
        match val {
            Value::Object(map) => {
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort();
                let parts: Vec<String> = keys
                    .into_iter()
                    .map(|k| {
                        format!(
                            "{}:{}",
                            serde_json::to_string(k).unwrap_or_default(),
                            Self::canonical_json(&map[k])
                        )
                    })
                    .collect();
                format!("{{{}}}", parts.join(","))
            }
            Value::Array(arr) => {
                let parts: Vec<String> = arr.iter().map(Self::canonical_json).collect();
                format!("[{}]", parts.join(","))
            }
            other => serde_json::to_string(other).unwrap_or_default(),
        }
    }

    pub fn compute_seal_hash(payload: &Value) -> String {
        let canon = Self::canonical_json(payload);
        let mut hasher = Sha256::new();
        hasher.update(canon.as_bytes());
        hex::encode(hasher.finalize())
    }

    pub fn verify_integrity(&self) -> bool {
        if self.digital_seal_hash.is_empty() {
            return false;
        }
        let expected = Self::compute_seal_hash(&self.sealed_payload_value());
        self.digital_seal_hash.eq_ignore_ascii_case(&expected)
    }

    pub fn public_key_fingerprint(&self) -> Option<String> {
        use base64::Engine;
        let pk_b64 = self.public_key_ed25519.as_ref()?;
        let pk_bytes = base64::engine::general_purpose::STANDARD
            .decode(pk_b64)
            .ok()?;
        let mut hasher = Sha256::new();
        hasher.update(&pk_bytes);
        let h = hex::encode(hasher.finalize()).to_uppercase();
        let prefix = &h[..16];
        Some(
            prefix
                .as_bytes()
                .chunks(4)
                .map(|c| std::str::from_utf8(c).unwrap_or(""))
                .collect::<Vec<_>>()
                .join(" "),
        )
    }
}

pub fn round_to(val: f64, decimals: u32) -> f64 {
    let factor = 10_f64.powi(decimals as i32);
    (val * factor).round() / factor
}
