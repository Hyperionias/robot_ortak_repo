#pragma once
#include <Arduino.h>

// 1: Tezgah Kalibrasyon Testi (B14) | 0: Tam 200 Hz LQR Denge Kontrolcusu
#ifndef BENCH_TEST_B14
#define BENCH_TEST_B14 0
#endif

// Ozellik bayraklari
#define ENABLE_FRAME_HMAC    1
#define ENABLE_AUTO_IR_DOCK  1
#define ENABLE_VBAT_ADC      0

namespace Pins {
    // I2C - MPU6050 (Klasik ESP32 standart I2C pinleri)
    constexpr uint8_t I2C_SDA = 21;
    constexpr uint8_t I2C_SCL = 22;

    // Motor Surucu - BTS7960B (Guvenli PWM cikislari)
    constexpr uint8_t MOT_L_RPWM = 25;
    constexpr uint8_t MOT_L_LPWM = 26;
    constexpr uint8_t MOT_R_RPWM = 27;
    constexpr uint8_t MOT_R_LPWM = 14;

    // Enkoderler - 1320 PPR Quadrature (Dahili pull-up destekli)
    constexpr uint8_t ENC_L_A = 18;
    constexpr uint8_t ENC_L_B = 19;
    constexpr uint8_t ENC_R_A = 23;
    constexpr uint8_t ENC_R_B = 4;

    // IR Sarj Istasyonu Sensorleri, Donanim Sarj Durumu ve Batarya ADC1
    constexpr uint8_t IR_DOCK_L = 16;
    constexpr uint8_t IR_DOCK_R = 17;
    constexpr uint8_t CHG_STAT  = 13;
    constexpr uint8_t VBAT_ADC  = 34;
}

namespace Timing {
    constexpr float    TS_SEC             = 0.005f;   // 200 Hz (5 ms)
    constexpr uint32_t TS_US              = 5000;
    constexpr float    MAX_DT_SEC         = 0.015f;   // 3*Ts watchdog limiti
    constexpr uint32_t TELEM_MS           = 1000;     // 1 Hz telemetri
    constexpr uint32_t TELEMETRY_MS       = TELEM_MS; // Uyumlu takma ad
    constexpr uint32_t TELEM_EVENT_MIN_MS = 250;      // Olay tabanli hizli telemetri alt siniri
    constexpr uint32_t GLOVE_TIMEOUT_MS   = 300;      // Eldiven ESP-NOW failsafe suresi
    constexpr uint32_t AUTO_DOCK_DEBOUNCE_MS = 300;   // Otomatik IR dock tetikleme suresi
    constexpr uint32_t UNDOCK_COOLDOWN_MS = 5000;     // Sarjdan cikis sonrasi otomatik dock bekleme
}

namespace RobotParams {
    constexpr float WHEEL_RADIUS    = 0.040f;   // m
    constexpr float TRACK_WIDTH     = 0.220f;   // m
    constexpr float ENCODER_PPR     = 1320.0f;  // 4x quadrature
    constexpr float TICKS_PER_REV   = 1320.0f;
    constexpr float DIST_PER_TICK   = (2.0f * PI * WHEEL_RADIUS) / ENCODER_PPR;

    constexpr float V_BAT           = 12.0f;    // V
    constexpr float V_BAT_NOM       = 12.0f;    // V
    constexpr float VBAT_DIVIDER_RATIO = 4.0f;  // Gerilim bolucu orani (ADC1)
    constexpr float VBAT_MIN_V      = 9.6f;     // %0 batarya esigi
    constexpr float VBAT_MAX_V      = 12.6f;    // %100 batarya esigi

    // Not: esp32dev donanim parametreleri (eski ESP32-C3 code_zip degerlerinden farklidir);
    // nihai fiziksel degerler BENCH_TEST_B14 = 1 tezgah kalibrasyonu ile dogrulanmalidir.
    constexpr float R_MOT           = 2.2f;     // Ohm
    constexpr float KE_MOT          = 0.010f;   // V/(rad/s)
    constexpr float KT_MOT          = 0.010f;   // Nm/A
    constexpr float GEAR_RATIO      = 30.0f;
    constexpr float GEAR_EFF        = 0.85f;
    constexpr float KT_EFF          = KT_MOT * GEAR_RATIO * GEAR_EFF;

    // Olu bolge telafisi (V_COMP / V_COMP_SLOPE <= 2 kurali)
    constexpr float V_COMP          = 0.65f;    // V (B14 testinde kalibre edilecek)
    constexpr float V_COMP_SLOPE    = 0.35f;    // V

    // Guvenlik ve durum limitleri
    constexpr float MAX_TILT_RAD      = 14.0f * DEG_TO_RAD;
    constexpr float UPRIGHT_OK_RAD    = 2.5f  * DEG_TO_RAD;
    constexpr float START_TILT_RAD    = UPRIGHT_OK_RAD; // Uyumlu takma ad
    constexpr float RECOVERING_TILT_RAD = 6.0f * DEG_TO_RAD;
}

namespace LQRGains {
    // Denge Kanali (2-sample / 10 ms gecikme kompanzasyonlu)
    constexpr float KX_D[4] = { -0.3538f, -1.6919f, -0.6628f, -0.1719f };
    constexpr float KU_D[2] = {  0.5129f,  0.5338f };

    // Yaw Kanali
    constexpr float KX_Y[2] = {  0.7206f,  0.2320f };
    constexpr float KU_Y[2] = {  0.4724f,  0.4745f };
}

namespace WifiConfig {
    constexpr const char* AP_SSID     = "Robot_Grup27";
    constexpr const char* AP_PASS     = "grup27robot";
    constexpr uint8_t     AP_CHANNEL  = 1;
    constexpr uint16_t    SERVER_PORT = 8080;
    constexpr const char* HMAC_SECRET = "YTU_CDTP_GRUP27_ROBOT_HMAC_SECRET_KEY_2026";
}
