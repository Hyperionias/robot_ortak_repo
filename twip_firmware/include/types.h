#pragma once
#include <Arduino.h>

enum class RobotMode : uint8_t {
    IDLE = 0,
    BALANCE = 1,
    DOCKING = 2,
    CHARGING = 3,
    FAULT = 4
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