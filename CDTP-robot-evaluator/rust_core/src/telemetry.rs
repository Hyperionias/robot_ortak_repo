use std::collections::VecDeque;

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::constants::MAX_DISCONNECT_TOLERANCE_MS;
use crate::models::{round_to, RobotTelemetry, TelemetryConnectionStatus};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryAnalyticsSnapshot {
    pub sample_count: usize,
    pub min_pitch_deg: f64,
    pub max_pitch_deg: f64,
    pub avg_pitch_deg: f64,
    pub max_abs_pitch_deg: f64,
    pub measured_frequency_hz: f64,
    pub latest_battery_pct: i32,
    pub latest_voltage_v: f64,
    pub hardware_chg_verified: bool,
    pub disconnect_events_count: usize,
}

impl Default for TelemetryAnalyticsSnapshot {
    fn default() -> Self {
        Self {
            sample_count: 0,
            min_pitch_deg: 0.0,
            max_pitch_deg: 0.0,
            avg_pitch_deg: 0.0,
            max_abs_pitch_deg: 0.0,
            measured_frequency_hz: 1.0,
            latest_battery_pct: 0,
            latest_voltage_v: 0.0,
            hardware_chg_verified: true,
            disconnect_events_count: 0,
        }
    }
}

pub struct TelemetryStateService {
    rolling_history: VecDeque<RobotTelemetry>,
    max_history_len: usize,
    pub latest_telemetry: Option<RobotTelemetry>,
    pub connection_status: TelemetryConnectionStatus,
    pub last_packet_received_wall_ms: i64,
    pub measured_frequency_hz: f64,
    pub disconnect_events_count: usize,
}

impl TelemetryStateService {
    pub fn new() -> Self {
        Self {
            rolling_history: VecDeque::with_capacity(120),
            max_history_len: 120,
            latest_telemetry: None,
            connection_status: TelemetryConnectionStatus::Disconnected,
            last_packet_received_wall_ms: 0,
            measured_frequency_hz: 1.0,
            disconnect_events_count: 0,
        }
    }

    pub fn ingest(&mut self, telemetry: RobotTelemetry, now_ms: Option<i64>) -> bool {
        if !telemetry.validate().is_valid {
            return false;
        }
        let now = now_ms.unwrap_or_else(|| Utc::now().timestamp_millis());
        if self.last_packet_received_wall_ms > 0 {
            let delta = now - self.last_packet_received_wall_ms;
            if delta > 50 && delta < 10_000 {
                let instant_hz = 1000.0 / (delta as f64);
                self.measured_frequency_hz =
                    (self.measured_frequency_hz * 0.7) + (instant_hz * 0.3);
            }
        }
        self.last_packet_received_wall_ms = now;
        self.latest_telemetry = Some(telemetry.clone());
        self.rolling_history.push_back(telemetry);
        while self.rolling_history.len() > self.max_history_len {
            self.rolling_history.pop_front();
        }
        self.connection_status = TelemetryConnectionStatus::Connected;
        true
    }

    /// Watchdog denetimi (Ölçüt 4.1: > 2000 ms kesinti -> TimeoutAlert).
    /// Eğer yeni timeout oluştuysa `true` döner.
    pub fn check_watchdog(&mut self, now_ms: Option<i64>) -> bool {
        if !matches!(
            self.connection_status,
            TelemetryConnectionStatus::Connected | TelemetryConnectionStatus::Connecting
        ) {
            return false;
        }
        if self.last_packet_received_wall_ms == 0 {
            return false;
        }
        let now = now_ms.unwrap_or_else(|| Utc::now().timestamp_millis());
        let elapsed = now - self.last_packet_received_wall_ms;
        if elapsed > MAX_DISCONNECT_TOLERANCE_MS
            && self.connection_status != TelemetryConnectionStatus::TimeoutAlert
        {
            self.connection_status = TelemetryConnectionStatus::TimeoutAlert;
            self.disconnect_events_count += 1;
            return true;
        }
        false
    }

    pub fn sync_connection_status(&mut self, status: TelemetryConnectionStatus) {
        if self.connection_status == status {
            return;
        }
        self.connection_status = status;
        match status {
            TelemetryConnectionStatus::TimeoutAlert => {
                self.disconnect_events_count += 1;
            }
            TelemetryConnectionStatus::Connected => {
                self.last_packet_received_wall_ms = Utc::now().timestamp_millis();
            }
            TelemetryConnectionStatus::Disconnected => {
                self.latest_telemetry = None;
            }
            TelemetryConnectionStatus::Connecting => {}
        }
    }

    pub fn clear_history(&mut self) {
        self.rolling_history.clear();
        self.disconnect_events_count = 0;
    }

    pub fn compute_analytics(&self) -> TelemetryAnalyticsSnapshot {
        if self.rolling_history.is_empty() {
            return TelemetryAnalyticsSnapshot {
                measured_frequency_hz: round_to(self.measured_frequency_hz, 2),
                disconnect_events_count: self.disconnect_events_count,
                ..Default::default()
            };
        }
        let first = &self.rolling_history[0];
        let mut min_p = first.pitch_deg;
        let mut max_p = first.pitch_deg;
        let mut sum_p = 0.0;
        let mut max_abs_p = 0.0_f64;
        let mut hw_chg_ok = true;

        for item in &self.rolling_history {
            min_p = min_p.min(item.pitch_deg);
            max_p = max_p.max(item.pitch_deg);
            sum_p += item.pitch_deg;
            max_abs_p = max_abs_p.max(item.pitch_deg.abs());
            if item.is_charging && item.hardware_chg_pin == 0 {
                hw_chg_ok = false;
            }
        }
        let latest = self.rolling_history.back().unwrap();
        TelemetryAnalyticsSnapshot {
            sample_count: self.rolling_history.len(),
            min_pitch_deg: round_to(min_p, 2),
            max_pitch_deg: round_to(max_p, 2),
            avg_pitch_deg: round_to(sum_p / (self.rolling_history.len() as f64), 2),
            max_abs_pitch_deg: round_to(max_abs_p, 2),
            measured_frequency_hz: round_to(self.measured_frequency_hz, 2),
            latest_battery_pct: latest.battery_pct,
            latest_voltage_v: round_to(latest.battery_voltage_v, 2),
            hardware_chg_verified: hw_chg_ok,
            disconnect_events_count: self.disconnect_events_count,
        }
    }
}
