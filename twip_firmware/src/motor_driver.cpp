#include "motor_driver.h"
#include "config.h"
#include <math.h>

#if ESP_ARDUINO_VERSION_MAJOR < 3
static constexpr uint8_t CH_L_RPWM = 0;
static constexpr uint8_t CH_L_LPWM = 1;
static constexpr uint8_t CH_R_RPWM = 2;
static constexpr uint8_t CH_R_LPWM = 3;
#endif

void MotorDriver::begin() {
#if ESP_ARDUINO_VERSION_MAJOR >= 3
    // Arduino-ESP32 v3.x LEDC API: ledcAttach(pin, freq, resolution)
    ledcAttach(Pins::MOT_L_RPWM, PWM_FREQ, PWM_RES);
    ledcAttach(Pins::MOT_L_LPWM, PWM_FREQ, PWM_RES);
    ledcAttach(Pins::MOT_R_RPWM, PWM_FREQ, PWM_RES);
    ledcAttach(Pins::MOT_R_LPWM, PWM_FREQ, PWM_RES);
#else
    // Arduino-ESP32 v2.x LEDC API: ledcSetup(channel, freq, res) + ledcAttachPin(pin, channel)
    ledcSetup(CH_L_RPWM, PWM_FREQ, PWM_RES);
    ledcSetup(CH_L_LPWM, PWM_FREQ, PWM_RES);
    ledcSetup(CH_R_RPWM, PWM_FREQ, PWM_RES);
    ledcSetup(CH_R_LPWM, PWM_FREQ, PWM_RES);
    ledcAttachPin(Pins::MOT_L_RPWM, CH_L_RPWM);
    ledcAttachPin(Pins::MOT_L_LPWM, CH_L_LPWM);
    ledcAttachPin(Pins::MOT_R_RPWM, CH_R_RPWM);
    ledcAttachPin(Pins::MOT_R_LPWM, CH_R_LPWM);
#endif

    stopAll();
}

void MotorDriver::stopAll() {
#if ESP_ARDUINO_VERSION_MAJOR >= 3
    ledcWrite(Pins::MOT_L_RPWM, 0);
    ledcWrite(Pins::MOT_L_LPWM, 0);
    ledcWrite(Pins::MOT_R_RPWM, 0);
    ledcWrite(Pins::MOT_R_LPWM, 0);
#else
    ledcWrite(CH_L_RPWM, 0);
    ledcWrite(CH_L_LPWM, 0);
    ledcWrite(CH_R_RPWM, 0);
    ledcWrite(CH_R_LPWM, 0);
#endif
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
#if ESP_ARDUINO_VERSION_MAJOR >= 3
    writeChannel(Pins::MOT_L_RPWM, Pins::MOT_L_LPWM, V_L);
    writeChannel(Pins::MOT_R_RPWM, Pins::MOT_R_LPWM, V_R);
#else
    writeChannel(CH_L_RPWM, CH_L_LPWM, V_L);
    writeChannel(CH_R_RPWM, CH_R_LPWM, V_R);
#endif
}

void MotorDriver::applyTorque(float T_sum, float T_diff, const StateVector& st, ControlCmd& outCmd) {
    using namespace RobotParams;

    float T_L_cmd = 0.5f * (T_sum - T_diff);
    float T_R_cmd = 0.5f * (T_sum + T_diff);

    float w_rel_R = (st.x_dot + 0.5f * TRACK_WIDTH * st.psi_dot) / WHEEL_RADIUS - st.theta_dot;
    float w_rel_L = (st.x_dot - 0.5f * TRACK_WIDTH * st.psi_dot) / WHEEL_RADIUS - st.theta_dot;

    float V_L_raw = (R_MOT / KT_EFF) * T_L_cmd + KE_MOT * GEAR_RATIO * w_rel_L;
    float V_R_raw = (R_MOT / KT_EFF) * T_R_cmd + KE_MOT * GEAR_RATIO * w_rel_R;

    float compL = V_COMP_L * tanhf(V_L_raw / V_COMP_SLOPE);
    float compR = V_COMP_R * tanhf(V_R_raw / V_COMP_SLOPE);
    float V_L = V_L_raw + compL;
    float V_R = V_R_raw + compR;

    V_L = constrain(V_L, -V_BAT, V_BAT);
    V_R = constrain(V_R, -V_BAT, V_BAT);

    // Anti-windup: gercekte uygulanan (12 V ile sinirlanmis) torku geri hesapla
    float T_L_eff = ((V_L - compL) - KE_MOT * GEAR_RATIO * w_rel_L) * (KT_EFF / R_MOT);
    float T_R_eff = ((V_R - compR) - KE_MOT * GEAR_RATIO * w_rel_R) * (KT_EFF / R_MOT);
    outCmd.T_sum  = T_L_eff + T_R_eff;
    outCmd.T_diff = T_R_eff - T_L_eff;
    outCmd.V_L    = V_L;
    outCmd.V_R    = V_R;

    setDirectVoltage(V_L, V_R);
}
