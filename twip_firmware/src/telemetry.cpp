#include "telemetry.h"

void Telemetry::begin() {
    Serial.begin(115200);
}

void Telemetry::pollSerialCommands(RobotMode& mode, float& deltaX, float& deltaPsi,
                                   float& duration, bool& hasNewMove) {
    hasNewMove = false;
    if (!Serial.available()) return;

    char cmd = (char)Serial.read();
    if (cmd == '\n' || cmd == '\r' || cmd == ' ') return;

    if (cmd == 'f' || cmd == 'F') {
        if (mode == RobotMode::BALANCE) {
            deltaX = 0.50f; deltaPsi = 0.0f; duration = 2.5f;
            hasNewMove = true;
            Serial.println(F("CMD: +0.50 m ileri S-Curve"));
        }
    } else if (cmd == 'b' || cmd == 'B') {
        if (mode == RobotMode::BALANCE) {
            deltaX = -0.30f; deltaPsi = 0.0f; duration = 2.0f;
            hasNewMove = true;
            Serial.println(F("CMD: -0.30 m geri S-Curve"));
        }
    } else if (cmd == 'l' || cmd == 'L') {
        if (mode == RobotMode::BALANCE) {
            deltaX = 0.0f; deltaPsi = 90.0f * DEG_TO_RAD; duration = 1.5f;
            hasNewMove = true;
            Serial.println(F("CMD: +90 deg sola S-Curve"));
        }
    } else if (cmd == 'k' || cmd == 'K') {
        if (mode == RobotMode::BALANCE) {
            deltaX = 0.0f; deltaPsi = -90.0f * DEG_TO_RAD; duration = 1.5f;
            hasNewMove = true;
            Serial.println(F("CMD: -90 deg saga S-Curve"));
        }
    } else if (cmd == 'd' || cmd == 'D') {
        if (mode == RobotMode::BALANCE) {
            mode = RobotMode::DOCKING;
            Serial.println(F("CMD: Sarj istasyonu (DOCKING) modu aktif"));
        } else {
            Serial.println(F("UYARI: DOCKING yalnizca BALANCE modunda baslatilabilir."));
        }
    } else if (cmd == 'x' || cmd == 'X') {
        if (mode != RobotMode::FAULT) {
            mode = RobotMode::IDLE;
            Serial.println(F("CMD: Durduruldu -> IDLE"));
        }
    }
}

void Telemetry::sendStatus1Hz(RobotMode mode, const StateVector& st, bool isCharging) {
    const char* modeStr = "IDLE";
    if      (mode == RobotMode::BALANCE)  modeStr = "BALANCE";
    else if (mode == RobotMode::DOCKING)  modeStr = "DOCKING";
    else if (mode == RobotMode::CHARGING) modeStr = "CHARGING";
    else if (mode == RobotMode::FAULT)    modeStr = "FAULT";

    Serial.printf("MODE:%s | x:%.3fm | th:%.2fdeg | psi:%.1fdeg | CHG:%d\n",
                  modeStr, st.x, st.theta * RAD_TO_DEG, st.psi * RAD_TO_DEG, isCharging ? 1 : 0);
}