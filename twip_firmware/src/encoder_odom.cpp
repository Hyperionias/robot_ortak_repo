#include "encoder_odom.h"
#include "config.h"
#include "driver/gpio.h"
#include <math.h>

volatile int32_t EncoderOdom::_ticksL = 0;
volatile int32_t EncoderOdom::_ticksR = 0;
volatile uint8_t EncoderOdom::_prevL  = 0;
volatile uint8_t EncoderOdom::_prevR  = 0;

static constexpr int8_t QEM[16] = {
     0, -1,  1,  0,
     1,  0,  0, -1,
    -1,  0,  0,  1,
     0,  1, -1,  0
};

void IRAM_ATTR EncoderOdom::isrLeft() {
    uint8_t curr = ((uint8_t)gpio_get_level((gpio_num_t)Pins::ENC_L_A) << 1) |
                    (uint8_t)gpio_get_level((gpio_num_t)Pins::ENC_L_B);
    uint8_t idx  = (_prevL << 2) | curr;
    _ticksL += QEM[idx]; // B14 (24.12): sol enkoder ileri donuste negatif sayiyordu -> isaret cevrildi
    _prevL   = curr;
}

void IRAM_ATTR EncoderOdom::isrRight() {
    uint8_t curr = ((uint8_t)gpio_get_level((gpio_num_t)Pins::ENC_R_A) << 1) |
                    (uint8_t)gpio_get_level((gpio_num_t)Pins::ENC_R_B);
    uint8_t idx  = (_prevR << 2) | curr;
    _ticksR += QEM[idx]; // B14: +3 V ileri komutta TickR negatifti -> ters cevirme kaldirildi
    _prevR   = curr;
}

void EncoderOdom::begin() {
    pinMode(Pins::ENC_L_A, INPUT_PULLUP);
    pinMode(Pins::ENC_L_B, INPUT_PULLUP);
    pinMode(Pins::ENC_R_A, INPUT_PULLUP);
    pinMode(Pins::ENC_R_B, INPUT_PULLUP);

    _prevL = ((uint8_t)gpio_get_level((gpio_num_t)Pins::ENC_L_A) << 1) |
              (uint8_t)gpio_get_level((gpio_num_t)Pins::ENC_L_B);
    _prevR = ((uint8_t)gpio_get_level((gpio_num_t)Pins::ENC_R_A) << 1) |
              (uint8_t)gpio_get_level((gpio_num_t)Pins::ENC_R_B);

    attachInterrupt(digitalPinToInterrupt(Pins::ENC_L_A), isrLeft,  CHANGE);
    attachInterrupt(digitalPinToInterrupt(Pins::ENC_L_B), isrLeft,  CHANGE);
    attachInterrupt(digitalPinToInterrupt(Pins::ENC_R_A), isrRight, CHANGE);
    attachInterrupt(digitalPinToInterrupt(Pins::ENC_R_B), isrRight, CHANGE);
    reset();
}

void EncoderOdom::reset() {
    noInterrupts();
    _ticksL = 0;
    _ticksR = 0;
    interrupts();

    _lastTicksL = 0;
    _lastTicksR = 0;
    _x = _psi = _xDot = _psiDot = 0.0f;
}

void EncoderOdom::update(float dt) {
    if (dt <= 0.0f) return;

    int32_t curL, curR;
    noInterrupts();
    curL = _ticksL;
    curR = _ticksR;
    interrupts();

    int32_t dL = curL - _lastTicksL;
    int32_t dR = curR - _lastTicksR;
    _lastTicksL = curL;
    _lastTicksR = curR;

    constexpr float METERS_PER_TICK = (2.0f * (float)M_PI * RobotParams::WHEEL_RADIUS) / RobotParams::ENCODER_PPR;

    float dsL = dL * METERS_PER_TICK;
    float dsR = dR * METERS_PER_TICK;

    float ds   = 0.5f * (dsR + dsL);
    float dPsi = (dsR - dsL) / RobotParams::TRACK_WIDTH;

    _x   += ds;
    _psi += dPsi;

    float rawXDot   = ds / dt;
    float rawPsiDot = dPsi / dt;

    // EMA alpha = 0.50 -> ~5 ms faz gecikmesi
    constexpr float ALPHA_VEL = 0.50f;
    _xDot   = ALPHA_VEL * _xDot   + (1.0f - ALPHA_VEL) * rawXDot;
    _psiDot = ALPHA_VEL * _psiDot + (1.0f - ALPHA_VEL) * rawPsiDot;
}