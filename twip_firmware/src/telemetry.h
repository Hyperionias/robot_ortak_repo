#pragma once
#include <Arduino.h>
#include "types.h"

class Telemetry {
public:
    void begin();
    bool pollSerialCommands(RobotCommand& outCmd);
    void sendStatus1Hz(const TelemetrySnapshot& snap);

private:
    char   _lineBuf[64] = {};
    size_t _lineLen     = 0;
};
