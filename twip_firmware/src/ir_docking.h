#pragma once
#include <Arduino.h>

class IrDocking {
public:
    void begin();
    void update(float& outStepX, float& outStepPsi, bool& outDocked);
    bool isHardwareCharging() const;
    bool isBeaconDetected() const;
    bool isAnyBeaconDetected() const;

private:
    bool _irLeft  = false;
    bool _irRight = false;
};
