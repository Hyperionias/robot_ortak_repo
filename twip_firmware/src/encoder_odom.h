#pragma once
#include <Arduino.h>

class EncoderOdom {
public:
    void    begin();
    void    reset();
    void    update(float dt);

    float   getX()          const { return _x; }
    float   getPsi()        const { return _psi; }
    float   getXDot()       const { return _xDot; }
    float   getPsiDot()     const { return _psiDot; }
    int32_t getTicksL()     const { return _ticksL; }
    int32_t getTicksR()     const { return _ticksR; }
    int32_t getLeftTicks()  const { return _ticksL; } // Geriye donuk uyumluluk
    int32_t getRightTicks() const { return _ticksR; } // Geriye donuk uyumluluk

private:
    static void IRAM_ATTR isrLeft();
    static void IRAM_ATTR isrRight();

    static volatile int32_t _ticksL;
    static volatile int32_t _ticksR;
    static volatile uint8_t _prevL;
    static volatile uint8_t _prevR;

    int32_t _lastTicksL = 0;
    int32_t _lastTicksR = 0;

    float _x      = 0.0f;
    float _psi    = 0.0f;
    float _xDot   = 0.0f;
    float _psiDot = 0.0f;
};