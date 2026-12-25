#include <Arduino.h>
#include <math.h>
#include <string.h>
#include "config.h"
#include "types.h"
#include "imu_estimator.h"
#include "encoder_odom.h"
#include "motor_driver.h"
#include "lqr_controller.h"
#include "ir_docking.h"
#include "telemetry.h"
#include "wifi_link.h"
#include <esp_timer.h>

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
    } else {
        static uint32_t lastImuRetryMs = 0;
        if (millis() - lastImuRetryMs > 500) {   // IMU koptuysa 0.5 s'de bir hatti kurtar ve dene
            lastImuRetryMs = millis();
            imu.recoverBus();
            imu.update(dt);
        }
    }
    odom.update(dt);

    if (Serial.available()) {
        char c = (char)Serial.read();
        if (c == '0') { benchMode = 0; motors.stopAll(); Serial.println(F("[B14] DURDU")); }
        else if (c == '1') { benchMode = 1; sweepV = 0.0f; lastSweepMs = millis(); Serial.println(F("[B14] V_dead taramasi basladi...")); }
        else if (c == '2') { benchMode = 2; benchCmdStart = millis(); motors.setDirectVoltage(3.0f, 0.0f); Serial.println(F("[B14] Sol +3.0V (3 sn)")); }
        else if (c == '3') { benchMode = 3; benchCmdStart = millis(); motors.setDirectVoltage(0.0f, 3.0f); Serial.println(F("[B14] Sag +3.0V (3 sn)")); }
        else if (c == 'r' || c == 'R') { odom.reset(); if (imu.isHealthy()) imu.calibrateGyro(200); Serial.println(F("[B14] Sifirlandi")); }
        else if (c == 's' || c == 'S') { imu.scanI2C(); if (imu.begin()) { imu.calibrateGyro(200); Serial.printf("MPU baglandi! Adres: 0x%02X\n", imu.getAddr()); } }
        else if (c == 'h' || c == 'H') { printBenchHelp(); }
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

WifiLink    wifi;
RobotMode   robotMode          = RobotMode::IDLE;
StateVector state              = {};
ControlCmd  lastCmd            = {};

uint32_t    lastLoopUs         = 0;
uint32_t    lastTelemMs        = 0;
uint32_t    lastUrgentTelemMs  = 0;
uint16_t    uprightHoldCounter = 0;

bool        isRecovering       = false;

// Otomatik docking durumu
uint16_t    balanceTicks       = 0;
uint16_t    irSeenTicks        = 0;
uint16_t    irLostTicks        = 0;
bool        autoDockArmed      = true;

// Dongu 30 ms'den uzun takilirsa motorlari bagimsiz zamanlayici keser
volatile uint32_t g_loopUs = 0;
volatile uint32_t g_imuUs  = 0;
static void motorGuard(void*) {
    uint32_t last = g_loopUs;
    if (last != 0 && (uint32_t)(micros() - last) > 30000) motors.stopAll();
}

// CHG sinyali (yazilim yalniz okur; 50 ms kararlilik ister)
bool        chgStable          = false;
uint8_t     chgDiffTicks       = 0;

char        lastCmdLabel[24]   = "";
uint32_t    cmdIssuedMs        = 0;
int32_t     cmdLatencyMs       = -1;
bool        cmdLatencyPending  = false;
CmdType     pendingLatencyType = CmdType::NONE;

RobotMode   prevReportedMode   = RobotMode::IDLE;
MotionDir   prevReportedDir    = MotionDir::NONE;
bool        prevReportedChg    = false;
bool        prevReportedRec    = false;

static const char* cmdTypeLabel(CmdType t) {
    switch (t) {
        case CmdType::FORWARD:        return "CMD_FORWARD";
        case CmdType::BACKWARD:       return "CMD_BACKWARD";
        case CmdType::LEFT:           return "CMD_LEFT";
        case CmdType::RIGHT:          return "CMD_RIGHT";
        case CmdType::STOP:           return "CMD_STOP";
        case CmdType::START_AUTODOCK: return "CMD_START_AUTODOCK";
        case CmdType::RESET:          return "CMD_RESET";
        case CmdType::EMERGENCY_STOP: return "CMD_EMERGENCY_STOP";
        default:                      return "";
    }
}

static void readBattery(float& outVbat, int& outPct) {
#if ENABLE_VBAT_ADC
    int raw = analogRead(Pins::VBAT_ADC);
    float v = ((float)raw / 4095.0f) * 3.3f * RobotParams::VBAT_DIVIDER_RATIO;
    outVbat = constrain(v, 0.0f, 24.0f);
    float norm = (outVbat - RobotParams::VBAT_MIN_V) /
                 (RobotParams::VBAT_MAX_V - RobotParams::VBAT_MIN_V);
    outPct = (int)roundf(constrain(norm, 0.0f, 1.0f) * 100.0f);
#else
    outVbat = RobotParams::V_BAT_NOM;
    outPct = 0;
#endif
}

static void resetAutoDockCounters() {
    balanceTicks = 0;
    irSeenTicks  = 0;
    irLostTicks  = 0;
}

static void enterBalance() {
    odom.reset();
    lqr.reset();
    state.x   = RobotParams::WHEEL_RADIUS * state.theta;   // sifirlanan odometriyle ayni an
    state.psi = 0.0f;
    uprightHoldCounter = 0;
    isRecovering = false;
    resetAutoDockCounters();
    robotMode = RobotMode::BALANCE;
}

static bool executeCommand(const RobotCommand& cmd) {
    bool accepted = false;
    switch (cmd.type) {
        case CmdType::FORWARD:
        case CmdType::BACKWARD: {
            if (robotMode != RobotMode::BALANCE) break;
            float dist = (cmd.targetDistanceM > 0.05f)
                             ? constrain(cmd.targetDistanceM, 0.10f, 2.00f)
                             : 0.50f;
            float signedDist = (cmd.type == CmdType::FORWARD) ? dist : -dist;
            float speed = (cmd.speedLimitMps > 0.05f)
                              ? constrain(cmd.speedLimitMps, 0.10f, 0.80f)
                              : 0.20f;   // 0.5 m -> 2.5 s
            float dur = (cmd.durationSec > 0.20f)
                            ? cmd.durationSec
                            : max(1.0f, dist / speed);
            lqr.startMove(signedDist, 0.0f, dur);
            accepted = true;
            break;
        }
        case CmdType::LEFT:
        case CmdType::RIGHT: {
            if (robotMode != RobotMode::BALANCE) break;
            float deg = (cmd.targetAngleDeg > 1.0f)
                            ? constrain(cmd.targetAngleDeg, 10.0f, 360.0f)
                            : 90.0f;
            float signedRad = ((cmd.type == CmdType::LEFT) ? deg : -deg) * DEG_TO_RAD;
            float dur = (cmd.durationSec > 0.20f)
                            ? cmd.durationSec
                            : max(1.0f, deg / 60.0f);
            lqr.startMove(0.0f, signedRad, dur);
            accepted = true;
            break;
        }
        case CmdType::STOP: {
            // Eldiven baglantisinin kopmasi otonom yanasmayi iptal etmez (sartname 4.3)
            if (robotMode == RobotMode::DOCKING && cmd.isFailsafe) break;
            if (robotMode == RobotMode::BALANCE || robotMode == RobotMode::DOCKING) {
                // Yanasma sirasindaki DUR bir iptaldir: IR kaybolana kadar yeniden baslamaz.
                // BALANCE'taki DUR yalniz 2 s oturma suresini bastan baslatir.
                if (robotMode == RobotMode::DOCKING) autoDockArmed = false;
                resetAutoDockCounters();
                lqr.stopMove();
                robotMode = RobotMode::BALANCE;
                accepted = true;
            }
            break;
        }
        case CmdType::START_AUTODOCK: {
            if (robotMode == RobotMode::BALANCE) {
                lqr.stopMove();
                robotMode = RobotMode::DOCKING;
                accepted = true;
            }
            break;
        }
        case CmdType::RESET: {
            if (robotMode == RobotMode::FAULT ||
                robotMode == RobotMode::EMERGENCY_STOP ||
                robotMode == RobotMode::IDLE) {
                if (!imu.isHealthy()) {
                    if (imu.begin()) {
                        imu.calibrateGyro(200);
                    }
                }
                if (imu.isHealthy()) {
                    odom.reset();
                    lqr.reset();
                    uprightHoldCounter = 0;
                    isRecovering = false;
                    robotMode = RobotMode::IDLE;
                    accepted = true;
                }
                lastLoopUs = micros();   // IMU kalibrasyonu donguyu bekletir; MAX_DT hatasi uretmesin
            }
            break;
        }
        case CmdType::CATCH: {
            if (robotMode == RobotMode::IDLE && imu.isHealthy() &&
                fabsf(state.theta) < RobotParams::CATCH_TILT_RAD) {
                enterBalance();
                accepted = true;
                Serial.println(F("YAKALA -> BALANCE AKTIF!"));
            } else {
                Serial.println(F("UYARI: YAKALA reddedildi (mod, egim siniri veya IMU)."));
            }
            break;
        }
        case CmdType::EMERGENCY_STOP: {
            motors.stopAll();
            lqr.reset();
            uprightHoldCounter = 0;
            isRecovering = false;
            robotMode = RobotMode::EMERGENCY_STOP;
            accepted = true;
            break;
        }
        default:
            break;
    }

    if (accepted && cmd.type != CmdType::CATCH) {
        const char* lbl = cmdTypeLabel(cmd.type);
        strncpy(lastCmdLabel, lbl, sizeof(lastCmdLabel) - 1);
        lastCmdLabel[sizeof(lastCmdLabel) - 1] = '\0';
        cmdIssuedMs = (cmd.receivedMs > 0) ? cmd.receivedMs : millis();
        cmdLatencyMs = -1;
        cmdLatencyPending = (cmd.type == CmdType::FORWARD ||
                             cmd.type == CmdType::BACKWARD ||
                             cmd.type == CmdType::LEFT ||
                             cmd.type == CmdType::RIGHT ||
                             cmd.type == CmdType::STOP);
        pendingLatencyType = cmd.type;
    }

    if (cmd.source == CmdSource::WIFI_APP && cmd.commandId[0] != '\0') {
        wifi.sendCommandReply(cmd.commandId, accepted);
    }
    return accepted;
}

void setup() {
    telem.begin();
    delay(500);

    motors.begin();
    odom.begin();
    docking.begin();
    wifi.begin();

    if (!imu.begin()) {
        robotMode = RobotMode::FAULT;
        Serial.println(F("HATA: MPU6050 baglantisi yok!"));
    } else {
        imu.calibrateGyro(400);
        odom.reset();
        lqr.reset();
    }

    lastLoopUs        = micros();
    lastTelemMs       = millis();
    lastUrgentTelemMs = millis();
    esp_timer_create_args_t ga = {};
    ga.callback = motorGuard;
    ga.name     = "guard";
    esp_timer_handle_t gh = nullptr;
    if (esp_timer_create(&ga, &gh) == ESP_OK) esp_timer_start_periodic(gh, 10000);
}

void loop() {
    uint32_t nowUs = micros();
    if ((nowUs - lastLoopUs) < Timing::TS_US) {
        return;
    }
    float dt = (nowUs - lastLoopUs) * 1e-6f;
    lastLoopUs = nowUs;
    g_loopUs = nowUs;
    uint32_t nowMs = millis();

    {
        static uint8_t  overrunCount = 0;
        static uint16_t okTicks      = 0;
        if (dt > Timing::MAX_DT_SEC) {
            overrunCount++;
            okTicks = 0;
            if (dt > 0.050f || overrunCount >= 3) {
                motors.stopAll();
                robotMode = RobotMode::FAULT;
                Serial.printf("FAULT: dongu suresi asildi | dongu:%.0f ms imu:%.0f ms\n", dt * 1000.0f, g_imuUs / 1000.0f);
            }
        } else if (overrunCount > 0 && ++okTicks >= 200) {
            overrunCount = 0;
            okTicks = 0;
        }
    }

    if (imu.isHealthy()) {
        imu.update(dt);
    }
    odom.update(dt);

    g_imuUs = micros() - nowUs;
    state.theta     = imu.getTheta() - RobotParams::THETA_TRIM_RAD;
    state.theta_dot = imu.getThetaDot();
    state.x         = odom.getX()    + RobotParams::WHEEL_RADIUS * state.theta;
    state.x_dot     = odom.getXDot() + RobotParams::WHEEL_RADIUS * state.theta_dot;
    state.psi       = odom.getPsi();
    state.psi_dot   = odom.getPsiDot();

    // Non-blocking komut alimi (USB Serial + Wi-Fi TCP/WS + ESP-NOW Eldiven)
    RobotCommand cmd = {};
    while (telem.pollSerialCommands(cmd)) {
        executeCommand(cmd);
    }
    while (wifi.popCommand(cmd)) {
        executeCommand(cmd);
    }

    if (docking.isHardwareCharging() != chgStable) {
        if (++chgDiffTicks >= Timing::CHG_DEBOUNCE_TICKS) {
            chgStable = !chgStable;
            chgDiffTicks = 0;
        }
    } else {
        chgDiffTicks = 0;
    }
    const bool isChg = chgStable;

    if (!imu.isHealthy() && robotMode != RobotMode::EMERGENCY_STOP) {
        motors.stopAll();
        robotMode = RobotMode::FAULT;
    }

    switch (robotMode) {
        case RobotMode::IDLE:
            motors.stopAll();
            isRecovering = false;
            if (isChg) {   // istasyona elle geri konan robot dengeye gecmeden sarjda kalir
                uprightHoldCounter = 0;
                robotMode = RobotMode::CHARGING;
                break;
            }
            if (imu.isHealthy() && fabsf(state.theta) < RobotParams::UPRIGHT_OK_RAD) {
                uprightHoldCounter++;
                if (uprightHoldCounter >= 100) {
                    enterBalance();
                    Serial.println(F("BALANCE AKTIF!"));
                }
            } else {
                uprightHoldCounter = 0;
            }
            break;

        case RobotMode::BALANCE:
            if (fabsf(state.theta) > RobotParams::MAX_TILT_RAD) {
                motors.stopAll();
                isRecovering = false;
                robotMode = RobotMode::FAULT;
                Serial.println(F("FAULT: Maksimum egim asildi!"));
                break;
            }
            if (fabsf(state.theta) >= RobotParams::RECOVERING_TILT_RAD) {
                isRecovering = true;
            } else if (fabsf(state.theta) <= RobotParams::UPRIGHT_OK_RAD) {
                isRecovering = false;
            }

            if (isChg) {
                motors.stopAll();
                lqr.reset();
                robotMode = RobotMode::CHARGING;
                break;
            }

#if ENABLE_AUTO_IR_DOCK
            // Hareketsiz + 2 s oturmus + IR 100 ms gorunuyor -> DOCKING
            if (balanceTicks < 65535) balanceTicks++;
            if (docking.irVisible()) {
                if (irSeenTicks < 65535) irSeenTicks++;
                irLostTicks = 0;
            } else {
                irSeenTicks = 0;
                if (irLostTicks < 65535) irLostTicks++;
                if (irLostTicks >= RobotParams::AUTO_DOCK_REARM_TICKS) autoDockArmed = true;
            }
            if (autoDockArmed && !lqr.isTrajectoryActive() &&
                balanceTicks >= RobotParams::AUTO_DOCK_SETTLE_TICKS &&
                irSeenTicks >= RobotParams::AUTO_DOCK_IR_TICKS &&
                fabsf(state.theta) < RobotParams::AUTO_DOCK_MAX_TILT_RAD) {
                lqr.stopMove();
                robotMode = RobotMode::DOCKING;
                Serial.println(F("AUTO: IR goruldu -> DOCKING"));
                break;
            }
#endif

            lqr.updateTrajectory(dt);
            {
                float T_sum = 0.0f, T_diff = 0.0f;
                lqr.computeControl(state, T_sum, T_diff);
                motors.applyTorque(T_sum, T_diff, state, lastCmd);
                lqr.setLastApplied(lastCmd.T_sum, lastCmd.T_diff);   // anti-windup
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
                (void)docked;
                if (isChg) {   // kararli CHG; ham sinyalde update() zaten adim atmaz
                    motors.stopAll();
                    lqr.reset();
                    robotMode = RobotMode::CHARGING;
                    break;
                }
                lqr.nudgeRef(stepX, stepPsi);
                float T_sum = 0.0f, T_diff = 0.0f;
                lqr.computeControl(state, T_sum, T_diff);
                motors.applyTorque(T_sum, T_diff, state, lastCmd);
                lqr.setLastApplied(lastCmd.T_sum, lastCmd.T_diff);   // anti-windup
            }
            break;

        case RobotMode::CHARGING:
            motors.stopAll();
            isRecovering = false;
            if (!isChg) {
                autoDockArmed = false;   // cekilince hemen yanasma; IR 1 s kaybolunca etkinlesir
                uprightHoldCounter = 0;
                robotMode = RobotMode::IDLE;
            }
            break;

        case RobotMode::FAULT:
        case RobotMode::EMERGENCY_STOP:
            motors.stopAll();
            isRecovering = false;
            break;
    }

    if (cmdLatencyPending) {
        bool reacted = false;
        if (pendingLatencyType == CmdType::STOP) {
            reacted = (fabsf(state.x_dot) < 0.03f && fabsf(state.psi_dot) < 0.15f);
        } else {
            reacted = (fabsf(state.x_dot) > 0.03f || fabsf(state.psi_dot) > 0.15f);
        }
        if (reacted) {
            cmdLatencyMs = (int32_t)(nowMs - cmdIssuedMs);
            cmdLatencyPending = false;
        }
    }

    MotionDir curDir = lqr.getActiveMotionDir();
    bool stateChanged = (robotMode != prevReportedMode) ||
                        (curDir != prevReportedDir) ||
                        (isChg != prevReportedChg) ||
                        (isRecovering != prevReportedRec);

    bool periodicDue = (nowMs - lastTelemMs) >= Timing::TELEM_MS;
    bool urgentDue   = stateChanged && ((nowMs - lastUrgentTelemMs) >= Timing::TELEM_EVENT_MIN_MS);

    if (periodicDue || urgentDue) {
        TelemetrySnapshot snap = {};
        snap.mode             = robotMode;
        snap.motionDir        = curDir;
        snap.isRecovering     = isRecovering;
        snap.pitchDeg         = state.theta * RAD_TO_DEG;
        snap.rollDeg          = 0.0f;
        snap.yawDeg           = state.psi * RAD_TO_DEG;
        snap.distanceM        = state.x;
        readBattery(snap.batteryVoltageV, snap.batteryPct);
        snap.isCharging       = isChg;
        snap.hardwareChgPin   = isChg ? 1 : 0;
        strncpy(snap.lastCommand, lastCmdLabel, sizeof(snap.lastCommand) - 1);
        snap.commandLatencyMs = cmdLatencyMs;
        snap.gloveConnected   = wifi.isGloveConnected();
        snap.urgent           = urgentDue && !periodicDue;

        wifi.publishTelemetry(snap);
        if (periodicDue) {
            lastTelemMs = nowMs;
            telem.sendStatus1Hz(snap);
        }
        if (urgentDue) {
            lastUrgentTelemMs = nowMs;
        }

        prevReportedMode = robotMode;
        prevReportedDir  = curDir;
        prevReportedChg  = isChg;
        prevReportedRec  = isRecovering;
    }
}
#endif
