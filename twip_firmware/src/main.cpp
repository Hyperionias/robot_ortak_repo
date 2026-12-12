#include <Arduino.h>
#include "config.h"
#include "types.h"
#include "imu_estimator.h"
#include "encoder_odom.h"
#include "motor_driver.h"
#include "lqr_controller.h"
#include "ir_docking.h"
#include "telemetry.h"

ImuEstimator  imu;
EncoderOdom   odom;
MotorDriver   motors;
LqrController lqr;
IrDocking     docking;
Telemetry     telem;

#if BENCH_TEST_B14
uint8_t  benchMode      = 0;
uint32_t benchCmdStart  = 0;
float    sweepV         = 0.0f;
uint32_t lastSweepMs    = 0;
uint32_t lastBenchLoop  = 0;

void printBenchHelp() {
    Serial.println(F("\n=== B14 TEZGAH KALIBRASYON MENUSU ==="));
    Serial.println(F("0 : Motorlari DURDUR"));
    Serial.println(F("1 : V_dead Taramasi (0V -> 2.5V kademeli artis)"));
    Serial.println(F("2 : Sol Motor +3.0V (3 sn sonra otomatik durur)"));
    Serial.println(F("3 : Sag Motor +3.0V (3 sn sonra otomatik durur)"));
    Serial.println(F("R : Enkoder ve IMU acisini sifirla"));
}

void setup() {
    telem.begin();
    delay(1500);
    motors.begin();
    odom.begin();
    docking.begin();

    if (!imu.begin()) {
        Serial.println(F("UYARI: MPU6050 henuz bagli degil (I2C 0x68 yok)."));
    } else {
        imu.calibrateGyro(300);
        Serial.println(F("MPU6050 hazir."));
    }
    printBenchHelp();
    lastBenchLoop = micros();
}

void loop() {
    uint32_t nowUs = micros();
    if ((nowUs - lastBenchLoop) < Timing::TS_US) return;
    float dt = (nowUs - lastBenchLoop) * 1e-6f;
    lastBenchLoop = nowUs;

    if (imu.isHealthy()) {
        imu.update(dt);
    }
    odom.update(dt);

    if (Serial.available()) {
        char c = (char)Serial.read();
        if (c == '0') { benchMode = 0; motors.stopAll(); Serial.println(F("[B14] DURDU")); }
        else if (c == '1') { benchMode = 1; sweepV = 0.0f; lastSweepMs = millis(); Serial.println(F("[B14] V_dead taramasi basladi...")); }
        else if (c == '2') { benchMode = 2; benchCmdStart = millis(); motors.setDirectVoltage(3.0f, 0.0f); Serial.println(F("[B14] Sol +3.0V (3 sn)")); }
        else if (c == '3') { benchMode = 3; benchCmdStart = millis(); motors.setDirectVoltage(0.0f, 3.0f); Serial.println(F("[B14] Sag +3.0V (3 sn)")); }
        else if (c == 'r' || c == 'R') { odom.reset(); if (imu.isHealthy()) imu.calibrateGyro(200); Serial.println(F("[B14] Sifirlandi")); }
        else if (c == 's' || c == 'S') { imu.scanI2C(); if (imu.begin()) { imu.calibrateGyro(200); Serial.printf("MPU baglandi! Adres: 0x%02X\n", imu.getAddr()); } } else if (c == 's' || c == 'S') { imu.scanI2C(); if (imu.begin()) { imu.calibrateGyro(200); Serial.printf("MPU baglandi! Adres: 0x%02X\n", imu.getAddr()); } } else if (c == 'h' || c == 'H') { printBenchHelp(); }
    }

    if ((benchMode == 2 || benchMode == 3) && (millis() - benchCmdStart > 3000)) {
        benchMode = 0;
        motors.stopAll();
        Serial.println(F("[B14] 3 sn doldu -> Motorlar durduruldu."));
    }

    if (benchMode == 1 && (millis() - lastSweepMs >= 250)) {
        lastSweepMs = millis();
        sweepV += 0.05f;
        if (sweepV > 2.5f) {
            sweepV = 0.0f;
            benchMode = 0;
            motors.stopAll();
            Serial.println(F("[B14] Tarama bitti."));
        } else {
            motors.setDirectVoltage(sweepV, sweepV);
        }
    }

    static uint32_t lastPrintMs = 0;
    if (millis() - lastPrintMs >= 200) {
        lastPrintMs = millis();
        Serial.printf("B14 | V:%.2fV | TickL:%ld TickR:%ld | x_enc:%.3fm | th:%.2fdeg | IR_L:%d IR_R:%d\n",
                      (benchMode == 1 ? sweepV : (benchMode == 2 || benchMode == 3 ? 3.0f : 0.0f)),
                      (long)odom.getTicksL(), (long)odom.getTicksR(),
                      odom.getX(), imu.getTheta() * RAD_TO_DEG,
                      digitalRead(Pins::IR_DOCK_L), digitalRead(Pins::IR_DOCK_R));
    }
}

#else
RobotMode   robotMode       = RobotMode::IDLE;
StateVector state           = {};
ControlCmd  lastCmd         = {};

uint32_t lastLoopUs         = 0;
uint32_t lastTelemMs        = 0;
uint16_t uprightHoldCounter = 0;

void setup() {
    telem.begin();
    delay(1000);

    motors.begin();
    odom.begin();
    docking.begin();

    if (!imu.begin()) {
        robotMode = RobotMode::FAULT;
        Serial.println(F("HATA: MPU6050 baglantisi yok!"));
        return;
    }

    imu.calibrateGyro(400);
    odom.reset();
    lqr.reset();

    lastLoopUs  = micros();
    lastTelemMs = millis();
}

void loop() {
    uint32_t nowUs = micros();
    if ((nowUs - lastLoopUs) < Timing::TS_US) {
        return;
    }
    float dt = (nowUs - lastLoopUs) * 1e-6f;
    lastLoopUs = nowUs;

    if (dt > Timing::MAX_DT_SEC) {
        motors.stopAll();
        robotMode = RobotMode::FAULT;
        Serial.printf("FAULT: Dongu gecikmesi asildi (dt=%.1f ms)\n", dt * 1000.0f);
        return;
    }

    imu.update(dt);
    odom.update(dt);

    state.theta     = imu.getTheta();
    state.theta_dot = imu.getThetaDot();
    state.x         = odom.getX()    + RobotParams::WHEEL_RADIUS * state.theta;
    state.x_dot     = odom.getXDot() + RobotParams::WHEEL_RADIUS * state.theta_dot;
    state.psi       = odom.getPsi();
    state.psi_dot   = odom.getPsiDot();

    if (Serial.available()) {
        char peekC = (char)Serial.peek();
        if ((peekC == 'r' || peekC == 'R') && robotMode == RobotMode::FAULT) {
            Serial.read();
            if (imu.isHealthy()) {
                odom.reset();
                lqr.reset();
                uprightHoldCounter = 0;
                robotMode = RobotMode::IDLE;
                Serial.println(F("RESET: FAULT -> IDLE"));
            }
        }
    }

    RobotMode prevMode = robotMode;
    float dX = 0.0f, dPsi = 0.0f, dur = 2.5f;
    bool  newMove = false;
    telem.pollSerialCommands(robotMode, dX, dPsi, dur, newMove);

    // 'x' komutu ile IDLE'a gecildiyse motorlari aninda kes ve sayaci sifirla
    if (prevMode != RobotMode::IDLE && robotMode == RobotMode::IDLE) {
        motors.stopAll();
        lqr.reset();
        uprightHoldCounter = 0;
    }

    if (newMove && robotMode == RobotMode::BALANCE) {
        lqr.startMove(dX, dPsi, dur);
    }

    bool isChg = docking.isHardwareCharging();

    if (!imu.isHealthy()) {
        motors.stopAll();
        robotMode = RobotMode::FAULT;
    }

    switch (robotMode) {
        case RobotMode::IDLE:
            motors.stopAll();
            if (fabsf(state.theta) < RobotParams::START_TILT_RAD) {
                uprightHoldCounter++;
                if (uprightHoldCounter >= 100) {
                    odom.reset();
                    lqr.reset();
                    uprightHoldCounter = 0;
                    robotMode = RobotMode::BALANCE;
                    Serial.println(F("BALANCE AKTIF!"));
                }
            } else {
                uprightHoldCounter = 0;
            }
            break;

        case RobotMode::BALANCE:
            if (fabsf(state.theta) > RobotParams::MAX_TILT_RAD) {
                motors.stopAll();
                robotMode = RobotMode::FAULT;
                Serial.println(F("FAULT: Maksimum egim asildi!"));
                break;
            }
            lqr.updateTrajectory(dt);
            {
                float T_sum = 0.0f, T_diff = 0.0f;
                lqr.computeControl(state, T_sum, T_diff);
                motors.applyTorque(T_sum, T_diff, state, lastCmd);
            }
            break;

        case RobotMode::DOCKING:
            if (fabsf(state.theta) > RobotParams::MAX_TILT_RAD) {
                motors.stopAll();
                robotMode = RobotMode::FAULT;
                break;
            }
            {
                float stepX = 0.0f, stepPsi = 0.0f;
                bool  docked = false;
                docking.update(stepX, stepPsi, docked);
                if (docked) {
                    motors.stopAll();
                    robotMode = RobotMode::CHARGING;
                    break;
                }
                lqr.startMove(stepX, stepPsi, 0.5f);
                lqr.updateTrajectory(dt);
                float T_sum = 0.0f, T_diff = 0.0f;
                lqr.computeControl(state, T_sum, T_diff);
                motors.applyTorque(T_sum, T_diff, state, lastCmd);
            }
            break;

        case RobotMode::CHARGING:
            motors.stopAll();
            if (!isChg) {
                uprightHoldCounter = 0;
                robotMode = RobotMode::IDLE;
            }
            break;

        case RobotMode::FAULT:
            motors.stopAll();
            break;
    }

    if ((millis() - lastTelemMs) >= Timing::TELEMETRY_MS) {
        lastTelemMs = millis();
        telem.sendStatus1Hz(robotMode, state, isChg);
    }
}
#endif
