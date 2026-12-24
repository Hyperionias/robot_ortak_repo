#pragma once
#include <Arduino.h>

enum class RobotMode : uint8_t {
    IDLE = 0,
    BALANCE = 1,
    DOCKING = 2,
    CHARGING = 3,
    FAULT = 4,
    EMERGENCY_STOP = 5
};

enum class MotionDir : uint8_t {
    NONE = 0,
    FORWARD = 1,
    BACKWARD = 2,
    TURN_LEFT = 3,
    TURN_RIGHT = 4
};

enum class CmdType : uint8_t {
    NONE = 0,
    FORWARD = 1,
    BACKWARD = 2,
    LEFT = 3,
    RIGHT = 4,
    STOP = 5,
    START_AUTODOCK = 6,
    RESET = 7,
    EMERGENCY_STOP = 8,
    CATCH = 9   // Yalniz USB seri: IDLE'da egik tutulan robotu yakala
};

enum class CmdSource : uint8_t {
    NONE = 0,
    SERIAL_USB = 1,
    WIFI_APP = 2,
    GLOVE_ESPNOW = 3
};

struct StateVector {
    float x;
    float theta;
    float psi;
    float x_dot;
    float theta_dot;
    float psi_dot;
};

struct ControlCmd {
    float T_sum;
    float T_diff;
    float V_L;
    float V_R;
};

struct CommandTarget {
    float x_ref;
    float psi_ref;
};

struct RobotCommand {
    CmdType   type;
    CmdSource source;
    char      commandId[48];
    float     targetDistanceM;
    float     targetAngleDeg;
    float     durationSec;
    float     speedLimitMps;
    uint32_t  receivedMs;
    bool      isFailsafe;   // Eldiven kopunca / olcumu gecersizken uretilen DUR
};

struct TelemetrySnapshot {
    RobotMode mode;
    MotionDir motionDir;
    bool      isRecovering;
    float     pitchDeg;
    float     rollDeg;
    float     yawDeg;
    float     distanceM;
    int       batteryPct;
    float     batteryVoltageV;
    bool      isCharging;
    int       hardwareChgPin;
    char      lastCommand[24];
    int32_t   commandLatencyMs;
    bool      gloveConnected;   // Paket geliyor, IMU ve kalibrasyon gecerli (yalniz USB seri)
    bool      urgent;
};
