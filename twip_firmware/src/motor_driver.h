#pragma once
#include <Arduino.h>
#include "types.h"

class MotorDriver {
public:
    void begin();
    void applyTorque(float T_sum, float T_diff, const StateVector& st, ControlCmd& outCmd);
    void setDirectVoltage(float V_L, float V_R);
    void stopAll();

private:
    static constexpr uint32_t PWM_FREQ = 20000;
    static constexpr uint8_t  PWM_RES  = 10;

    void writeChannel(uint8_t pinFwd, uint8_t pinRev, float voltage);
};