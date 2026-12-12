import 'package:flutter/material.dart';

/// Robot çalışma durumları (protocol.json uyumlu)
enum RobotState {
  idle('IDLE', 'Boşta / Durgun'),
  balancing('BALANCING', 'Dengeleniyor'),
  movingForward('MOVING_FORWARD', 'İleri Hareket'),
  movingBackward('MOVING_BACKWARD', 'Geri Hareket'),
  turningLeft('TURNING_LEFT', 'Sola Dönüş'),
  turningRight('TURNING_RIGHT', 'Sağa Dönüş'),
  stationDocking('STATION_DOCKING', 'İstasyona Yanaşıyor'),
  charging('CHARGING', 'Şarj Oluyor'),
  recovering('RECOVERING', 'Toparlanıyor'),
  fallen('FALLEN', 'Düştü / Devrildi'),
  emergencyStop('EMERGENCY_STOP', 'Acil Durdurma');

  final String wireName;
  final String label;

  const RobotState(this.wireName, this.label);

  static RobotState fromString(String? value) {
    if (value == null) return RobotState.idle;
    final normalized = value.trim().toUpperCase();
    for (final state in RobotState.values) {
      if (state.wireName == normalized) {
        return state;
      }
    }
    return RobotState.idle;
  }

  bool get isMoving =>
      this == RobotState.movingForward ||
      this == RobotState.movingBackward ||
      this == RobotState.turningLeft ||
      this == RobotState.turningRight;

  bool get isFault => this == RobotState.fallen || this == RobotState.emergencyStop;

  Color get color {
    switch (this) {
      case RobotState.balancing:
      case RobotState.charging:
        return const Color(0xFF2EC4B6);
      case RobotState.movingForward:
      case RobotState.movingBackward:
      case RobotState.turningLeft:
      case RobotState.turningRight:
      case RobotState.stationDocking:
        return const Color(0xFF00ADB5);
      case RobotState.recovering:
        return const Color(0xFFFF9F1C);
      case RobotState.fallen:
      case RobotState.emergencyStop:
        return const Color(0xFFE71D36);
      case RobotState.idle:
        return const Color(0xFF9E9E9E);
    }
  }
}
