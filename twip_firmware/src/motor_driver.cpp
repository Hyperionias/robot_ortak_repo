#include "motor_driver.h"
#include "config.h"
#include <math.h>

void MotorDriver::begin() {
    // Arduino-ESP32 v3.x LEDC API: ledcAttach(pin, freq, resolution)
    ledcAttach(Pins::MOT_L_RPWM, PWM_FREQ, PWM_RES);
    ledcAttach(Pins::MOT_L_LPWM, PWM_FREQ, PWM_RES);
    ledcAttach(Pins::MOT_R_RPWM, PWM_FREQ, PWM_RES);
    ledcAttach(Pins::MOT_R_LPWM, PWM_FREQ, PWM_RES);

    stopAll();
}

void MotorDriver::stopAll() {
    ledcWrite(Pins::MOT_L_RPWM, 0);
    ledcWrite(Pins::MOT_L_LPWM, 0);
    ledcWrite(Pins::MOT_R_RPWM, 0);
    ledcWrite(Pins::MOT_R_LPWM, 0);
}

void MotorDriver::writeChannel(uint8_t pinFwd, uint8_t pinRev, float voltage) {
    float vClamped = constrain(voltage, -RobotParams::V_BAT, RobotParams::V_BAT);
    uint32_t duty = (uint32_t)((fabsf(vClamped) / RobotParams::V_BAT) * 1023.0f);

    if (vClamped > 0.01f) {
        ledcWrite(pinFwd, duty);
        ledcWrite(pinRev, 0);
    } else if (vClamped < -0.01f) {
        ledcWrite(pinFwd, 0);
        ledcWrite(pinRev, duty);
    } else {
        ledcWrite(pinFwd, 0);
        ledcWrite(pinRev, 0);
    }
}

void MotorDriver::setDirectVoltage(float V_L, float V_R) {
    writeChannel(Pins::MOT_L_RPWM, Pins::MOT_L_LPWM, V_L);
    writeChannel(Pins::MOT_R_RPWM, Pins::MOT_R_LPWM, V_R);
}

void MotorDriver::applyTorque(float T_sum, float T_diff, const StateVector& st, ControlCmd& outCmd) {
    using namespace RobotParams;

    float T_L_cmd = 0.5f * (T_sum - T_diff);
    float T_R_cmd = 0.5f * (T_sum + T_diff);

    float w_rel_R = (st.x_dot + 0.5f * TRACK_WIDTH * st.psi_dot) / WHEEL_RADIUS - st.theta_dot;
    float w_rel_L = (st.x_dot - 0.5f * TRACK_WIDTH * st.psi_dot) / WHEEL_RADIUS - st.theta_dot;

    float V_L_raw = (R_MOT / KT_EFF) * T_L_cmd + KE_MOT * GEAR_RATIO * w_rel_L;
    float V_R_raw = (R_MOT / KT_EFF) * T_R_cmd + KE_MOT * GEAR_RATIO * w_rel_R;

    float V_L = V_L_raw + V_COMP * tanhf(V_L_raw / V_COMP_SLOPE);
    float V_R = V_R_raw + V_COMP * tanhf(V_R_raw / V_COMP_SLOPE);

    V_L = constrain(V_L, -V_BAT, V_BAT);
    V_R = constrain(V_R, -V_BAT, V_BAT);

    outCmd.T_sum  = T_sum;
    outCmd.T_diff = T_diff;
    outCmd.V_L    = V_L;
    outCmd.V_R    = V_R;

    setDirectVoltage(V_L, V_R);
}