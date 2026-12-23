#include "telemetry.h"
#include "wifi_link.h"
#include <string.h>

void Telemetry::begin() {
    Serial.begin(115200);
}

bool Telemetry::pollSerialCommands(RobotCommand& outCmd) {
    while (Serial.available()) {
        char c = (char)Serial.read();

        if (c == '\r' || c == '\n') {
            if (_lineLen > 0) {
                _lineBuf[_lineLen] = '\0';
                _lineLen = 0;

                // robot_alici.ino uyumlu "KOMUT:..." satirlari
                if (strncmp(_lineBuf, "KOMUT:", 6) == 0) {
                    const char* k = _lineBuf + 6;
                    outCmd = {};
                    outCmd.source = CmdSource::SERIAL_USB;
                    outCmd.receivedMs = millis();
                    if (strcmp(k, "ILERI") == 0)     { outCmd.type = CmdType::FORWARD;  return true; }
                    if (strcmp(k, "GERI") == 0)      { outCmd.type = CmdType::BACKWARD; return true; }
                    if (strcmp(k, "SOL") == 0)       { outCmd.type = CmdType::LEFT;     return true; }
                    if (strcmp(k, "SAG") == 0)       { outCmd.type = CmdType::RIGHT;    return true; }
                    if (strcmp(k, "DUR") == 0)       { outCmd.type = CmdType::STOP;     return true; }
                }
            }
            continue;
        }

        // Eger "KOMUT:" satir tamponu aktifse veya 'K' ile baslayan metin geliyorsa satir biriktir
        if (_lineLen > 0 || c == 'K') {
            if (_lineLen + 1 < sizeof(_lineBuf)) {
                _lineBuf[_lineLen++] = c;
            } else {
                _lineLen = 0;
            }
            continue;
        }

        if (c == ' ') continue;

        outCmd = {};
        outCmd.source = CmdSource::SERIAL_USB;
        outCmd.receivedMs = millis();

        if (c == 'f' || c == 'F')      { outCmd.type = CmdType::FORWARD; outCmd.targetDistanceM = 0.50f; return true; }
        if (c == 'b' || c == 'B')      { outCmd.type = CmdType::BACKWARD; outCmd.targetDistanceM = 0.50f; return true; }
        if (c == 'l' || c == 'L')      { outCmd.type = CmdType::LEFT; outCmd.targetAngleDeg = 90.0f; return true; }
        if (c == 'k')                  { outCmd.type = CmdType::RIGHT; outCmd.targetAngleDeg = 90.0f; return true; }
        if (c == '1' || c == 'g' || c == 'G') { outCmd.type = CmdType::FORWARD; outCmd.targetDistanceM = 1.00f; outCmd.durationSec = 4.0f; return true; }
        if (c == '2' || c == 'h' || c == 'H') { outCmd.type = CmdType::BACKWARD; outCmd.targetDistanceM = 1.00f; outCmd.durationSec = 4.0f; return true; }
        if (c == 'x' || c == 'X' || c == 's' || c == 'S') { outCmd.type = CmdType::STOP; return true; }
        if (c == 'd' || c == 'D')      { outCmd.type = CmdType::START_AUTODOCK; return true; }
        if (c == 'r' || c == 'R')      { outCmd.type = CmdType::RESET; return true; }
        if (c == 'e' || c == 'E')      { outCmd.type = CmdType::EMERGENCY_STOP; return true; }
        if (c == 'c' || c == 'C')      { outCmd.type = CmdType::CATCH; return true; }
    }
    return false;
}

static const char* moveLabel(const TelemetrySnapshot& snap) {
    if (snap.mode == RobotMode::DOCKING) return "DOCK";
    switch (snap.motionDir) {
        case MotionDir::FORWARD:    return "FWD";
        case MotionDir::BACKWARD:   return "BACK";
        case MotionDir::TURN_LEFT:  return "LEFT";
        case MotionDir::TURN_RIGHT: return "RIGHT";
        default:                    return "STOP";
    }
}

void Telemetry::sendStatus1Hz(const TelemetrySnapshot& snap) {
    const char* stateStr = robotStateWireName(snap.mode, snap.motionDir, snap.isRecovering);
    Serial.printf("MODE:%s | MOVE:%s | x:%.3fm | th:%.2fdeg | psi:%.1fdeg | CHG:%d | GLV:%d\n",
                  stateStr, moveLabel(snap), snap.distanceM, snap.pitchDeg, snap.yawDeg,
                  snap.hardwareChgPin, snap.gloveConnected ? 1 : 0);
}
