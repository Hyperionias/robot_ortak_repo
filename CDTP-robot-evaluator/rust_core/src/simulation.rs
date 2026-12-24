use std::f64::consts::PI;

use chrono::Utc;
use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::constants::{MAX_PITCH_FAIL_DEG, SIM_START_X};
use crate::models::{round_to, RobotState, RobotTelemetry};

const MAX_SPEED: f64 = 1.2;
const ACCEL_RATE: f64 = 1.8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationSnapshot {
    pub pitch: f64,
    pub pitch_velocity: f64,
    pub roll: f64,
    pub yaw: f64,
    pub position_x: f64,
    pub position_y: f64,
    pub speed: f64,
    pub total_distance: f64,
    pub battery_level: f64,
    pub battery_voltage: f64,
    pub is_charging: bool,
    pub hardware_chg_pin: i32,
    pub robot_state: RobotState,
    pub last_command: Option<String>,
    pub throttle_input: f64,
    pub steer_input: f64,
    pub is_braking: bool,
    pub is_running: bool,
}

pub struct RobotSimulationEngine {
    pub pitch: f64,
    pub pitch_velocity: f64,
    pub roll: f64,
    pub yaw: f64,
    pub position_x: f64,
    pub position_y: f64,
    pub speed: f64,
    pub total_distance: f64,
    pub battery_level: f64,
    pub battery_voltage: f64,
    pub is_charging: bool,
    pub hardware_chg_pin: i32,
    pub robot_state: RobotState,
    pub last_command: Option<String>,
    pub packet_counter: i64,
    pub throttle_input: f64,
    pub steer_input: f64,
    pub is_braking: bool,
    pub is_running: bool,
}

impl RobotSimulationEngine {
    pub fn new() -> Self {
        Self {
            pitch: 0.0,
            pitch_velocity: 0.0,
            roll: 0.0,
            yaw: 0.0,
            position_x: SIM_START_X,
            position_y: 0.0,
            speed: 0.0,
            total_distance: 0.0,
            battery_level: 88.0,
            battery_voltage: 11.85,
            is_charging: true,
            hardware_chg_pin: 1,
            robot_state: RobotState::Balancing,
            last_command: Some("DUR".into()),
            packet_counter: 0,
            throttle_input: 0.0,
            steer_input: 0.0,
            is_braking: false,
            is_running: false,
        }
    }

    pub fn snapshot(&self) -> SimulationSnapshot {
        SimulationSnapshot {
            pitch: self.pitch,
            pitch_velocity: self.pitch_velocity,
            roll: self.roll,
            yaw: self.yaw,
            position_x: self.position_x,
            position_y: self.position_y,
            speed: self.speed,
            total_distance: self.total_distance,
            battery_level: self.battery_level,
            battery_voltage: self.battery_voltage,
            is_charging: self.is_charging,
            hardware_chg_pin: self.hardware_chg_pin,
            robot_state: self.robot_state,
            last_command: self.last_command.clone(),
            throttle_input: self.throttle_input,
            steer_input: self.steer_input,
            is_braking: self.is_braking,
            is_running: self.is_running,
        }
    }

    pub fn set_input(&mut self, forward: f64, turn: f64, brake: bool) {
        self.throttle_input = forward.clamp(-1.0, 1.0);
        self.steer_input = turn.clamp(-1.0, 1.0);
        self.is_braking = brake;

        self.last_command = Some(if self.throttle_input > 0.1 {
            "İLERİ".into()
        } else if self.throttle_input < -0.1 {
            "GERİ".into()
        } else if self.steer_input < -0.1 {
            "SOLA_DON".into()
        } else if self.steer_input > 0.1 {
            "SAGA_DON".into()
        } else if self.is_braking {
            "FREN".into()
        } else {
            "DENGE".into()
        });
    }

    pub fn apply_gateway_command(&mut self, cmd: &str) {
        match cmd.trim().to_uppercase().as_str() {
            "CMD_FORWARD" => self.set_input(0.85, 0.0, false),
            "CMD_BACKWARD" => self.set_input(-0.85, 0.0, false),
            "CMD_LEFT" => self.set_input(0.0, -0.9, false),
            "CMD_RIGHT" => self.set_input(0.0, 0.9, false),
            "CMD_STOP" | "CMD_EMERGENCY_STOP" => self.set_input(0.0, 0.0, true),
            "CMD_RESET" => self.reset(SIM_START_X, 0.0),
            _ => {}
        }
    }

    pub fn apply_impulse(&mut self, degree: f64) {
        self.pitch += degree;
        self.pitch_velocity += if degree > 0.0 { 15.0 } else { -15.0 };
        self.robot_state = RobotState::Recovering;
        self.last_command = Some(if degree > 0.0 {
            "DARBE_+10".into()
        } else {
            "DARBE_-10".into()
        });
    }

    pub fn trigger_fall(&mut self) {
        self.pitch = 25.0;
        self.robot_state = RobotState::Fallen;
        self.throttle_input = 0.0;
        self.steer_input = 0.0;
        self.speed = 0.0;
    }

    pub fn reset(&mut self, start_x: f64, start_y: f64) {
        self.position_x = start_x;
        self.position_y = start_y;
        self.speed = 0.0;
        self.total_distance = 0.0;
        self.pitch = 0.0;
        self.pitch_velocity = 0.0;
        self.roll = 0.0;
        self.yaw = 0.0;
        self.throttle_input = 0.0;
        self.steer_input = 0.0;
        self.is_braking = false;
        self.robot_state = RobotState::Balancing;
        self.last_command = Some("SIFIRLANDI".into());
        self.check_dock_status();
    }

    pub fn update_physics(&mut self, dt: f64) {
        if self.robot_state == RobotState::Fallen {
            self.speed *= 0.8;
            self.throttle_input = 0.0;
            self.steer_input = 0.0;
            return;
        }

        let target_speed = self.throttle_input * MAX_SPEED;
        if self.is_braking {
            self.speed *= 0.85;
        } else {
            self.speed += (target_speed - self.speed) * ACCEL_RATE * dt;
        }

        if self.steer_input.abs() > 0.05 {
            self.yaw = (self.yaw + self.steer_input * 90.0 * dt) % 360.0;
            if self.yaw < 0.0 {
                self.yaw += 360.0;
            }
            self.roll = (self.roll + (self.steer_input * 2.5 - self.roll) * 0.1).clamp(-4.0, 4.0);
        } else {
            self.roll *= 0.90;
        }

        let yaw_rad = self.yaw * PI / 180.0;
        let delta_dist = self.speed * dt;
        let mut new_x = self.position_x + delta_dist * yaw_rad.cos();
        let mut new_y = self.position_y + delta_dist * yaw_rad.sin();

        if !(0.05..=2.20).contains(&new_x) || !(-0.75..=0.75).contains(&new_y) {
            self.speed = 0.0;
            new_x = new_x.clamp(0.05, 2.20);
            new_y = new_y.clamp(-0.75, 0.75);
            self.last_command = Some("DUVARA_CARPTI".into());
        }
        self.position_x = new_x;
        self.position_y = new_y;
        self.total_distance += delta_dist.abs();

        let mut target_lean = if self.throttle_input.abs() > 0.05 {
            3.2 * self.throttle_input
        } else {
            0.0
        };
        let mut rng = rand::thread_rng();
        target_lean += (rng.gen::<f64>() - 0.5) * 0.4;

        let pitch_err = target_lean - self.pitch;
        let pitch_acc = (45.0 * pitch_err) - (6.5 * self.pitch_velocity);
        self.pitch_velocity += pitch_acc * dt;
        self.pitch += self.pitch_velocity * dt;

        if self.pitch.abs() >= MAX_PITCH_FAIL_DEG {
            self.robot_state = RobotState::Fallen;
            self.last_command = Some("DEVRİLDİ".into());
            return;
        }

        self.robot_state = if self.pitch.abs() > 6.0 {
            RobotState::Recovering
        } else if self.speed > 0.05 {
            RobotState::MovingForward
        } else if self.speed < -0.05 {
            RobotState::MovingBackward
        } else if self.steer_input < -0.1 {
            RobotState::TurningLeft
        } else if self.steer_input > 0.1 {
            RobotState::TurningRight
        } else {
            RobotState::Balancing
        };

        self.check_dock_status();
        self.update_battery(dt);
    }

    fn check_dock_status(&mut self) {
        if self.position_x <= 0.28 && self.position_y.abs() <= 0.20 {
            self.is_charging = true;
            self.hardware_chg_pin = 1;
        } else {
            self.is_charging = false;
            self.hardware_chg_pin = 0;
        }
    }

    fn update_battery(&mut self, dt: f64) {
        if self.is_charging {
            self.battery_level = (self.battery_level + 0.5 * dt).min(100.0);
            self.battery_voltage = 11.1 + (self.battery_level / 100.0) * 1.5;
        } else {
            let drain = if self.speed.abs() > 0.05 { 0.08 } else { 0.02 } * dt;
            self.battery_level = (self.battery_level - drain).max(5.0);
            self.battery_voltage = 10.5 + (self.battery_level / 100.0) * 1.8;
        }
    }

    pub fn generate_telemetry_packet(&mut self) -> RobotTelemetry {
        self.packet_counter += 1;
        let mut rng = rand::thread_rng();
        RobotTelemetry {
            timestamp_ms: Utc::now().timestamp_millis(),
            packet_id: self.packet_counter,
            pitch_deg: round_to(self.pitch, 2),
            roll_deg: round_to(self.roll, 2),
            // Telemetri sözleşmesi (firmware ile aynı): pozitif yaw = SOL, [-180, 180)
            yaw_deg: round_to((180.0 - self.yaw).rem_euclid(360.0) - 180.0, 1),
            battery_pct: self.battery_level.round() as i32,
            battery_voltage_v: round_to(self.battery_voltage, 2),
            is_charging: self.is_charging,
            hardware_chg_pin: self.hardware_chg_pin,
            robot_state: self.robot_state,
            last_command: self.last_command.clone(),
            command_latency_ms: Some(25 + rng.gen_range(0..35)),
            distance_traveled_m: round_to(self.position_x, 2),
            crc: None,
        }
    }
}
