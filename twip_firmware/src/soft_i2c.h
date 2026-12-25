#pragma once
#include <Arduino.h>
#include "driver/gpio.h"

// Yazilimsal I2C: donanim surucusunun 1 s kilitlenmesi burada olusamaz, her bekleme sinirlidir.
class SoftI2c {
public:
    void begin(int sda, int scl) {
        _sda = (gpio_num_t)sda; _scl = (gpio_num_t)scl;
        gpio_config_t c = {};
        c.pin_bit_mask = (1ULL << sda) | (1ULL << scl);
        c.mode = GPIO_MODE_INPUT_OUTPUT_OD;
        c.pull_up_en = GPIO_PULLUP_ENABLE;
        gpio_set_level(_sda, 1); gpio_set_level(_scl, 1);
        gpio_config(&c);
    }
    void end() {}
    void setClock(uint32_t) {}
    void setTimeOut(uint16_t) {}
    void beginTransmission(uint8_t a) { _addr = a; _n = 0; }
    void write(uint8_t v) { if (_n < sizeof(_tx)) _tx[_n++] = v; }
    uint8_t endTransmission(bool sendStop = true) {
        _err = false;
        bool ok = start() && put(_addr << 1);
        for (uint8_t i = 0; ok && i < _n; i++) ok = put(_tx[i]);
        if (sendStop || !ok) stop();
        return ok ? 0 : 2;
    }
    uint8_t requestFrom(uint8_t a, uint8_t n) {
        _err = false; _len = 0; _pos = 0;
        if (n > sizeof(_rx)) return 0;
        bool ok = start() && put((a << 1) | 1);
        for (uint8_t i = 0; ok && i < n; i++) { _rx[i] = get(i + 1 < n); ok = !_err; }
        stop();
        if (!ok) return 0;
        _len = n;
        return n;
    }
    int read() { return _pos < _len ? _rx[_pos++] : -1; }

private:
    gpio_num_t _sda, _scl;
    uint8_t _addr = 0, _n = 0, _len = 0, _pos = 0, _tx[8], _rx[16];
    bool _err = false;

    void w() { delayMicroseconds(2); }
    void sda(int v) { gpio_set_level(_sda, v); }
    void low() { gpio_set_level(_scl, 0); w(); }
    void high() {
        gpio_set_level(_scl, 1);
        for (int i = 0; !gpio_get_level(_scl); i++) {
            if (i >= 50) { _err = true; return; }
            delayMicroseconds(2);
        }
        w();
    }
    bool start() {
        sda(1); w(); high();
        if (_err || !gpio_get_level(_sda)) return false;
        sda(0); w(); low();
        return true;
    }
    void stop() { gpio_set_level(_scl, 0); sda(0); w(); high(); sda(1); w(); }
    bool put(uint8_t v) {
        for (int i = 7; i >= 0; i--) { sda((v >> i) & 1); w(); high(); if (_err) return false; low(); }
        sda(1); w(); high();
        bool ack = !_err && !gpio_get_level(_sda);
        low();
        return ack;
    }
    uint8_t get(bool ack) {
        uint8_t v = 0;
        sda(1);
        for (int i = 0; i < 8; i++) { w(); high(); if (_err) return 0; v = (v << 1) | gpio_get_level(_sda); low(); }
        sda(ack ? 0 : 1); w(); high(); low(); sda(1);
        return v;
    }
};
static SoftI2c softI2c;