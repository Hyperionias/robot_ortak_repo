#pragma once
#include <Arduino.h>

class ImuEstimator {
public:
    bool    begin();
    void    calibrateGyro(uint16_t samples = 400);
    void    update(float dt);
    void    scanI2C();
    void    recoverBus();   // I2C hatti kurtarma (SCL darbeleri + Wire yeniden baslat)

    float   getTheta()    const { return _theta; }
    float   getThetaDot() const { return _thetaDot; }
    float   getPsiDot()   const { return 0.0f; }
    bool    isHealthy()   const { return _healthy; }
    uint8_t getAddr()     const { return _addr; }

private:
    bool writeReg(uint8_t reg, uint8_t val);
    bool readRaw(int16_t& ax, int16_t& ay, int16_t& az,
                 int16_t& gx, int16_t& gy, int16_t& gz);

    uint8_t _addr      = 0x68;
    float   _theta     = 0.0f;
    float   _thetaDot  = 0.0f;
    float   _gyroBiasY = 0.0f;
    bool    _healthy   = false;
    uint8_t _failCount = 0;     // ardisik okuma hatasi sayisi
};