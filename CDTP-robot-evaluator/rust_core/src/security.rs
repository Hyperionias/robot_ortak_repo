use std::collections::{HashSet, VecDeque};

use base64::Engine;
use chrono::Utc;
use hmac::{Hmac, Mac};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::Sha256;

use crate::constants::GROUP_NAME;

type HmacSha256 = Hmac<Sha256>;

const ALLOWED_COMMANDS: &[&str] = &[
    "CMD_FORWARD",
    "CMD_BACKWARD",
    "CMD_LEFT",
    "CMD_RIGHT",
    "CMD_STOP",
    "CMD_START_AUTODOCK",
    "CMD_RESET",
    "CMD_EMERGENCY_STOP",
    "PING",
    "PONG",
    "ACK",
    "NACK",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiGatewayAuditRecord {
    pub timestamp_ms: i64,
    pub endpoint: String,
    pub action: String,
    pub is_authorized: bool,
    pub details: String,
}

#[derive(Debug, Clone)]
pub struct TokenBucketRateLimiter {
    pub capacity: f64,
    pub refill_per_sec: f64,
    available: f64,
    last_refill_ms: i64,
}

impl TokenBucketRateLimiter {
    pub fn new(capacity: usize, refill_per_sec: f64) -> Self {
        Self {
            capacity: capacity as f64,
            refill_per_sec,
            available: capacity as f64,
            last_refill_ms: Utc::now().timestamp_millis(),
        }
    }

    pub fn try_consume(&mut self, tokens: f64) -> bool {
        let now = Utc::now().timestamp_millis();
        let elapsed_s = ((now - self.last_refill_ms).max(0) as f64) / 1000.0;
        if elapsed_s > 0.0 {
            self.available = (self.available + elapsed_s * self.refill_per_sec).min(self.capacity);
            self.last_refill_ms = now;
        }
        if self.available >= tokens {
            self.available -= tokens;
            true
        } else {
            false
        }
    }
}

pub struct OwaspSecurityGuard {
    shared_secret: String,
    pub max_payload_bytes: usize,
    pub max_json_depth: usize,
    pub require_hmac: bool,
    used_nonces: HashSet<String>,
    nonce_order: VecDeque<String>,
    last_incoming_packet_id: i64,
    pub command_limiter: TokenBucketRateLimiter,
    pub telemetry_limiter: TokenBucketRateLimiter,
    pub audit_trail: Vec<ApiGatewayAuditRecord>,
    pub active_session_token: String,
    pub authorized_requests: usize,
    pub blocked_requests: usize,
}

impl OwaspSecurityGuard {
    pub fn new(shared_secret: Option<String>, require_hmac: bool) -> Self {
        let secret = shared_secret.unwrap_or_else(|| {
            std::env::var("ROBOT_HMAC_SECRET")
                .unwrap_or_else(|_| "YTU_CDTP_GRUP27_ROBOT_HMAC_SECRET_KEY_2026".to_string())
        });
        let mut guard = Self {
            shared_secret: secret,
            max_payload_bytes: 4096,
            max_json_depth: 6,
            require_hmac,
            used_nonces: HashSet::new(),
            nonce_order: VecDeque::new(),
            last_incoming_packet_id: -1,
            command_limiter: TokenBucketRateLimiter::new(20, 15.0),
            telemetry_limiter: TokenBucketRateLimiter::new(15, 10.0),
            audit_trail: Vec::new(),
            active_session_token: String::new(),
            authorized_requests: 0,
            blocked_requests: 0,
        };
        guard.active_session_token =
            guard.issue_session_token("MODUL_D_REFEREE_CONSOLE", "ADMIN_ARBITER", 3_600_000);
        guard
    }

    pub fn set_shared_secret(&mut self, secret: String) {
        if !secret.trim().is_empty() {
            self.shared_secret = secret;
            self.active_session_token =
                self.issue_session_token("MODUL_D_REFEREE_CONSOLE", "ADMIN_ARBITER", 3_600_000);
        }
    }

    pub fn compute_hmac_sha256(&self, data: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(self.shared_secret.as_bytes())
            .expect("HMAC accepts any key size");
        mac.update(data.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    pub fn constant_time_eq(a: &str, b: &str) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let mut diff = 0u8;
        for (x, y) in a.bytes().zip(b.bytes()) {
            diff |= x ^ y;
        }
        diff == 0
    }

    pub fn issue_session_token(&self, client_id: &str, role: &str, ttl_ms: i64) -> String {
        let now_ms = Utc::now().timestamp_millis();
        let exp_ms = now_ms + ttl_ms;
        let b64 = base64::engine::general_purpose::URL_SAFE;
        let header = b64.encode(r#"{"alg":"HS256","typ":"JWT"}"#.as_bytes());
        let payload_json = serde_json::json!({
            "sub": client_id,
            "role": role,
            "grp": GROUP_NAME,
            "iat": now_ms,
            "exp": exp_ms,
        })
        .to_string();
        let payload = b64.encode(payload_json.as_bytes());
        let unsigned = format!("{header}.{payload}");
        let sig = self.compute_hmac_sha256(&unsigned);
        format!("{unsigned}.{sig}")
    }

    pub fn verify_session_token(&self, token: &str, current_ms: Option<i64>) -> bool {
        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() != 3 {
            return false;
        }
        let unsigned = format!("{}.{}", parts[0], parts[1]);
        let expected = self.compute_hmac_sha256(&unsigned);
        if !Self::constant_time_eq(parts[2], &expected) {
            return false;
        }
        let decoded = base64::engine::general_purpose::URL_SAFE
            .decode(parts[1])
            .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(parts[1]));
        let Ok(bytes) = decoded else { return false };
        let Ok(claims) = serde_json::from_slice::<Value>(&bytes) else {
            return false;
        };
        let exp = claims.get("exp").and_then(|v| v.as_i64()).unwrap_or(0);
        let now = current_ms.unwrap_or_else(|| Utc::now().timestamp_millis());
        now <= exp
    }

    pub fn sign_json_map(&self, map: &Map<String, Value>) -> String {
        let mut keys: Vec<&String> = map.keys().filter(|k| *k != "hmac").collect();
        keys.sort();
        let mut canonical = String::new();
        for k in keys {
            let val_str = match &map[k] {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            canonical.push_str(&format!("{k}={val_str}|"));
        }
        self.compute_hmac_sha256(&canonical)
    }

    pub fn verify_json_hmac(&self, map: &Map<String, Value>) -> bool {
        let Some(incoming) = map.get("hmac").and_then(|v| v.as_str()) else {
            return false;
        };
        if incoming.is_empty() {
            return false;
        }
        let expected = self.sign_json_map(map);
        Self::constant_time_eq(incoming, &expected)
    }

    pub fn create_secure_command_envelope(
        &mut self,
        command: &str,
        params: Option<Map<String, Value>>,
        override_token: Option<&str>,
    ) -> Result<Map<String, Value>, String> {
        let normalized = command.trim().to_uppercase();
        if !ALLOWED_COMMANDS.contains(&normalized.as_str()) {
            self.blocked_requests += 1;
            let msg = format!("OWASP Engeli: İzin verilmeyen komut ({normalized}).");
            self.record_audit("/api/v1/robot/command", &normalized, false, &msg);
            return Err(msg);
        }
        let token = override_token
            .unwrap_or(&self.active_session_token)
            .to_string();
        if !self.verify_session_token(&token, None) {
            self.blocked_requests += 1;
            let msg = "OWASP Engeli: Geçersiz veya süresi dolmuş kimlik doğrulama tokenı.".to_string();
            self.record_audit("/api/v1/robot/command", &normalized, false, &msg);
            return Err(msg);
        }
        if !self.command_limiter.try_consume(1.0) {
            self.blocked_requests += 1;
            let msg = "OWASP Engeli: Komut gönderim hız sınırı (Rate Limit) aşıldı.".to_string();
            self.record_audit("/api/v1/robot/command", &normalized, false, &msg);
            return Err(msg);
        }

        let now_ms = Utc::now().timestamp_millis();
        let nonce = Self::generate_nonce();
        let mut env = Map::new();
        env.insert(
            "command_id".into(),
            Value::from(format!("CMD-{now_ms}-{}", &nonce[..4])),
        );
        env.insert("command".into(), Value::from(normalized.clone()));
        if let Some(p) = params {
            if !p.is_empty() {
                env.insert("params".into(), Value::Object(Self::sanitize_params(p)?));
            }
        }
        env.insert("timestamp_ms".into(), Value::from(now_ms));
        env.insert("nonce".into(), Value::from(nonce));
        env.insert("auth_token".into(), Value::from(token));
        let hmac = self.sign_json_map(&env);
        env.insert("hmac".into(), Value::from(hmac.clone()));

        self.authorized_requests += 1;
        self.record_audit(
            "/api/v1/robot/command",
            &normalized,
            true,
            &format!("Komut imzalandı (HMAC: {}...)", &hmac[..8]),
        );
        Ok(env)
    }

    /// Gelen ham JSON çerçevesini boyut, derinlik, HMAC (katı mod!), nonce ve sıra numarasına göre doğrular.
    pub fn validate_and_parse_incoming_frame(
        &mut self,
        raw_payload: &str,
        enforce_rate_limit: bool,
        enforce_monotonic_sequence: bool,
    ) -> Result<Map<String, Value>, String> {
        if enforce_rate_limit && !self.telemetry_limiter.try_consume(1.0) {
            return Err("OWASP Engeli: Gelen veri akışı Rate Limit sınırını aştı.".into());
        }
        let byte_len = raw_payload.len();
        if byte_len == 0 || byte_len > self.max_payload_bytes {
            return Err(format!(
                "OWASP Engeli: Paket boyutu geçersiz ({byte_len} byte, maks: {}).",
                self.max_payload_bytes
            ));
        }
        if raw_payload.contains('\0') {
            return Err("OWASP Engeli: Null-byte enjeksiyonu tespit edildi.".into());
        }
        let parsed: Value = serde_json::from_str(raw_payload)
            .map_err(|e| format!("Güvenli JSON ayrıştırma hatası: {e}"))?;
        let map = parsed
            .as_object()
            .cloned()
            .ok_or_else(|| "JSON kök nesnesi Map olmalıdır.".to_string())?;
        if Self::compute_json_depth(&Value::Object(map.clone()), 1) > self.max_json_depth {
            return Err(format!(
                "OWASP Engeli: JSON yuvalanma derinliği sınırı ({}) aşıldı.",
                self.max_json_depth
            ));
        }

        // Denetim Düzeltmesi (#9): `require_hmac` açıksa `hmac` alanı zorunludur;
        // alan silinerek imza kontrolü atlatılamaz!
        if self.require_hmac {
            if !self.verify_json_hmac(&map) {
                return Err("OWASP Engeli: HMAC-SHA256 paket imzası eksik veya geçersiz!".into());
            }
        } else if map.contains_key("hmac") && !self.verify_json_hmac(&map) {
            return Err("OWASP Engeli: HMAC-SHA256 paket imzası geçersiz!".into());
        }

        if let Some(nonce_val) = map.get("nonce") {
            let nonce = match nonce_val {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            if self.used_nonces.contains(&nonce) {
                return Err(
                    "OWASP Engeli: Tekrarlanan paket (Replay Attack - Nonce tekrar kullanımı) reddedildi."
                        .into(),
                );
            }
            self.used_nonces.insert(nonce.clone());
            self.nonce_order.push_back(nonce);
            if self.nonce_order.len() > 500 {
                if let Some(oldest) = self.nonce_order.pop_front() {
                    self.used_nonces.remove(&oldest);
                }
            }
        }

        if enforce_monotonic_sequence {
            if let Some(pkg_id) = map.get("packet_id").and_then(|v| v.as_i64()) {
                if self.last_incoming_packet_id >= 0 && pkg_id <= self.last_incoming_packet_id {
                    return Err(format!(
                        "OWASP Engeli: Eski sıra numaralı paket ({pkg_id} <= {}).",
                        self.last_incoming_packet_id
                    ));
                }
                self.last_incoming_packet_id = pkg_id;
            }
        }

        Ok(map)
    }

    pub fn reset_sequence_tracking(&mut self) {
        self.last_incoming_packet_id = -1;
        self.used_nonces.clear();
        self.nonce_order.clear();
    }

    fn record_audit(&mut self, endpoint: &str, action: &str, authorized: bool, details: &str) {
        self.audit_trail.push(ApiGatewayAuditRecord {
            timestamp_ms: Utc::now().timestamp_millis(),
            endpoint: endpoint.to_string(),
            action: action.to_string(),
            is_authorized: authorized,
            details: details.to_string(),
        });
        if self.audit_trail.len() > 100 {
            self.audit_trail.remove(0);
        }
    }

    fn sanitize_params(params: Map<String, Value>) -> Result<Map<String, Value>, String> {
        let mut clean = Map::new();
        for (k, v) in params {
            let key: String = k
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            match v {
                Value::Number(n) => {
                    if let Some(f) = n.as_f64() {
                        if !f.is_finite() {
                            return Err("Parametre NaN veya Infinite olamaz.".into());
                        }
                    }
                    clean.insert(key, Value::Number(n));
                }
                Value::Bool(b) => {
                    clean.insert(key, Value::Bool(b));
                }
                Value::String(s) => {
                    let truncated: String = s.chars().take(128).collect();
                    clean.insert(key, Value::String(truncated));
                }
                _ => {}
            }
        }
        Ok(clean)
    }

    fn compute_json_depth(node: &Value, current: usize) -> usize {
        if current > 7 {
            return current;
        }
        match node {
            Value::Object(map) => map
                .values()
                .map(|v| Self::compute_json_depth(v, current + 1))
                .max()
                .unwrap_or(current),
            Value::Array(arr) => arr
                .iter()
                .map(|v| Self::compute_json_depth(v, current + 1))
                .max()
                .unwrap_or(current),
            _ => current,
        }
    }

    fn generate_nonce() -> String {
        let mut bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut bytes);
        hex::encode(bytes)
    }
}
