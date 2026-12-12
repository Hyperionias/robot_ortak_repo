#pragma once
#include <Arduino.h>
#include "types.h"

class Telemetry {
public:
    void begin();
    void pollSerialCommands(RobotMode& mode, float& cmdDeltaX, float& cmdDeltaPsi, float& cmdDur, bool& hasNewMove);
    void sendStatus1Hz(RobotMode mode, const StateVector& st, bool isCharging);
};