#pragma once
#include <Arduino.h>

class IrDocking {
public:
    void begin();
    void update(float& outStepX, float& outStepPsi, bool& outDocked);
    bool isHardwareCharging() const;
    bool irVisible() const;   // IR_L veya IR_R LOW (istasyon gorunuyor)

private:
    bool _irLeft  = false;
    bool _irRight = false;
};
