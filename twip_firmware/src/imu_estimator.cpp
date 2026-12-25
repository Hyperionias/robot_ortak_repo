#include "imu_estimator.h"
#include "config.h"
#include "soft_i2c.h"
#include <math.h>

static constexpr uint8_t REG_PWR_MGMT_1 = 0x6B;
static constexpr uint8_t REG_CONFIG     = 0x1A;
static constexpr uint8_t REG_GYRO_CFG   = 0x1B;
static constexpr uint8_t REG_ACCEL_CFG  = 0x1C;
static constexpr uint8_t REG_ACCEL_XOUT = 0x3B;

bool ImuEstimator::writeReg(uint8_t reg, uint8_t val) {
    softI2c.beginTransmission(_addr);
    softI2c.write(reg);
    softI2c.write(val);
    return (softI2c.endTransmission() == 0);
}

bool ImuEstimator::readRaw(int16_t& ax, int16_t& ay, int16_t& az,
                           int16_t& gx, int16_t& gy, int16_t& gz) {
    softI2c.beginTransmission(_addr);
    softI2c.write(REG_ACCEL_XOUT);
    if (softI2c.endTransmission(false) != 0) return false;

    uint8_t n = softI2c.requestFrom(_addr, (uint8_t)14);
    if (n != 14) return false;

    uint8_t b[14];
    for (int i = 0; i < 14; i++) {
        b[i] = softI2c.read();
    }

    ax = (int16_t)((b[0]  << 8) | b[1]);
    ay = (int16_t)((b[2]  << 8) | b[3]);
    az = (int16_t)((b[4]  << 8) | b[5]);
    gx = (int16_t)((b[8]  << 8) | b[9]);
    gy = (int16_t)((b[10] << 8) | b[11]);
    gz = (int16_t)((b[12] << 8) | b[13]);
    float g2 = ((float)ax * ax + (float)ay * ay + (float)az * az) / (8192.0f * 8192.0f);
    if (g2 < 0.04f || g2 > 16.0f) return false;   // bozuk okuma
    return true;
}

void ImuEstimator::scanI2C() {
    Serial.println(F("\n--- I2C TARAMA (SDA=GPIO21, SCL=GPIO22) ---"));
    uint8_t found = 0;
    for (uint8_t a = 1; a < 127; a++) {
        softI2c.beginTransmission(a);
        if (softI2c.endTransmission() == 0) {
            Serial.printf("Bulunan cihaz: 0x%02X\n", a);
            found++;
        }
    }
    if (found == 0) {
        Serial.println(F("HICBIR CIHAZ BULUNAMADI! (SDA/SCL pin no veya lehim/kablo kontrol et)"));
    }
    Serial.println(F("-----------------------------------------"));
}

bool ImuEstimator::begin() {
    softI2c.begin(Pins::I2C_SDA, Pins::I2C_SCL);
    softI2c.setClock(100000); // Ilk baglanti guvenligi icin 100 kHz
    softI2c.setTimeOut(5);
    delay(50);

    // Once 0x68, bulunamazsa 0x69 (AD0=HIGH) dene
    _addr = 0x68;
    if (!writeReg(REG_PWR_MGMT_1, 0x00)) {
        _addr = 0x69;
        if (!writeReg(REG_PWR_MGMT_1, 0x00)) {
            _healthy = false;
            return false;
        }
    }
    delay(20);

    writeReg(REG_CONFIG,    0x02);
    writeReg(REG_GYRO_CFG,  0x08);
    writeReg(REG_ACCEL_CFG, 0x08);

    _failCount = 0;
    _healthy = true;
    return true;
}

void ImuEstimator::calibrateGyro(uint16_t samples) {
    float sumGy = 0.0f;
    float sumAx = 0.0f, sumAz = 0.0f;
    uint16_t valid = 0;

    for (uint16_t i = 0; i < samples; i++) {
        int16_t ax, ay, az, gx, gy, gz;
        if (readRaw(ax, ay, az, gx, gy, gz)) {
            sumGy += (float)gy;
            sumAx += (float)ax;
            sumAz += (float)az;
            valid++;
        }
        delay(3);
    }

    if (valid > 0) {
        _gyroBiasY = (sumGy / valid) / 65.5f * DEG_TO_RAD;
        _theta = -atan2f(sumAx / valid, sumAz / valid);
    }
    _thetaDot = 0.0f;
}

void ImuEstimator::recoverBus() {
    // SDA'yi birakmayan slave'i serbest birak: 9 SCL darbesi + STOP, sonra Wire'i yeniden baslat
    softI2c.end();
    pinMode(Pins::I2C_SDA, INPUT_PULLUP);
    pinMode(Pins::I2C_SCL, OUTPUT);
    for (int i = 0; i < 9; i++) {
        digitalWrite(Pins::I2C_SCL, LOW);  delayMicroseconds(5);
        digitalWrite(Pins::I2C_SCL, HIGH); delayMicroseconds(5);
    }
    pinMode(Pins::I2C_SDA, OUTPUT);
    digitalWrite(Pins::I2C_SDA, LOW);  delayMicroseconds(5);
    digitalWrite(Pins::I2C_SCL, HIGH); delayMicroseconds(5);
    digitalWrite(Pins::I2C_SDA, HIGH); delayMicroseconds(5);
    pinMode(Pins::I2C_SDA, INPUT_PULLUP);
    softI2c.begin(Pins::I2C_SDA, Pins::I2C_SCL);
    softI2c.setClock(100000);
    softI2c.setTimeOut(5);
}

void ImuEstimator::update(float dt) {
    int16_t ax, ay, az, gx, gy, gz;
    if (!readRaw(ax, ay, az, gx, gy, gz)) {
        // Tek seferlik I2C hatasinda FAULT'a dusme: son hizla ilerle, 3. hatada hatti kurtar,
        // 10 ardisik hata (~50 ms) olursa IMU saglik bayragini dusur.
        if (_failCount < 255) _failCount++;
        _theta += _thetaDot * dt;
        if (_failCount == 3) {
            recoverBus();
            writeReg(REG_PWR_MGMT_1, 0x00);
            writeReg(REG_CONFIG,    0x02);
            writeReg(REG_GYRO_CFG,  0x08);
            writeReg(REG_ACCEL_CFG, 0x08);
        }
        if (_failCount >= 10) _healthy = false;
        return;
    }
    _failCount = 0;

    float accelAngle = -atan2f((float)ax, (float)az);
    float gyroRate   = -(((float)gy / 65.5f) * DEG_TO_RAD - _gyroBiasY);

    constexpr float TAU = 0.33f;
    float alpha = TAU / (TAU + dt);

    _thetaDot = gyroRate;
    _theta    = alpha * (_theta + _thetaDot * dt) + (1.0f - alpha) * accelAngle;
    _healthy  = true;
}
