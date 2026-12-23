use std::collections::HashSet;

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::constants::{
    CHARGE_DETECT_MAX_SECONDS, CHARGE_OFF_MAX_SECONDS, COMMAND_RESPONSE_MAX_SECONDS,
    DISTANCE_MAX_METERS, DISTANCE_MIN_METERS, MAX_PITCH_FAIL_DEG, POINTS_PER_SUBTEST,
    RECOVERY_MAX_SECONDS, STATIC_BALANCE_TARGET_SECONDS, STOP_VERIFICATION_MIN_SECONDS,
};
use crate::models::{MissionType, MotionClassification, RobotState, RobotTelemetry, TestResult};
use crate::vision::VisionPoseEstimate;

const MAX_TICK_DT_SECONDS: f64 = 2.5;
const IMPULSE_DETECT_DEG: f64 = 8.5;
const UPRIGHT_DEG: f64 = 2.5;
const G2_LINEAR_MIN_M: f64 = 0.4;
const G2_LINEAR_MAX_M: f64 = 0.7;
const G2_TURN_MIN_DEG: f64 = 70.0;
const G2_TURN_MAX_DEG: f64 = 110.0;
const G4_MAX_ROLL_DEG: f64 = 12.0;
const G4_HARD_OVERFLOW_M: f64 = 1.5;

const PASSIVE_COMMAND_LABELS: &[&str] = &[
    "DUR",
    "DENGE",
    "FREN",
    "SIFIRLANDI",
    "DUVARA_CARPTI",
    "DEVRİLDİ",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionLiveProgress {
    pub mission_code: String,
    pub is_evaluating: bool,
    pub elapsed_seconds: f64,
    pub current_step_title: String,
    pub status_detail: String,
    pub measured_distance_meters: f64,
    pub max_pitch_deviation_deg: f64,
    pub command_reaction_seconds: Option<f64>,
    pub charge_detection_seconds: Option<f64>,
    pub charge_turnoff_seconds: Option<f64>,
    pub completed_trials: usize,
    pub total_trials: usize,
    pub current_score: i32,
    pub checklist_items: Vec<String>,
    pub checklist_states: Vec<bool>,
    pub has_failed_early: bool,
    pub failure_reason: Option<String>,
}

pub struct MissionArbiter {
    pub active_mission: Option<MissionType>,
    pub is_evaluating: bool,
    pub elapsed_seconds: f64,
    pub max_pitch_deviation_deg: f64,
    pub measured_distance_meters: f64,
    test_sequence_counter: usize,
    last_tick_ts_ms: Option<i64>,
    connection_lost_violation: bool,
    robot_fell: bool,

    // Görev 1 (Ö1)
    g1_origin_x: f64,
    g1_origin_y: f64,
    g1_origin_set: bool,
    g1_balance_seconds: f64,
    g1_balance_30s_passed: bool,
    g1_forward_passed: bool,
    g1_forward_hold_seconds: f64,
    g1_forward_distance: Option<f64>,
    g1_forward_stop_x: f64,
    g1_forward_stop_y: f64,
    g1_backward_passed: bool,
    g1_backward_hold_seconds: f64,
    g1_backward_distance: Option<f64>,
    g1_pos_impulse_ms: Option<i64>,
    g1_neg_impulse_ms: Option<i64>,
    g1_pos_recovered: bool,
    g1_neg_recovered: bool,
    g1_pos_recovery_sec: Option<f64>,
    g1_neg_recovery_sec: Option<f64>,

    // Görev 2 (Ö2): 4 hareket komutu + dengeli duruş
    g2_pending_command: Option<String>,
    g2_command_sent_ms: Option<i64>,
    g2_command_reaction_sec: Option<f64>,
    g2_reaction_under_2s_passed: bool,
    g2_displacement_or_turn_passed: bool,
    g2_balanced_stop_passed: bool,
    g2_wrong_direction_seen: bool,
    g2_command_start_x: f64,
    g2_command_start_y: f64,
    g2_command_start_yaw: f64,
    g2_last_seen_telemetry_cmd: Option<String>,
    g2_saw_telemetry: bool,
    g2_stale_cmd: bool, // Etiket testten önceki komuttan kalma
    g2_command_source: String,
    g2_verified_commands: HashSet<String>, // CMD_FORWARD, CMD_BACKWARD, CMD_LEFT, CMD_RIGHT (+ opsiyonel CMD_STOP)
    g2_last_motion_start_ms: Option<i64>,
    g2_prev_vision_moving: bool,
    g2_prev_telemetry_recv_ms: Option<i64>,

    // Görev 3 (Ö3)
    g3_dock_entered_ms: Option<i64>,
    g3_charge_on_sec: Option<f64>,
    g3_charge_on_within_5s_passed: bool,
    g3_undocked_ms: Option<i64>,
    g3_charge_off_ms: Option<i64>,
    g3_charge_off_sec: Option<f64>,
    g3_charge_off_within_2s_passed: bool,
    g3_redocked_ms: Option<i64>,
    g3_redock_on_sec: Option<f64>,
    g3_redock_within_5s_passed: bool,
    g3_prev_in_dock: Option<bool>,
    g3_prev_charging: bool,
    g3_started_in_dock_charging: bool,
    g3_premature_charge_drop_in_dock: bool,

    // Görev 4 (Ö5)
    pub g4_current_trial: usize,
    pub g4_passed_trials_count: usize,
    pub g4_trial_results: Vec<bool>,
    g4_static_seconds: f64,
    g4_step1_wait_5s: bool,
    g4_max_displacement: f64,
    g4_reached_valid_band: bool,
    g4_overflowed: bool,
    g4_step2_drive_1m: bool,
    g4_step3_return_dock_and_charge: bool,
    g4_medicine_box_stable: bool,

    pub completed_results: Vec<TestResult>,
    latest_progress: MissionLiveProgress,
}

impl MissionArbiter {
    pub fn new() -> Self {
        let mut s = Self {
            active_mission: None,
            is_evaluating: false,
            elapsed_seconds: 0.0,
            max_pitch_deviation_deg: 0.0,
            measured_distance_meters: 0.0,
            test_sequence_counter: 0,
            last_tick_ts_ms: None,
            connection_lost_violation: false,
            robot_fell: false,
            g1_origin_x: 0.0,
            g1_origin_y: 0.0,
            g1_origin_set: false,
            g1_balance_seconds: 0.0,
            g1_balance_30s_passed: false,
            g1_forward_passed: false,
            g1_forward_hold_seconds: 0.0,
            g1_forward_distance: None,
            g1_forward_stop_x: 0.0,
            g1_forward_stop_y: 0.0,
            g1_backward_passed: false,
            g1_backward_hold_seconds: 0.0,
            g1_backward_distance: None,
            g1_pos_impulse_ms: None,
            g1_neg_impulse_ms: None,
            g1_pos_recovered: false,
            g1_neg_recovered: false,
            g1_pos_recovery_sec: None,
            g1_neg_recovery_sec: None,
            g2_pending_command: None,
            g2_command_sent_ms: None,
            g2_command_reaction_sec: None,
            g2_reaction_under_2s_passed: false,
            g2_displacement_or_turn_passed: false,
            g2_balanced_stop_passed: false,
            g2_wrong_direction_seen: false,
            g2_command_start_x: 0.0,
            g2_command_start_y: 0.0,
            g2_command_start_yaw: 0.0,
            g2_last_seen_telemetry_cmd: None,
            g2_saw_telemetry: false,
            g2_stale_cmd: false,
            g2_command_source: "-".into(),
            g2_verified_commands: HashSet::new(),
            g2_last_motion_start_ms: None,
            g2_prev_vision_moving: false,
            g2_prev_telemetry_recv_ms: None,
            g3_dock_entered_ms: None,
            g3_charge_on_sec: None,
            g3_charge_on_within_5s_passed: false,
            g3_undocked_ms: None,
            g3_charge_off_ms: None,
            g3_charge_off_sec: None,
            g3_charge_off_within_2s_passed: false,
            g3_redocked_ms: None,
            g3_redock_on_sec: None,
            g3_redock_within_5s_passed: false,
            g3_prev_in_dock: None,
            g3_prev_charging: false,
            g3_started_in_dock_charging: false,
            g3_premature_charge_drop_in_dock: false,
            g4_current_trial: 1,
            g4_passed_trials_count: 0,
            g4_trial_results: Vec::new(),
            g4_static_seconds: 0.0,
            g4_step1_wait_5s: false,
            g4_max_displacement: 0.0,
            g4_reached_valid_band: false,
            g4_overflowed: false,
            g4_step2_drive_1m: false,
            g4_step3_return_dock_and_charge: false,
            g4_medicine_box_stable: true,
            completed_results: Vec::new(),
            latest_progress: MissionLiveProgress {
                mission_code: MissionType::StaticBalance.code().into(),
                is_evaluating: false,
                elapsed_seconds: 0.0,
                current_step_title: "Hazır".into(),
                status_detail: "Görev seçiniz.".into(),
                measured_distance_meters: 0.0,
                max_pitch_deviation_deg: 0.0,
                command_reaction_seconds: None,
                charge_detection_seconds: None,
                charge_turnoff_seconds: None,
                completed_trials: 0,
                total_trials: 1,
                current_score: 0,
                checklist_items: vec![],
                checklist_states: vec![],
                has_failed_early: false,
                failure_reason: None,
            },
        };
        s.latest_progress = s.build_progress("Hazır", "Görev seçiniz.", false, None);
        s
    }

    pub fn current_progress(&self) -> &MissionLiveProgress {
        &self.latest_progress
    }

    pub fn reset_session(&mut self) {
        if self.is_evaluating {
            return;
        }
        self.completed_results.clear();
        self.reset_g4_trials();
        self.test_sequence_counter = 0;
    }

    pub fn clear_results_by_mode(&mut self, is_simulation: bool) -> usize {
        if self.is_evaluating {
            return 0;
        }
        let before = self.completed_results.len();
        let mut removed_g4 = false;
        self.completed_results.retain(|r| {
            if r.is_simulation == is_simulation {
                if r.mission_type() == MissionType::IntegratedMission {
                    removed_g4 = true;
                }
                false
            } else {
                true
            }
        });
        let removed = before - self.completed_results.len();
        let has_g4_in_mode = self
            .completed_results
            .iter()
            .any(|r| r.is_simulation == is_simulation && r.mission_type() == MissionType::IntegratedMission);
        if removed_g4 || !has_g4_in_mode {
            self.reset_g4_trials();
        }
        removed
    }

    fn reset_g4_trials(&mut self) {
        self.g4_current_trial = 1;
        self.g4_passed_trials_count = 0;
        self.g4_trial_results.clear();
    }

    fn reset_g4_trial_state(&mut self) {
        self.g4_static_seconds = 0.0;
        self.g4_step1_wait_5s = false;
        self.g4_max_displacement = 0.0;
        self.g4_reached_valid_band = false;
        self.g4_overflowed = false;
        self.g4_step2_drive_1m = false;
        self.g4_step3_return_dock_and_charge = false;
        self.g4_medicine_box_stable = true;
    }

    pub fn start_mission(&mut self, mission: MissionType, reset_g4: bool) {
        self.active_mission = Some(mission);
        self.is_evaluating = true;
        self.elapsed_seconds = 0.0;
        self.max_pitch_deviation_deg = 0.0;
        self.measured_distance_meters = 0.0;
        self.last_tick_ts_ms = None;
        self.connection_lost_violation = false;
        self.robot_fell = false;

        self.g1_origin_set = false;
        self.g1_origin_x = 0.0;
        self.g1_origin_y = 0.0;
        self.g1_balance_seconds = 0.0;
        self.g1_balance_30s_passed = false;
        self.g1_forward_passed = false;
        self.g1_forward_hold_seconds = 0.0;
        self.g1_forward_distance = None;
        self.g1_forward_stop_x = 0.0;
        self.g1_forward_stop_y = 0.0;
        self.g1_backward_passed = false;
        self.g1_backward_hold_seconds = 0.0;
        self.g1_backward_distance = None;
        self.g1_pos_impulse_ms = None;
        self.g1_neg_impulse_ms = None;
        self.g1_pos_recovered = false;
        self.g1_neg_recovered = false;
        self.g1_pos_recovery_sec = None;
        self.g1_neg_recovery_sec = None;

        self.g2_pending_command = None;
        self.g2_command_sent_ms = None;
        self.g2_command_reaction_sec = None;
        self.g2_reaction_under_2s_passed = false;
        self.g2_displacement_or_turn_passed = false;
        self.g2_balanced_stop_passed = false;
        self.g2_wrong_direction_seen = false;
        self.g2_last_seen_telemetry_cmd = None;
        self.g2_saw_telemetry = false;
        self.g2_stale_cmd = false;
        self.g2_command_source = "-".into();
        self.g2_verified_commands.clear();
        self.g2_last_motion_start_ms = None;
        self.g2_prev_vision_moving = false;
        self.g2_prev_telemetry_recv_ms = None;

        self.g3_dock_entered_ms = None;
        self.g3_charge_on_sec = None;
        self.g3_charge_on_within_5s_passed = false;
        self.g3_undocked_ms = None;
        self.g3_charge_off_ms = None;
        self.g3_charge_off_sec = None;
        self.g3_charge_off_within_2s_passed = false;
        self.g3_redocked_ms = None;
        self.g3_redock_on_sec = None;
        self.g3_redock_within_5s_passed = false;
        self.g3_prev_in_dock = None;
        self.g3_prev_charging = false;
        self.g3_started_in_dock_charging = false;
        self.g3_premature_charge_drop_in_dock = false;

        if reset_g4
            || (mission == MissionType::IntegratedMission && self.g4_trial_results.len() >= 4)
        {
            self.reset_g4_trials();
        }
        self.reset_g4_trial_state();
        self.latest_progress = self.build_progress(
            "Görev Başlatıldı",
            &format!("{}: {} hakem denetimi aktif.", mission.code(), mission.title()),
            false,
            None,
        );
    }

    pub fn notify_connection_timeout_violation(&mut self) {
        if !self.is_evaluating {
            return;
        }
        self.connection_lost_violation = true;
        self.latest_progress = self.build_progress(
            "BAĞLANTI HATASI (>2 sn)",
            "Şartname Ölçüt 4.1 İhlali: İletişim 2 saniyeden uzun süre kesildi, test geçersiz!",
            true,
            Some("İletişim 2.0 saniyeden uzun süre koptu (Ö4.1 İhlali).".into()),
        );
    }

    fn is_stationary(t: &RobotTelemetry, pose: Option<&VisionPoseEstimate>) -> bool {
        if let Some(p) = pose {
            if p.motion_class != MotionClassification::Lost {
                return p.motion_class == MotionClassification::StaticBalance;
            }
        }
        !t.robot_state.is_moving()
    }

    pub fn evaluate_tick(
        &mut self,
        telemetry: &RobotTelemetry,
        vision_pose: Option<&VisionPoseEstimate>,
        dt_seconds: f64,
        received_at_ms: Option<i64>,
    ) {
        if !self.is_evaluating || self.active_mission.is_none() || self.robot_fell {
            return;
        }
        let now_ms = if telemetry.timestamp_ms > 0 {
            telemetry.timestamp_ms
        } else {
            Utc::now().timestamp_millis()
        };
        let recv_ms = received_at_ms.unwrap_or_else(|| Utc::now().timestamp_millis());
        let dt = match self.last_tick_ts_ms {
            None => dt_seconds,
            Some(prev) => ((now_ms - prev) as f64 / 1000.0).clamp(0.0, MAX_TICK_DT_SECONDS),
        };
        self.last_tick_ts_ms = Some(now_ms);
        self.elapsed_seconds += dt;
        self.max_pitch_deviation_deg = self.max_pitch_deviation_deg.max(telemetry.pitch_deg.abs());
        self.measured_distance_meters = vision_pose
            .map(|p| p.displacement_meters)
            .unwrap_or(telemetry.distance_traveled_m);

        if telemetry.pitch_deg.abs() >= MAX_PITCH_FAIL_DEG
            || telemetry.robot_state == RobotState::Fallen
        {
            self.robot_fell = true;
            self.g4_medicine_box_stable = false;
            self.latest_progress = self.build_progress(
                "ROBOT DEVRİLDİ (KALDI)",
                &format!(
                    "Gövde eğimi {:.1}° veya durum FALLEN. Test başarısız.",
                    telemetry.pitch_deg
                ),
                true,
                Some(format!(
                    "Robot devrildi (|pitch| = {:.1}°).",
                    telemetry.pitch_deg.abs()
                )),
            );
            return;
        }

        match self.active_mission.unwrap() {
            MissionType::StaticBalance => self.evaluate_mission_1(telemetry, vision_pose, dt, now_ms),
            MissionType::WearableControl => {
                self.evaluate_mission_2(telemetry, vision_pose, recv_ms)
            }
            MissionType::AutoDockingCharge => {
                self.evaluate_mission_3(telemetry, vision_pose, now_ms)
            }
            MissionType::IntegratedMission => self.evaluate_mission_4(telemetry, vision_pose, dt),
        }
    }

    /// Denetim Düzeltmesi (#6):
    /// - 1.1: Kesintisiz 30 sn statik denge (hareket edilirse sayaç sıfırlanır)
    /// - 1.3: İleri duruş noktasından geri dönüş (başlangıç noktasına yakınlık <= 0.35 m veya ileri vektöre ters dönüş >= 0.8 m)
    fn evaluate_mission_1(
        &mut self,
        t: &RobotTelemetry,
        pose: Option<&VisionPoseEstimate>,
        dt: f64,
        now_ms: i64,
    ) {
        let stationary = Self::is_stationary(t, pose);
        let pos_x = pose.map(|p| p.world_x).unwrap_or(t.distance_traveled_m);
        let pos_y = pose.map(|p| p.world_y).unwrap_or(0.0);
        if !self.g1_origin_set {
            self.g1_origin_x = pos_x;
            self.g1_origin_y = pos_y;
            self.g1_origin_set = true;
        }

        // 1.1: Kesintisiz 30 sn statik denge
        if !self.g1_balance_30s_passed {
            if stationary {
                self.g1_balance_seconds += dt;
                if self.g1_balance_seconds >= STATIC_BALANCE_TARGET_SECONDS {
                    self.g1_balance_30s_passed = true;
                }
            } else {
                self.g1_balance_seconds = 0.0;
            }
        }

        // 1.2: İleri 0.8-1.2 m + >= 3 sn durma
        if !self.g1_forward_passed {
            let d = self.measured_distance_meters;
            let in_band = (DISTANCE_MIN_METERS..=DISTANCE_MAX_METERS).contains(&d);
            if in_band && stationary {
                self.g1_forward_hold_seconds += dt;
                if self.g1_forward_hold_seconds >= STOP_VERIFICATION_MIN_SECONDS {
                    self.g1_forward_passed = true;
                    self.g1_forward_distance = Some(d);
                    self.g1_forward_stop_x = pos_x;
                    self.g1_forward_stop_y = pos_y;
                }
            } else {
                self.g1_forward_hold_seconds = 0.0;
            }
        } else if !self.g1_backward_passed {
            // 1.3: Başlangıca geri dönüş (ileri duruş noktasından geri yönde 0.8-1.2 m)
            let fwd_vx = self.g1_forward_stop_x - self.g1_origin_x;
            let fwd_vy = self.g1_forward_stop_y - self.g1_origin_y;
            let fwd_len = (fwd_vx * fwd_vx + fwd_vy * fwd_vy).sqrt().max(0.01);
            let back_dx = pos_x - self.g1_forward_stop_x;
            let back_dy = pos_y - self.g1_forward_stop_y;
            let back_dist = (back_dx * back_dx + back_dy * back_dy).sqrt();
            // İleri vektörünün tersine projeksiyon (+ ise geri dönüyor, - ise daha ileri gidiyor)
            let return_proj = -(back_dx * fwd_vx + back_dy * fwd_vy) / fwd_len;
            let dist_to_origin =
                ((pos_x - self.g1_origin_x).powi(2) + (pos_y - self.g1_origin_y).powi(2)).sqrt();
            let valid_return_dir = return_proj >= DISTANCE_MIN_METERS || dist_to_origin <= 0.35;
            let in_band = (DISTANCE_MIN_METERS..=DISTANCE_MAX_METERS).contains(&back_dist);

            if in_band && valid_return_dir && stationary {
                self.g1_backward_hold_seconds += dt;
                if self.g1_backward_hold_seconds >= STOP_VERIFICATION_MIN_SECONDS {
                    self.g1_backward_passed = true;
                    self.g1_backward_distance = Some(back_dist);
                }
            } else {
                self.g1_backward_hold_seconds = 0.0;
            }
        }

        // 1.4: +10° ve -10° darbe sonrası <= 10 sn içinde toparlanma
        let p = t.pitch_deg;
        let rec = t.robot_state == RobotState::Recovering;
        if !self.g1_pos_recovered
            && self.g1_pos_impulse_ms.is_none()
            && (p >= IMPULSE_DETECT_DEG || (rec && p > UPRIGHT_DEG))
        {
            self.g1_pos_impulse_ms = Some(now_ms);
        }
        if !self.g1_neg_recovered
            && self.g1_neg_impulse_ms.is_none()
            && (p <= -IMPULSE_DETECT_DEG || (rec && p < -UPRIGHT_DEG))
        {
            self.g1_neg_impulse_ms = Some(now_ms);
        }
        let upright = p.abs() <= UPRIGHT_DEG && !rec;
        if let Some(t0) = self.g1_pos_impulse_ms {
            if !self.g1_pos_recovered {
                let sec = (now_ms - t0) as f64 / 1000.0;
                if upright && sec <= RECOVERY_MAX_SECONDS {
                    self.g1_pos_recovered = true;
                    self.g1_pos_recovery_sec = Some(sec);
                } else if sec > RECOVERY_MAX_SECONDS {
                    self.g1_pos_impulse_ms = None;
                }
            }
        }
        if let Some(t0) = self.g1_neg_impulse_ms {
            if !self.g1_neg_recovered {
                let sec = (now_ms - t0) as f64 / 1000.0;
                if upright && sec <= RECOVERY_MAX_SECONDS {
                    self.g1_neg_recovered = true;
                    self.g1_neg_recovery_sec = Some(sec);
                } else if sec > RECOVERY_MAX_SECONDS {
                    self.g1_neg_impulse_ms = None;
                }
            }
        }

        let detail = format!(
            "Denge: {:.0}/{:.0}sn | Mesafe: {:.2}m | İleri: {} | Geri: {} | Darbe +/-: {}/{}",
            self.g1_balance_seconds,
            STATIC_BALANCE_TARGET_SECONDS,
            self.measured_distance_meters,
            if self.g1_forward_passed {
                "✓".into()
            } else {
                format!("{:.1}/3sn", self.g1_forward_hold_seconds)
            },
            if self.g1_backward_passed {
                "✓".into()
            } else {
                format!("{:.1}/3sn", self.g1_backward_hold_seconds)
            },
            if self.g1_pos_recovered { "✓" } else { ".." },
            if self.g1_neg_recovered { "✓" } else { ".." },
        );
        self.latest_progress = self.build_progress("Görev 1 Denetleniyor", &detail, false, None);
    }

    pub fn register_wearable_command(
        &mut self,
        command: &str,
        timestamp_ms: Option<i64>,
        current_x: f64,
        current_y: f64,
        current_yaw_deg: f64,
        source: &str,
    ) {
        let cmd = Self::normalize_g2_command(command);
        self.g2_pending_command = Some(cmd.clone());
        self.g2_command_sent_ms = Some(timestamp_ms.unwrap_or_else(|| Utc::now().timestamp_millis()));
        self.g2_command_start_x = current_x;
        self.g2_command_start_y = current_y;
        self.g2_command_start_yaw = current_yaw_deg;
        self.g2_command_reaction_sec = None;
        self.g2_reaction_under_2s_passed = false;
        self.g2_displacement_or_turn_passed = false;
        self.g2_balanced_stop_passed = false;
        self.g2_wrong_direction_seen = false;
        self.g2_command_source = source.to_string();

        if self.is_evaluating && self.active_mission == Some(MissionType::WearableControl) {
            let detail = format!(
                "Tepki kronometresi başladı (Hedef <= {COMMAND_RESPONSE_MAX_SECONDS} sn). Kaynak: {source}"
            );
            self.latest_progress =
                self.build_progress(&format!("Komut Alındı: {cmd}"), &detail, false, None);
        }
    }

    fn normalize_g2_command(command: &str) -> String {
        match command.trim().to_uppercase().as_str() {
            "FORWARD" | "ILERI" | "İLERİ" => "CMD_FORWARD".into(),
            "BACKWARD" | "GERI" | "GERİ" => "CMD_BACKWARD".into(),
            "LEFT" | "SOLA_DON" | "SOL" => "CMD_LEFT".into(),
            "RIGHT" | "SAGA_DON" | "SAĞ" => "CMD_RIGHT".into(),
            "STOP" | "DUR" => "CMD_STOP".into(),
            other => other.to_string(),
        }
    }

    fn g2_directional_verified_count(&self) -> usize {
        ["CMD_FORWARD", "CMD_BACKWARD", "CMD_LEFT", "CMD_RIGHT"]
            .iter()
            .filter(|c| self.g2_verified_commands.contains(**c))
            .count()
    }

    pub fn on_vision_pose(&mut self, pose: &VisionPoseEstimate, received_at_ms: Option<i64>) {
        if !self.is_evaluating || !pose.is_marker_detected {
            return;
        }
        let Some(mission) = self.active_mission else {
            return;
        };
        self.measured_distance_meters = pose.displacement_meters;
        let now_ms = received_at_ms.unwrap_or(pose.timestamp_ms);

        match mission {
            MissionType::WearableControl => {
                let moving = pose.motion_class != MotionClassification::StaticBalance
                    && pose.motion_class != MotionClassification::Lost;
                if !self.g2_prev_vision_moving && moving {
                    self.g2_last_motion_start_ms = Some(now_ms);
                }
                self.g2_prev_vision_moving = moving;

                let Some(sent_ms) = self.g2_command_sent_ms else {
                    return;
                };
                if self.g2_command_reaction_sec.is_some() {
                    return;
                }
                let reacting = if self.g2_is_stop_command() {
                    !moving
                } else {
                    moving
                };
                if !reacting {
                    return;
                }
                let sec = ((now_ms - sent_ms) as f64 / 1000.0).max(0.0);
                self.g2_command_reaction_sec = Some(sec);
                self.g2_reaction_under_2s_passed = sec <= COMMAND_RESPONSE_MAX_SECONDS;
                let cmd = self.g2_pending_command.clone().unwrap_or_default();
                self.latest_progress = self.build_progress(
                    "Görev 2: Tepki Ölçüldü (kamera)",
                    &format!("Komut {cmd}: {sec:.2} sn (<= 2.0 sn)"),
                    false,
                    None,
                );
            }
            MissionType::AutoDockingCharge => {
                let in_dock = pose.in_docking_cone;
                if self.g3_prev_in_dock.is_none() {
                    if in_dock && self.g3_prev_charging {
                        self.g3_started_in_dock_charging = true;
                        self.g3_prev_in_dock = Some(in_dock);
                        return;
                    }
                    if in_dock && !self.g3_prev_charging && self.g3_dock_entered_ms.is_none() {
                        self.g3_dock_entered_ms = Some(now_ms);
                    }
                    self.g3_prev_in_dock = Some(in_dock);
                } else if self.g3_started_in_dock_charging {
                    if !in_dock && !self.g3_prev_charging {
                        self.g3_started_in_dock_charging = false;
                    }
                    self.g3_prev_in_dock = Some(in_dock);
                    return;
                } else {
                    if self.g3_dock_entered_ms.is_none()
                        && in_dock
                        && !self.g3_prev_charging
                        && self.g3_prev_in_dock != Some(true)
                    {
                        self.g3_dock_entered_ms = Some(now_ms);
                    }
                    if self.g3_charge_on_within_5s_passed
                        && self.g3_undocked_ms.is_none()
                        && self.g3_prev_in_dock == Some(true)
                        && !in_dock
                        && (self.g3_prev_charging || self.g3_charge_off_ms.is_some())
                    {
                        self.g3_undocked_ms = Some(now_ms);
                    }
                    if self.g3_charge_off_sec.is_some()
                        && !self.g3_premature_charge_drop_in_dock
                        && self.g3_redocked_ms.is_none()
                        && in_dock
                        && self.g3_prev_in_dock == Some(false)
                    {
                        self.g3_redocked_ms = Some(now_ms);
                    }
                    self.g3_prev_in_dock = Some(in_dock);
                }
                self.latest_progress = self.build_progress(
                    "Görev 3: Otomatik Şarj Denetimi (kamera)",
                    &format!("Konide: {} | Hedef: <= 5 sn yanma", if in_dock { "EVET" } else { "HAYIR" }),
                    false,
                    None,
                );
            }
            MissionType::IntegratedMission => {
                if self.g4_step1_wait_5s {
                    self.g4_max_displacement =
                        self.g4_max_displacement.max(pose.displacement_meters);
                    if (DISTANCE_MIN_METERS..=DISTANCE_MAX_METERS)
                        .contains(&pose.displacement_meters)
                    {
                        self.g4_reached_valid_band = true;
                    }
                    if pose.displacement_meters > G4_HARD_OVERFLOW_M {
                        self.g4_overflowed = true;
                    }
                    self.g4_step2_drive_1m = self.g4_reached_valid_band && !self.g4_overflowed;
                }
            }
            MissionType::StaticBalance => {}
        }
    }

    fn g2_is_stop_command(&self) -> bool {
        matches!(
            self.g2_pending_command.as_deref(),
            Some("CMD_STOP" | "CMD_EMERGENCY_STOP")
        )
    }

    /// Denetim Düzeltmesi (#5):
    /// - Yön doğrulaması (İleri komutunda geri gitmeyi reddeder, sağ/sol dönüş yönünü kontrol eder)
    /// - 2B Öklid mesafesi (|d - d0| yerine sqrt((x-x0)^2 + (y-y0)^2))
    /// - Doğrulanan her farklı hareket komutunu (`g2_verified_commands`) kaydeder.
    fn evaluate_mission_2(
        &mut self,
        t: &RobotTelemetry,
        pose: Option<&VisionPoseEstimate>,
        recv_ms: i64,
    ) {
        let mut just_registered_from_telemetry = false;
        let first_telemetry = !std::mem::replace(&mut self.g2_saw_telemetry, true);
        if let Some(raw_cmd) = t.last_command.as_deref() {
            let cmd = Self::normalize_g2_command(raw_cmd);
            let is_change = self.g2_last_seen_telemetry_cmd.as_deref() != Some(cmd.as_str());
            // Firmware son komut etiketini saklar: ilk karede duran robotun etiketi testten önceye
            // aittir. Aynı komut tekrar gelince etiket değişmez, robotun harekete geçmesinden anlaşılır.
            let repeated = self.g2_stale_cmd
                && !is_change
                && matches!(
                    (cmd.as_str(), t.robot_state),
                    ("CMD_FORWARD", RobotState::MovingForward)
                        | ("CMD_BACKWARD", RobotState::MovingBackward)
                        | ("CMD_LEFT", RobotState::TurningLeft)
                        | ("CMD_RIGHT", RobotState::TurningRight)
                );
            if first_telemetry && self.g2_pending_command.is_none() && !t.robot_state.is_moving() {
                self.g2_last_seen_telemetry_cmd = Some(cmd);
                self.g2_stale_cmd = true;
            } else if is_change || repeated {
                self.g2_stale_cmd = false;
                self.g2_last_seen_telemetry_cmd = Some(cmd.clone());
                let same_app_cmd = self.g2_command_source == "Uygulama"
                    && self.g2_pending_command.as_deref() == Some(cmd.as_str());
                if !same_app_cmd
                    && !PASSIVE_COMMAND_LABELS.contains(&cmd.as_str())
                    && self.g2_pending_command.as_deref() != Some(cmd.as_str())
                {
                    let cur_x = pose.map(|p| p.world_x).unwrap_or(t.distance_traveled_m);
                    let cur_y = pose.map(|p| p.world_y).unwrap_or(0.0);
                    let cur_yaw = pose.map(|p| p.heading_deg).unwrap_or(t.yaw_deg);
                    self.register_wearable_command(
                        &cmd,
                        Some(recv_ms),
                        cur_x,
                        cur_y,
                        cur_yaw,
                        "Telemetri",
                    );
                    just_registered_from_telemetry = true;
                }
            }
        }

        let stationary = Self::is_stationary(t, pose);
        if let Some(sent_ms) = self.g2_command_sent_ms {
            if self.g2_command_reaction_sec.is_none() {
                let reacting = if self.g2_is_stop_command() {
                    stationary
                } else {
                    t.robot_state.is_moving()
                        || pose
                            .map(|p| {
                                p.motion_class != MotionClassification::StaticBalance
                                    && p.motion_class != MotionClassification::Lost
                            })
                            .unwrap_or(false)
                };
                if just_registered_from_telemetry {
                    if let Some(lat_ms) = t.command_latency_ms.filter(|&v| v >= 0) {
                        let sec = (lat_ms as f64) / 1000.0;
                        self.g2_command_sent_ms = Some(recv_ms - lat_ms);
                        self.g2_command_reaction_sec = Some(sec);
                        self.g2_reaction_under_2s_passed = sec <= COMMAND_RESPONSE_MAX_SECONDS;
                    } else if reacting {
                        // Robot aynı 1 Hz telemetri karesinde zaten tepki vermişse yapay 0.00 sn yerine
                        // kamera hareket başlangıcı veya telemetri örnekleme aralığından kestirim yap
                        let est_ms = if let Some(m_ms) = self.g2_last_motion_start_ms {
                            let diff = recv_ms - m_ms;
                            if (100..=1500).contains(&diff) {
                                diff
                            } else {
                                1000
                            }
                        } else if let Some(prev_recv) = self.g2_prev_telemetry_recv_ms {
                            (recv_ms - prev_recv).clamp(200, 1000)
                        } else {
                            1000
                        };
                        let sec = (est_ms as f64) / 1000.0;
                        self.g2_command_reaction_sec = Some(sec);
                        self.g2_reaction_under_2s_passed = sec <= COMMAND_RESPONSE_MAX_SECONDS;
                    }
                } else if reacting {
                    let sec = ((recv_ms - sent_ms) as f64 / 1000.0).max(0.0);
                    self.g2_command_reaction_sec = Some(sec);
                    self.g2_reaction_under_2s_passed = sec <= COMMAND_RESPONSE_MAX_SECONDS;
                } else if (recv_ms - sent_ms) as f64 / 1000.0 > COMMAND_RESPONSE_MAX_SECONDS {
                    self.g2_command_reaction_sec = Some((recv_ms - sent_ms) as f64 / 1000.0);
                    self.g2_reaction_under_2s_passed = false;
                }
            }

            let cur_x = pose.map(|p| p.world_x).unwrap_or(t.distance_traveled_m);
            let cur_y = pose.map(|p| p.world_y).unwrap_or(0.0);
            let yaw_now = pose.map(|p| p.heading_deg).unwrap_or(t.yaw_deg);
            let mut signed_dyaw = (yaw_now - self.g2_command_start_yaw) % 360.0;
            if signed_dyaw > 180.0 {
                signed_dyaw -= 360.0;
            }
            if signed_dyaw < -180.0 {
                signed_dyaw += 360.0;
            }
            let d_yaw = signed_dyaw.abs();
            let d_dist = ((cur_x - self.g2_command_start_x).powi(2)
                + (cur_y - self.g2_command_start_y).powi(2))
            .sqrt();

            let motion_ok = match self.g2_pending_command.as_deref() {
                Some("CMD_LEFT") => {
                    let wrong = pose
                        .map(|p| p.motion_class == MotionClassification::TurningRight)
                        .unwrap_or(false)
                        || t.robot_state == RobotState::TurningRight;
                    if wrong {
                        self.g2_wrong_direction_seen = true;
                    }
                    !self.g2_wrong_direction_seen
                        && (G2_TURN_MIN_DEG..=G2_TURN_MAX_DEG).contains(&d_yaw)
                }
                Some("CMD_RIGHT") => {
                    let wrong = pose
                        .map(|p| p.motion_class == MotionClassification::TurningLeft)
                        .unwrap_or(false)
                        || t.robot_state == RobotState::TurningLeft;
                    if wrong {
                        self.g2_wrong_direction_seen = true;
                    }
                    !self.g2_wrong_direction_seen
                        && (G2_TURN_MIN_DEG..=G2_TURN_MAX_DEG).contains(&d_yaw)
                }
                Some("CMD_FORWARD") => {
                    let wrong = pose
                        .map(|p| p.motion_class == MotionClassification::MovingBackward)
                        .unwrap_or(false)
                        || t.robot_state == RobotState::MovingBackward;
                    if wrong {
                        self.g2_wrong_direction_seen = true;
                    }
                    !self.g2_wrong_direction_seen
                        && (G2_LINEAR_MIN_M..=G2_LINEAR_MAX_M).contains(&d_dist)
                }
                Some("CMD_BACKWARD") => {
                    let wrong = pose
                        .map(|p| p.motion_class == MotionClassification::MovingForward)
                        .unwrap_or(false)
                        || t.robot_state == RobotState::MovingForward;
                    if wrong {
                        self.g2_wrong_direction_seen = true;
                    }
                    !self.g2_wrong_direction_seen
                        && (G2_LINEAR_MIN_M..=G2_LINEAR_MAX_M).contains(&d_dist)
                }
                Some("CMD_STOP" | "CMD_EMERGENCY_STOP") => {
                    stationary && t.pitch_deg.abs() < MAX_PITCH_FAIL_DEG
                }
                _ => false,
            };

            if motion_ok {
                self.g2_displacement_or_turn_passed = true;
            }
            if self.g2_is_stop_command() && motion_ok {
                self.g2_balanced_stop_passed = true;
            }
        }

        if self.g2_displacement_or_turn_passed && stationary {
            self.g2_balanced_stop_passed = true;
            if self.g2_reaction_under_2s_passed {
                if let Some(ref cmd) = self.g2_pending_command {
                    if matches!(
                        cmd.as_str(),
                        "CMD_FORWARD" | "CMD_BACKWARD" | "CMD_LEFT" | "CMD_RIGHT" | "CMD_STOP"
                    ) {
                        self.g2_verified_commands.insert(cmd.clone());
                    }
                }
            }
        }

        self.g2_prev_telemetry_recv_ms = Some(recv_ms);

        let dir_count = self.g2_directional_verified_count();
        let rx_str = self
            .g2_command_reaction_sec
            .map(|s| format!("{s:.2}sn"))
            .unwrap_or_else(|| "--".into());
        let detail = format!(
            "Komut: {} ({}) | Tepki: {} (<=2.0sn) | Doğrulanan: {}/4{}",
            self.g2_pending_command.as_deref().unwrap_or("BEKLENİYOR"),
            self.g2_command_source,
            rx_str,
            dir_count,
            if self.g2_verified_commands.contains("CMD_STOP") {
                " (+DUR)"
            } else {
                ""
            },
        );
        self.latest_progress = self.build_progress("Görev 2: Komut Denetimi", &detail, false, None);
    }

    /// Denetim Düzeltmesi (#7): `CHG=0` sinyali `!inDock` karesinden önce gelse de sönme süresi doğru yakalanır.
    fn evaluate_mission_3(
        &mut self,
        t: &RobotTelemetry,
        pose: Option<&VisionPoseEstimate>,
        now_ms: i64,
    ) {
        let hw_charging = t.is_charging && t.hardware_chg_pin == 1;
        let prev_in_dock = self.g3_prev_in_dock;
        let in_dock = match pose {
            // CHG=1 fiziksel temastır: şarjdayken etiketin kısa kaybı istasyondan çıkış değildir
            Some(p) if !p.is_marker_detected && hw_charging => prev_in_dock != Some(false),
            Some(p) => p.in_docking_cone,
            None => t.distance_traveled_m <= 0.30,
        };

        // Başlangıç kenar durumu: robot teste başlarken zaten dock içinde ve şarjda ise
        if prev_in_dock.is_none() && in_dock && hw_charging {
            self.g3_started_in_dock_charging = true;
        }
        if self.g3_started_in_dock_charging {
            if !in_dock && !hw_charging {
                self.g3_started_in_dock_charging = false;
            } else {
                self.g3_prev_in_dock = Some(in_dock);
                self.g3_prev_charging = hw_charging;
                self.latest_progress = self.build_progress(
                    "Görev 3: İstasyondan Çıkış Bekleniyor",
                    "Başlangıçta dock içinde şarjda — 3.1/3.2 ölçümü için istasyondan çıkarın",
                    false,
                    None,
                );
                return;
            }
        }

        // 3.1 / 3.2: Şarjsız dock girişi -> <= 5 sn CHG
        if self.g3_dock_entered_ms.is_none()
            && in_dock
            && !hw_charging
            && (prev_in_dock != Some(true) || !self.g3_prev_charging)
        {
            self.g3_dock_entered_ms = Some(now_ms);
        }
        if let Some(t0) = self.g3_dock_entered_ms {
            if self.g3_charge_on_sec.is_none() {
                let sec = (now_ms - t0) as f64 / 1000.0;
                if hw_charging {
                    self.g3_charge_on_sec = Some(sec);
                    self.g3_charge_on_within_5s_passed = sec <= CHARGE_DETECT_MAX_SECONDS;
                } else if sec > CHARGE_DETECT_MAX_SECONDS {
                    self.g3_charge_on_sec = Some(sec);
                    self.g3_charge_on_within_5s_passed = false;
                }
            }
        }

        // 3.3: 3.2 geçildikten sonra çekilince <= 2 sn CHG sönmesi (dock içinde erken kesilme hatası ayrı işaretlenir)
        if self.g3_charge_on_within_5s_passed {
            if !hw_charging && self.g3_prev_charging && self.g3_charge_off_ms.is_none() {
                self.g3_charge_off_ms = Some(now_ms);
            }
            if self.g3_undocked_ms.is_none()
                && prev_in_dock == Some(true)
                && !in_dock
                && (self.g3_prev_charging || self.g3_charge_off_ms.is_some())
            {
                self.g3_undocked_ms = Some(now_ms);
            }

            if in_dock && !hw_charging && !self.g3_premature_charge_drop_in_dock {
                if let Some(off_ms) = self.g3_charge_off_ms {
                    if self.g3_undocked_ms.is_none() {
                        let drop_sec = (now_ms - off_ms) as f64 / 1000.0;
                        if drop_sec > CHARGE_OFF_MAX_SECONDS {
                            self.g3_premature_charge_drop_in_dock = true;
                            self.g3_charge_off_sec = Some(drop_sec);
                            self.g3_charge_off_within_2s_passed = false;
                        }
                    }
                }
            }

            if !self.g3_premature_charge_drop_in_dock {
                if let Some(u_ms) = self.g3_undocked_ms {
                    if self.g3_charge_off_sec.is_none() {
                        if !t.is_charging && t.hardware_chg_pin == 0 {
                            let off_ms = self.g3_charge_off_ms.unwrap_or(now_ms);
                            let sec = ((off_ms - u_ms).abs() as f64) / 1000.0;
                            self.g3_charge_off_sec = Some(sec);
                            self.g3_charge_off_within_2s_passed = sec <= CHARGE_OFF_MAX_SECONDS;
                        } else {
                            let sec = (now_ms - u_ms) as f64 / 1000.0;
                            if sec > CHARGE_OFF_MAX_SECONDS {
                                self.g3_charge_off_sec = Some(sec);
                                self.g3_charge_off_within_2s_passed = false;
                            }
                        }
                    }
                }
            }
        }

        // 3.4: Sönme sonrası tekrar dock -> <= 5 sn CHG
        if self.g3_charge_off_sec.is_some()
            && !self.g3_premature_charge_drop_in_dock
            && self.g3_redocked_ms.is_none()
            && in_dock
            && prev_in_dock == Some(false)
        {
            self.g3_redocked_ms = Some(now_ms);
        }
        if let Some(r_ms) = self.g3_redocked_ms {
            if self.g3_redock_on_sec.is_none() {
                let sec = (now_ms - r_ms) as f64 / 1000.0;
                if hw_charging {
                    self.g3_redock_on_sec = Some(sec);
                    self.g3_redock_within_5s_passed = sec <= CHARGE_DETECT_MAX_SECONDS;
                } else if sec > CHARGE_DETECT_MAX_SECONDS {
                    self.g3_redock_on_sec = Some(sec);
                    self.g3_redock_within_5s_passed = false;
                }
            }
        }

        self.g3_prev_in_dock = Some(in_dock);
        self.g3_prev_charging = hw_charging;

        let fmt = |v: Option<f64>| {
            v.map(|s| format!("{s:.1}sn"))
                .unwrap_or_else(|| "--".into())
        };
        let detail = if self.g3_premature_charge_drop_in_dock {
            "HATA: İstasyon içindeyken şarj erken kesildi!".to_string()
        } else {
            format!(
                "CHG Pin: {} | Yanma: {} (<=5) | Sönme: {} (<=2) | Tekrar: {} (<=5)",
                t.hardware_chg_pin,
                fmt(self.g3_charge_on_sec),
                fmt(self.g3_charge_off_sec),
                fmt(self.g3_redock_on_sec),
            )
        };
        self.latest_progress = self.build_progress(
            "Görev 3: Otomatik Şarj Denetimi",
            &detail,
            self.g3_premature_charge_drop_in_dock,
            if self.g3_premature_charge_drop_in_dock {
                Some("İstasyon içindeyken şarj erken kesildi.".into())
            } else {
                None
            },
        );
    }

    /// Denetim Düzeltmesi (#8):
    /// 0.8-1.2 m bandına ulaşma kalıcı olarak kaydedilir; ufak bir 1.25 m taşması tüm denemeyi kilitlemez.
    fn evaluate_mission_4(
        &mut self,
        t: &RobotTelemetry,
        pose: Option<&VisionPoseEstimate>,
        dt: f64,
    ) {
        if t.pitch_deg.abs() >= MAX_PITCH_FAIL_DEG || t.roll_deg.abs() >= G4_MAX_ROLL_DEG {
            self.g4_medicine_box_stable = false;
        }
        if !self.g4_step1_wait_5s {
            if Self::is_stationary(t, pose) {
                self.g4_static_seconds += dt;
                if self.g4_static_seconds >= 5.0 {
                    self.g4_step1_wait_5s = true;
                }
            } else {
                self.g4_static_seconds = 0.0;
            }
        }
        if self.g4_step1_wait_5s {
            self.g4_max_displacement = self.g4_max_displacement.max(self.measured_distance_meters);
            if (DISTANCE_MIN_METERS..=DISTANCE_MAX_METERS).contains(&self.measured_distance_meters) {
                self.g4_reached_valid_band = true;
            }
            if self.measured_distance_meters > G4_HARD_OVERFLOW_M {
                self.g4_overflowed = true;
            }
            self.g4_step2_drive_1m = self.g4_reached_valid_band && !self.g4_overflowed;
        }
        if self.g4_step2_drive_1m && t.is_charging && t.hardware_chg_pin == 1 {
            self.g4_step3_return_dock_and_charge = true;
        }

        let detail = format!(
            "Kutu Stabil: {} | 5sn Bekleme: {} | 1m Sürüş: {} | Şarj: {}",
            if self.g4_medicine_box_stable {
                "EVET"
            } else {
                "HAYIR"
            },
            if self.g4_step1_wait_5s {
                "✓".into()
            } else {
                format!("{:.1}sn", self.g4_static_seconds)
            },
            if self.g4_step2_drive_1m {
                "✓".into()
            } else {
                format!("{:.2}m", self.g4_max_displacement)
            },
            if self.g4_step3_return_dock_and_charge {
                "✓"
            } else {
                ".."
            },
        );
        self.latest_progress = self.build_progress(
            &format!("Görev 4: Deneme {} / 4", self.g4_current_trial),
            &detail,
            false,
            None,
        );
    }

    pub fn record_integrated_trial(&mut self) -> TestResult {
        self.record_integrated_trial_with_mode(false)
    }

    pub fn record_integrated_trial_with_mode(&mut self, is_simulation: bool) -> TestResult {
        let trial_passed = !self.connection_lost_violation
            && !self.robot_fell
            && self.g4_medicine_box_stable
            && self.g4_step1_wait_5s
            && self.g4_step2_drive_1m
            && self.g4_step3_return_dock_and_charge;

        if self.g4_trial_results.len() >= 4 {
            self.reset_g4_trials();
        }
        self.g4_trial_results.push(trial_passed);
        if trial_passed {
            self.g4_passed_trials_count += 1;
        }
        self.test_sequence_counter += 1;

        let fail_reason = if self.connection_lost_violation {
            "bağlantı > 2 sn koptu".to_string()
        } else if self.robot_fell {
            "robot devrildi".to_string()
        } else if !self.g4_medicine_box_stable {
            "ilaç kutusu stabil değil".to_string()
        } else if !self.g4_step1_wait_5s {
            "5 sn bekleme yok".to_string()
        } else if !self.g4_step2_drive_1m {
            format!(
                "sürüş 0.8-1.2 m bandında değil ({:.2} m)",
                self.g4_max_displacement
            )
        } else {
            "dock + donanımsal şarj yok".to_string()
        };

        let notes = format!(
            "Bütünleşik Görev Deneme {}/4: {} • Seri: {}/20",
            self.g4_trial_results.len(),
            if trial_passed {
                "GEÇTİ (+5 Puan)".to_string()
            } else {
                format!("KALDI (0 Puan) — {fail_reason}")
            },
            self.g4_passed_trials_count * 5
        );

        let result = TestResult::new_utc(
            format!("G4-DENEME-{}", self.g4_trial_results.len()),
            MissionType::IntegratedMission,
            trial_passed,
            if trial_passed { POINTS_PER_SUBTEST } else { 0 },
            self.elapsed_seconds,
            Some(self.g4_max_displacement),
            Some(self.max_pitch_deviation_deg),
            notes,
        )
        .with_simulation(is_simulation);

        self.g4_current_trial = (self.g4_trial_results.len() + 1).min(4);
        self.reset_g4_trial_state();
        self.last_tick_ts_ms = None;
        self.elapsed_seconds = 0.0;
        self.max_pitch_deviation_deg = 0.0;
        self.completed_results.push(result.clone());
        result
    }

    pub fn stop_mission(&mut self) -> TestResult {
        self.stop_mission_with_mode(false)
    }

    pub fn stop_mission_with_mode(&mut self, is_simulation: bool) -> TestResult {
        self.is_evaluating = false;
        let mission = self.active_mission.unwrap_or(MissionType::StaticBalance);
        if mission == MissionType::IntegratedMission {
            let r = self.record_integrated_trial_with_mode(is_simulation);
            self.latest_progress = self.build_progress(
                if r.is_passed {
                    "DENEME: GEÇTİ"
                } else {
                    "DENEME: KALDI"
                },
                &r.summary_notes,
                !r.is_passed,
                None,
            );
            return r;
        }

        self.test_sequence_counter += 1;
        let ok = |v: bool| if v { "✓" } else { "✗" };
        let sec = |v: Option<f64>| {
            v.map(|s| format!("{s:.1}sn"))
                .unwrap_or_else(|| "--".into())
        };
        let m = |v: Option<f64>| {
            v.map(|d| format!("{d:.2}m"))
                .unwrap_or_else(|| "--".into())
        };

        let mut is_passed = false;
        let notes = if self.connection_lost_violation {
            "KALDI (0 Puan): Bağlantı 2.0 sn'den uzun koptu (Ö4.1 ihlali).".to_string()
        } else if self.robot_fell || self.max_pitch_deviation_deg >= MAX_PITCH_FAIL_DEG {
            format!(
                "KALDI (0 Puan): Robot devrildi (maks eğim {:.1}°).",
                self.max_pitch_deviation_deg
            )
        } else {
            match mission {
                MissionType::StaticBalance => {
                    let rec_ok = self.g1_pos_recovered && self.g1_neg_recovered;
                    is_passed = self.g1_balance_30s_passed
                        && self.g1_forward_passed
                        && self.g1_backward_passed
                        && rec_ok;
                    format!(
                        "{}: 1.1 Denge {} ({:.1}sn) • 1.2 İleri {} ({}) • 1.3 Geri {} ({}) • 1.4 Toparlanma +{} ({}) -{} ({})",
                        if is_passed { "GEÇTİ (5 Puan)" } else { "KALDI (0 Puan)" },
                        ok(self.g1_balance_30s_passed),
                        self.g1_balance_seconds,
                        ok(self.g1_forward_passed),
                        m(self.g1_forward_distance),
                        ok(self.g1_backward_passed),
                        m(self.g1_backward_distance),
                        ok(self.g1_pos_recovered),
                        sec(self.g1_pos_recovery_sec),
                        ok(self.g1_neg_recovered),
                        sec(self.g1_neg_recovery_sec),
                    )
                }
                MissionType::WearableControl => {
                    let dir_count = self.g2_directional_verified_count();
                    is_passed = self.g2_command_sent_ms.is_some()
                        && self.g2_reaction_under_2s_passed
                        && self.g2_displacement_or_turn_passed
                        && self.g2_balanced_stop_passed
                        && dir_count == 4;
                    format!(
                        "{}: Komut {} ({}) • Tepki {} ({}) • Hedef hareket {} • Dengeli duruş {} • Doğrulanan komutlar {}/4{}",
                        if is_passed { "GEÇTİ (5 Puan)" } else { "KALDI (0 Puan)" },
                        self.g2_pending_command.as_deref().unwrap_or("yok"),
                        self.g2_command_source,
                        ok(self.g2_reaction_under_2s_passed),
                        sec(self.g2_command_reaction_sec),
                        ok(self.g2_displacement_or_turn_passed),
                        ok(self.g2_balanced_stop_passed),
                        dir_count,
                        if self.g2_verified_commands.contains("CMD_STOP") {
                            " (+DUR)"
                        } else {
                            ""
                        },
                    )
                }
                MissionType::AutoDockingCharge => {
                    is_passed = self.g3_charge_on_within_5s_passed
                        && self.g3_charge_off_within_2s_passed
                        && !self.g3_premature_charge_drop_in_dock
                        && self.g3_redock_within_5s_passed;
                    format!(
                        "{}: Yanma {} ({}) • Sönme {} ({}){} • Tekrar yanma {} ({})",
                        if is_passed { "GEÇTİ (5 Puan)" } else { "KALDI (0 Puan)" },
                        ok(self.g3_charge_on_within_5s_passed),
                        sec(self.g3_charge_on_sec),
                        ok(self.g3_charge_off_within_2s_passed && !self.g3_premature_charge_drop_in_dock),
                        sec(self.g3_charge_off_sec),
                        if self.g3_premature_charge_drop_in_dock {
                            " [dock içi erken kesilme]"
                        } else {
                            ""
                        },
                        ok(self.g3_redock_within_5s_passed),
                        sec(self.g3_redock_on_sec),
                    )
                }
                MissionType::IntegratedMission => String::new(),
            }
        };

        let result = TestResult::new_utc(
            format!("TEST-{:03}", self.test_sequence_counter),
            mission,
            is_passed,
            if is_passed { POINTS_PER_SUBTEST } else { 0 },
            self.elapsed_seconds,
            Some(self.measured_distance_meters),
            Some(self.max_pitch_deviation_deg),
            notes.clone(),
        )
        .with_simulation(is_simulation);
        self.completed_results.push(result.clone());
        self.latest_progress = self.build_progress(
            if is_passed {
                "SONUÇ: GEÇTİ (PASS)"
            } else {
                "SONUÇ: KALDI (FAIL)"
            },
            &notes,
            !is_passed,
            None,
        );
        result
    }

    fn build_progress(
        &self,
        step_title: &str,
        detail: &str,
        has_failed_early: bool,
        failure_reason: Option<String>,
    ) -> MissionLiveProgress {
        let mission = self.active_mission.unwrap_or(MissionType::StaticBalance);
        let (items, states) = match mission {
            MissionType::StaticBalance => (
                vec![
                    "1.1: 30 sn Hareketsiz Denge (|pitch| < 15°)".into(),
                    "1.2: İleri 0.8-1.2 m + >= 3 sn Durma".into(),
                    "1.3: Geri 0.8-1.2 m + >= 3 sn Durma".into(),
                    "1.4: +10° ve -10° Darbeden <= 10 sn Toparlanma".into(),
                ],
                vec![
                    self.g1_balance_30s_passed,
                    self.g1_forward_passed,
                    self.g1_backward_passed,
                    self.g1_pos_recovered && self.g1_neg_recovered,
                ],
            ),
            MissionType::WearableControl => {
                let dir_count = self.g2_directional_verified_count();
                (
                    vec![
                        "2.1: Komut Zaman Damgası Alındı".into(),
                        "2.2: Ölçülen Tepki Süresi <= 2.0 sn".into(),
                        format!(
                            "2.3: 4 Yön Komutu ({dir_count}/4) — ~0.5 m / 90°±20°{}",
                            if self.g2_verified_commands.contains("CMD_STOP") {
                                " • DUR ✓"
                            } else {
                                ""
                            }
                        ),
                        "2.4: Komut Sonrası Dengeli Duruş".into(),
                    ],
                    vec![
                        self.g2_command_sent_ms.is_some(),
                        self.g2_reaction_under_2s_passed,
                        dir_count == 4,
                        self.g2_balanced_stop_passed,
                    ],
                )
            }
            MissionType::AutoDockingCharge => (
                vec![
                    "3.1: Şarjsız Dock Girişi (r <= 30 cm, 90°)".into(),
                    "3.2: <= 5.0 sn Donanımsal CHG Yanması".into(),
                    "3.3: Çekilince <= 2.0 sn CHG Sönmesi".into(),
                    "3.4: Tekrar Konunca <= 5.0 sn CHG Yanması".into(),
                ],
                vec![
                    self.g3_dock_entered_ms.is_some(),
                    self.g3_charge_on_within_5s_passed,
                    self.g3_charge_off_within_2s_passed && !self.g3_premature_charge_drop_in_dock,
                    self.g3_redock_within_5s_passed,
                ],
            ),
            MissionType::IntegratedMission => (
                vec![
                    "4.1: Başlangıçta 5.0 sn Hareketsiz Bekleme".into(),
                    "4.2: İlaç Kutusu ile 0.8-1.2 m Sürüş".into(),
                    "4.3: Dock Yaklaşma & Donanımsal Şarj".into(),
                    "4.4: İlaç Kutusu Devrilmeden Korundu".into(),
                ],
                vec![
                    self.g4_step1_wait_5s,
                    self.g4_step2_drive_1m,
                    self.g4_step3_return_dock_and_charge,
                    self.g4_medicine_box_stable,
                ],
            ),
        };
        let all_done = states.iter().all(|s| *s);
        MissionLiveProgress {
            mission_code: mission.code().into(),
            is_evaluating: self.is_evaluating,
            elapsed_seconds: self.elapsed_seconds,
            current_step_title: step_title.into(),
            status_detail: detail.into(),
            measured_distance_meters: self.measured_distance_meters,
            max_pitch_deviation_deg: self.max_pitch_deviation_deg,
            command_reaction_seconds: self.g2_command_reaction_sec,
            charge_detection_seconds: self.g3_charge_on_sec,
            charge_turnoff_seconds: self.g3_charge_off_sec,
            completed_trials: self.g4_trial_results.len(),
            total_trials: if mission == MissionType::IntegratedMission {
                4
            } else {
                1
            },
            current_score: if mission == MissionType::IntegratedMission {
                (self.g4_passed_trials_count as i32) * POINTS_PER_SUBTEST
            } else if all_done {
                POINTS_PER_SUBTEST
            } else {
                0
            },
            checklist_items: items,
            checklist_states: states,
            has_failed_early,
            failure_reason,
        }
    }
}
