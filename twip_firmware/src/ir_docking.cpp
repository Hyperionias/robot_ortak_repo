#include "ir_docking.h"
#include "config.h"

void IrDocking::begin() {
    pinMode(Pins::IR_DOCK_L, INPUT);
    pinMode(Pins::IR_DOCK_R, INPUT);
    pinMode(Pins::CHG_STAT,  INPUT_PULLUP);
}

bool IrDocking::isHardwareCharging() const {
    return digitalRead(Pins::CHG_STAT) == LOW;
}

bool IrDocking::isBeaconDetected() const {
    return (digitalRead(Pins::IR_DOCK_L) == LOW) && (digitalRead(Pins::IR_DOCK_R) == LOW);
}

bool IrDocking::isAnyBeaconDetected() const {
    return (digitalRead(Pins::IR_DOCK_L) == LOW) || (digitalRead(Pins::IR_DOCK_R) == LOW);
}

void IrDocking::update(float& outStepX, float& outStepPsi, bool& outDocked) {
    _irLeft  = (digitalRead(Pins::IR_DOCK_L) == LOW);
    _irRight = (digitalRead(Pins::IR_DOCK_R) == LOW);

    outDocked = isHardwareCharging();
    if (outDocked) {
        outStepX = 0.0f;
        outStepPsi = 0.0f;
        return;
    }

    if (_irLeft && _irRight) {
        outStepX   = 0.0004f;
        outStepPsi = 0.0f;
    } else if (_irLeft && !_irRight) {
        outStepX   = 0.0001f;
        outStepPsi = 0.0015f;
    } else if (!_irLeft && _irRight) {
        outStepX   = 0.0001f;
        outStepPsi = -0.0015f;
    } else {
        outStepX   = 0.0f;
        outStepPsi = 0.0020f;
    }
}
