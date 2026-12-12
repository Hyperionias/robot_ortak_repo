#pragma once
#include <Arduino.h>
#include "types.h"

const char* robotStateWireName(RobotMode mode, MotionDir dir, bool isRecovering);

class WifiLink {
public:
    void begin();

    // Kontrol dongusunden cagrilan sifir-bloklamali (0-tick) metodlar
    bool popCommand(RobotCommand& outCmd);
    void sendCommandReply(const char* commandId, bool accepted);
    void publishTelemetry(const TelemetrySnapshot& snap);

    // Durum bilgisi
    bool isClientConnected() const;
    bool isGloveConnected() const;

private:
    static void taskEntry(void* param);
    void taskLoop();
    void processIncomingLine(const char* line);
    void pollGloveMailbox();
    void pollServerClient();
    void handleClientData(uint8_t* buf, size_t len);
    bool performWsHandshake(const char* req, size_t len);
    bool sendTextFrame(const char* json);
    void sendTelemetryFrame(const TelemetrySnapshot& snap);
    void sendReplyFrame(const char* commandId, bool accepted);
    void sendPongFrame();

    static void formatJsonFloat(char* out, size_t outSize, float val, int decimals);
    static bool computeHmacHex(const char* canonical, char* outHex65);
    static void buildTelemetryJson(const TelemetrySnapshot& snap, int64_t packetId, char* out, size_t outSize);
    static void buildControlReplyJson(const char* type, const char* commandId, char* out, size_t outSize);
};
