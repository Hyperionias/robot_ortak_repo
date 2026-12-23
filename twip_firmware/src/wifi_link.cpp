#include "wifi_link.h"
#include "config.h"

#include <WiFi.h>
#include <WiFiServer.h>
#include <WiFiClient.h>
#include <esp_now.h>
#include <esp_wifi.h>
#include <freertos/FreeRTOS.h>
#include <freertos/queue.h>
#include <freertos/task.h>
#include <mbedtls/md.h>
#include <mbedtls/sha1.h>
#include <mbedtls/base64.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

namespace {

struct ReplyMsg {
    char commandId[48];
    bool accepted;
};

struct GlovePacket {
    char     komut[8];
    float    aci[3];
    uint8_t  aktif;
    uint32_t sayac;
};

constexpr size_t CMD_QUEUE_LEN   = 8;
constexpr size_t REPLY_QUEUE_LEN = 8;
constexpr size_t TELEM_QUEUE_LEN = 1; // xQueueOverwrite ile her zaman en guncel kare
constexpr size_t RX_BUF_SIZE     = 1024;
constexpr size_t JSON_BUF_SIZE   = 640;

QueueHandle_t s_cmdQueue   = nullptr;
QueueHandle_t s_replyQueue = nullptr;
QueueHandle_t s_telemQueue = nullptr;

portMUX_TYPE  s_gloveMux   = portMUX_INITIALIZER_UNLOCKED;
GlovePacket   s_gloveLatest = {};
volatile bool s_gloveHasNew = false;
volatile uint32_t s_gloveLastRxMs = 0;

WiFiServer    s_server(WifiConfig::SERVER_PORT);
WiFiClient    s_client;
bool          s_clientIsWs = false;
bool          s_clientHandshakePending = false;
uint8_t       s_rxBuf[RX_BUF_SIZE];
size_t        s_rxLen = 0;

volatile bool s_clientConnectedFlag = false;
volatile bool s_gloveActiveFlag     = false;

int64_t       s_packetCounter = 0;
char          s_prevGloveCmd[8] = "DUR";
bool          s_gloveFailsafeSent = true;

bool gloveMacAllowed(const uint8_t* mac) {
    static const uint8_t kAny[6] = {0, 0, 0, 0, 0, 0};
    if (memcmp(GloveConfig::MAC, kAny, 6) == 0) return true;
    return mac && memcmp(mac, GloveConfig::MAC, 6) == 0;
}

void onEspNowData(const uint8_t* mac, const uint8_t* data, int len) {
    if (!data || len != (int)sizeof(GlovePacket) || !gloveMacAllowed(mac)) return;
    portENTER_CRITICAL_ISR(&s_gloveMux);
    memcpy(&s_gloveLatest, data, sizeof(GlovePacket));
    s_gloveLatest.komut[sizeof(s_gloveLatest.komut) - 1] = '\0';
    s_gloveHasNew = true;
    s_gloveLastRxMs = millis();
    portEXIT_CRITICAL_ISR(&s_gloveMux);
}

#if ESP_ARDUINO_VERSION_MAJOR >= 3
void espNowRecvCb(const esp_now_recv_info_t* info, const uint8_t* data, int len) {
    onEspNowData(info ? info->src_addr : nullptr, data, len);
}
#else
void espNowRecvCb(const uint8_t* mac, const uint8_t* data, int len) {
    onEspNowData(mac, data, len);
}
#endif

// Basit JSON alan cikartici: string veya sayi degerini okur
bool extractJsonString(const char* json, const char* key, char* out, size_t outSize) {
    if (!json || !key || !out || outSize == 0) return false;
    char pat[48];
    snprintf(pat, sizeof(pat), "\"%s\"", key);
    const char* p = strstr(json, pat);
    if (!p) return false;
    p += strlen(pat);
    while (*p == ' ' || *p == '\t') p++;
    if (*p != ':') return false;
    p++;
    while (*p == ' ' || *p == '\t') p++;
    if (*p != '"') return false;
    p++;
    size_t idx = 0;
    while (*p && *p != '"' && idx + 1 < outSize) {
        if (*p == '\\' && *(p + 1) != '\0') p++;
        out[idx++] = *p++;
    }
    out[idx] = '\0';
    return idx > 0;
}

bool extractJsonFloat(const char* json, const char* key, float& outVal) {
    if (!json || !key) return false;
    char pat[48];
    snprintf(pat, sizeof(pat), "\"%s\"", key);
    const char* p = strstr(json, pat);
    if (!p) return false;
    p += strlen(pat);
    while (*p == ' ' || *p == '\t') p++;
    if (*p != ':') return false;
    p++;
    while (*p == ' ' || *p == '\t' || *p == '"') p++;
    char* endPtr = nullptr;
    float val = strtof(p, &endPtr);
    if (endPtr == p || !isfinite(val)) return false;
    outVal = val;
    return true;
}

CmdType mapCommandName(const char* name) {
    if (!name || !name[0]) return CmdType::NONE;
    if (strcmp(name, "CMD_FORWARD") == 0)        return CmdType::FORWARD;
    if (strcmp(name, "CMD_BACKWARD") == 0)       return CmdType::BACKWARD;
    if (strcmp(name, "CMD_LEFT") == 0)           return CmdType::LEFT;
    if (strcmp(name, "CMD_RIGHT") == 0)          return CmdType::RIGHT;
    if (strcmp(name, "CMD_STOP") == 0)           return CmdType::STOP;
    if (strcmp(name, "CMD_START_AUTODOCK") == 0) return CmdType::START_AUTODOCK;
    if (strcmp(name, "CMD_RESET") == 0)          return CmdType::RESET;
    if (strcmp(name, "CMD_EMERGENCY_STOP") == 0) return CmdType::EMERGENCY_STOP;
    return CmdType::NONE;
}

CmdType mapGloveKeyword(const char* k) {
    if (!k || !k[0]) return CmdType::NONE;
    if (strcmp(k, "ILERI") == 0) return CmdType::FORWARD;
    if (strcmp(k, "GERI") == 0)  return CmdType::BACKWARD;
    if (strcmp(k, "SOL") == 0 || strcmp(k, "SOLA") == 0) return CmdType::LEFT;
    if (strcmp(k, "SAG") == 0 || strcmp(k, "SAGA") == 0) return CmdType::RIGHT;
    if (strcmp(k, "DUR") == 0)   return CmdType::STOP;
    return CmdType::NONE;
}

const char* headerFindCaseInsensitive(const char* haystack, const char* needle) {
    size_t nlen = strlen(needle);
    if (nlen == 0) return haystack;
    for (const char* p = haystack; *p; p++) {
        if (strncasecmp(p, needle, nlen) == 0) return p;
    }
    return nullptr;
}

} // namespace

const char* robotStateWireName(RobotMode mode, MotionDir dir, bool isRecovering) {
    switch (mode) {
        case RobotMode::IDLE:
            return "IDLE";
        case RobotMode::BALANCE:
            if (isRecovering) return "RECOVERING";
            switch (dir) {
                case MotionDir::FORWARD:    return "MOVING_FORWARD";
                case MotionDir::BACKWARD:   return "MOVING_BACKWARD";
                case MotionDir::TURN_LEFT:  return "TURNING_LEFT";
                case MotionDir::TURN_RIGHT: return "TURNING_RIGHT";
                case MotionDir::NONE:
                default:                    return "BALANCING";
            }
        case RobotMode::DOCKING:
            return "STATION_DOCKING";
        case RobotMode::CHARGING:
            return "CHARGING";
        case RobotMode::FAULT:
            return "FALLEN";
        case RobotMode::EMERGENCY_STOP:
            return "EMERGENCY_STOP";
        default:
            return "IDLE";
    }
}

void WifiLink::begin() {
    if (!s_cmdQueue) {
        s_cmdQueue   = xQueueCreate(CMD_QUEUE_LEN, sizeof(RobotCommand));
        s_replyQueue = xQueueCreate(REPLY_QUEUE_LEN, sizeof(ReplyMsg));
        s_telemQueue = xQueueCreate(TELEM_QUEUE_LEN, sizeof(TelemetrySnapshot));
    }

    WiFi.mode(WIFI_AP_STA);
    WiFi.disconnect(false, false);

    IPAddress apIp(192, 168, 4, 1);
    IPAddress subnet(255, 255, 255, 0);
    WiFi.softAPConfig(apIp, apIp, subnet);
    WiFi.softAP(WifiConfig::AP_SSID, WifiConfig::AP_PASS, WifiConfig::AP_CHANNEL, 0, 4);
    esp_wifi_set_channel(WifiConfig::AP_CHANNEL, WIFI_SECOND_CHAN_NONE);

    if (esp_now_init() == ESP_OK) {
        esp_now_register_recv_cb(espNowRecvCb);
    }

    s_server.begin();
    s_server.setNoDelay(true);

#if defined(CONFIG_IDF_TARGET_ESP32) && !defined(CONFIG_FREERTOS_UNICORE)
    xTaskCreatePinnedToCore(taskEntry, "wifi_link", 6144, this, 1, nullptr, 0);
#else
    xTaskCreate(taskEntry, "wifi_link", 6144, this, 1, nullptr);
#endif
}

bool WifiLink::popCommand(RobotCommand& outCmd) {
    if (!s_cmdQueue) return false;
    return xQueueReceive(s_cmdQueue, &outCmd, 0) == pdTRUE;
}

void WifiLink::sendCommandReply(const char* commandId, bool accepted) {
    if (!s_replyQueue || !commandId || !commandId[0]) return;
    ReplyMsg msg = {};
    strncpy(msg.commandId, commandId, sizeof(msg.commandId) - 1);
    msg.accepted = accepted;
    xQueueSend(s_replyQueue, &msg, 0);
}

void WifiLink::publishTelemetry(const TelemetrySnapshot& snap) {
    if (!s_telemQueue) return;
    xQueueOverwrite(s_telemQueue, &snap);
}

bool WifiLink::isClientConnected() const {
    return s_clientConnectedFlag;
}

bool WifiLink::isGloveConnected() const {
    return s_gloveActiveFlag;
}

void WifiLink::taskEntry(void* param) {
    static_cast<WifiLink*>(param)->taskLoop();
}

void WifiLink::taskLoop() {
    for (;;) {
        pollGloveMailbox();
        pollServerClient();

        ReplyMsg reply = {};
        while (s_replyQueue && xQueueReceive(s_replyQueue, &reply, 0) == pdTRUE) {
            sendReplyFrame(reply.commandId, reply.accepted);
        }

        TelemetrySnapshot snap = {};
        if (s_telemQueue && xQueueReceive(s_telemQueue, &snap, 0) == pdTRUE) {
            sendTelemetryFrame(snap);
        }

        vTaskDelay(pdMS_TO_TICKS(10));
    }
}

void WifiLink::pollGloveMailbox() {
    GlovePacket pkt = {};
    bool hasNew = false;
    uint32_t lastRxMs = 0;

    portENTER_CRITICAL(&s_gloveMux);
    hasNew = s_gloveHasNew;
    if (hasNew) {
        pkt = s_gloveLatest;
        s_gloveHasNew = false;
    }
    lastRxMs = s_gloveLastRxMs;
    portEXIT_CRITICAL(&s_gloveMux);

    uint32_t now = millis();
    if (hasNew) {
        s_gloveActiveFlag = (pkt.aktif != 0);
        s_gloveFailsafeSent = false;

        // "YOK" = bos el: yalniz baglanti canli sayilir, suren hareket kesilmez.
        const bool idleHand = strcmp(pkt.komut, "YOK") == 0;
        const char* effectiveCmd = (pkt.aktif != 0 || idleHand) ? pkt.komut : "DUR";
        if (strcmp(effectiveCmd, s_prevGloveCmd) != 0) {
            strncpy(s_prevGloveCmd, effectiveCmd, sizeof(s_prevGloveCmd) - 1);
            s_prevGloveCmd[sizeof(s_prevGloveCmd) - 1] = '\0';

            CmdType ctype = mapGloveKeyword(effectiveCmd);
            if (ctype != CmdType::NONE && s_cmdQueue) {
                RobotCommand cmd = {};
                cmd.type = ctype;
                cmd.source = CmdSource::GLOVE_ESPNOW;
                cmd.receivedMs = now;
                xQueueSend(s_cmdQueue, &cmd, 0);
            }
        }
    } else if (lastRxMs > 0 && (now - lastRxMs) > Timing::GLOVE_TIMEOUT_MS) {
        s_gloveActiveFlag = false;
        if (!s_gloveFailsafeSent) {
            s_gloveFailsafeSent = true;
            if (strcmp(s_prevGloveCmd, "DUR") != 0) {
                strncpy(s_prevGloveCmd, "DUR", sizeof(s_prevGloveCmd) - 1);
                if (s_cmdQueue) {
                    RobotCommand cmd = {};
                    cmd.type = CmdType::STOP;
                    cmd.isFailsafe = true;
                    cmd.source = CmdSource::GLOVE_ESPNOW;
                    cmd.receivedMs = now;
                    xQueueSend(s_cmdQueue, &cmd, 0);
                }
            }
        }
    }
}

void WifiLink::pollServerClient() {
    if (s_server.hasClient()) {
        WiFiClient incoming = s_server.available();
        if (incoming) {
            if (s_client) s_client.stop();
            s_client = incoming;
            s_client.setNoDelay(true);
            s_clientIsWs = false;
            s_clientHandshakePending = true;
            s_rxLen = 0;
            s_packetCounter = 0;
            s_clientConnectedFlag = true;
        }
    }

    if (!s_client || !s_client.connected()) {
        if (s_client) s_client.stop();
        s_clientConnectedFlag = false;
        s_clientIsWs = false;
        s_clientHandshakePending = false;
        s_rxLen = 0;
        return;
    }

    int avail = s_client.available();
    if (avail > 0) {
        uint8_t tmp[256];
        int toRead = min(avail, (int)sizeof(tmp));
        int n = s_client.read(tmp, toRead);
        if (n > 0) {
            handleClientData(tmp, (size_t)n);
        }
    }
}

void WifiLink::handleClientData(uint8_t* buf, size_t len) {
    if (s_rxLen + len >= RX_BUF_SIZE) {
        s_rxLen = 0; // Tampon tasmasi korumasi
    }
    memcpy(s_rxBuf + s_rxLen, buf, len);
    s_rxLen += len;
    s_rxBuf[s_rxLen] = '\0';

    if (s_clientHandshakePending) {
        if (s_rxLen >= 4 && strncmp((const char*)s_rxBuf, "GET ", 4) == 0) {
            const char* hdrEnd = strstr((const char*)s_rxBuf, "\r\n\r\n");
            if (!hdrEnd) return; // HTTP basliginin tamamlanmasini bekle
            size_t hdrLen = (size_t)(hdrEnd - (const char*)s_rxBuf) + 4;
            if (performWsHandshake((const char*)s_rxBuf, hdrLen)) {
                s_clientIsWs = true;
                s_clientHandshakePending = false;
                size_t rem = s_rxLen - hdrLen;
                if (rem > 0) memmove(s_rxBuf, s_rxBuf + hdrLen, rem);
                s_rxLen = rem;
            } else {
                s_client.stop();
                s_rxLen = 0;
                return;
            }
        } else if (s_rxLen >= 4 || strchr((const char*)s_rxBuf, '\n') != nullptr) {
            s_clientIsWs = false;
            s_clientHandshakePending = false;
        } else {
            return;
        }
    }

    if (s_clientIsWs) {
        // RFC 6455 frame cozumleme
        while (s_rxLen >= 2) {
            uint8_t b0 = s_rxBuf[0];
            uint8_t b1 = s_rxBuf[1];
            uint8_t opcode = b0 & 0x0F;
            bool masked = (b1 & 0x80) != 0;
            uint64_t payloadLen = b1 & 0x7F;
            size_t offset = 2;

            if (payloadLen == 126) {
                if (s_rxLen < 4) break;
                payloadLen = ((uint64_t)s_rxBuf[2] << 8) | s_rxBuf[3];
                offset = 4;
            } else if (payloadLen == 127) {
                if (s_rxLen < 10) break;
                payloadLen = 0;
                for (int i = 0; i < 8; i++) {
                    payloadLen = (payloadLen << 8) | s_rxBuf[2 + i];
                }
                offset = 10;
            }

            if (payloadLen > RX_BUF_SIZE - 16) {
                s_client.stop();
                s_rxLen = 0;
                return;
            }

            size_t maskLen = masked ? 4 : 0;
            size_t totalFrame = offset + maskLen + (size_t)payloadLen;
            if (s_rxLen < totalFrame) break;

            uint8_t maskKey[4] = {0, 0, 0, 0};
            if (masked) {
                memcpy(maskKey, s_rxBuf + offset, 4);
                offset += 4;
            }

            char msg[RX_BUF_SIZE];
            size_t pLen = (size_t)payloadLen;
            for (size_t i = 0; i < pLen; i++) {
                msg[i] = (char)(masked ? (s_rxBuf[offset + i] ^ maskKey[i % 4]) : s_rxBuf[offset + i]);
            }
            msg[pLen] = '\0';

            size_t rem = s_rxLen - totalFrame;
            if (rem > 0) memmove(s_rxBuf, s_rxBuf + totalFrame, rem);
            s_rxLen = rem;

            if (opcode == 0x08) {
                // Close frame
                uint8_t closeHdr[2] = {0x88, 0x00};
                s_client.write(closeHdr, 2);
                s_client.stop();
                return;
            } else if (opcode == 0x09) {
                // WS Ping -> WS Pong
                if (pLen <= 125) {
                    uint8_t pongHdr[2] = {0x8A, (uint8_t)pLen};
                    s_client.write(pongHdr, 2);
                    if (pLen > 0) s_client.write((const uint8_t*)msg, pLen);
                }
            } else if (opcode == 0x01 || opcode == 0x02) {
                processIncomingLine(msg);
            }
        }
    } else {
        // Satir sonlu ('\n') TCP JSON
        for (;;) {
            char* nl = (char*)memchr(s_rxBuf, '\n', s_rxLen);
            if (!nl) break;
            size_t lineLen = (size_t)(nl - (char*)s_rxBuf);
            char line[RX_BUF_SIZE];
            size_t copyLen = min(lineLen, sizeof(line) - 1);
            memcpy(line, s_rxBuf, copyLen);
            line[copyLen] = '\0';
            if (copyLen > 0 && line[copyLen - 1] == '\r') {
                line[copyLen - 1] = '\0';
            }

            size_t consume = lineLen + 1;
            size_t rem = s_rxLen - consume;
            if (rem > 0) memmove(s_rxBuf, s_rxBuf + consume, rem);
            s_rxLen = rem;
            s_rxBuf[s_rxLen] = '\0';

            if (line[0] != '\0') {
                processIncomingLine(line);
            }
        }
    }
}

bool WifiLink::performWsHandshake(const char* req, size_t /*len*/) {
    const char* keyHdr = headerFindCaseInsensitive(req, "Sec-WebSocket-Key:");
    if (!keyHdr) return false;
    keyHdr += strlen("Sec-WebSocket-Key:");
    while (*keyHdr == ' ' || *keyHdr == '\t') keyHdr++;

    char clientKey[96];
    size_t klen = 0;
    while (keyHdr[klen] && keyHdr[klen] != '\r' && keyHdr[klen] != '\n' && klen + 1 < sizeof(clientKey)) {
        clientKey[klen] = keyHdr[klen];
        klen++;
    }
    while (klen > 0 && (clientKey[klen - 1] == ' ' || clientKey[klen - 1] == '\t')) klen--;
    clientKey[klen] = '\0';
    if (klen == 0) return false;

    static constexpr const char* WS_GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    char concat[160];
    snprintf(concat, sizeof(concat), "%s%s", clientKey, WS_GUID);

    uint8_t sha1[20];
#if defined(MBEDTLS_VERSION_NUMBER) && MBEDTLS_VERSION_NUMBER >= 0x03000000
    mbedtls_sha1((const unsigned char*)concat, strlen(concat), sha1);
#else
    mbedtls_sha1_ret((const unsigned char*)concat, strlen(concat), sha1);
#endif

    unsigned char acceptKey[64];
    size_t outLen = 0;
    if (mbedtls_base64_encode(acceptKey, sizeof(acceptKey), &outLen, sha1, sizeof(sha1)) != 0) {
        return false;
    }
    acceptKey[outLen] = '\0';

    char resp[256];
    int rlen = snprintf(
        resp, sizeof(resp),
        "HTTP/1.1 101 Switching Protocols\r\n"
        "Upgrade: websocket\r\n"
        "Connection: Upgrade\r\n"
        "Sec-WebSocket-Accept: %s\r\n\r\n",
        (const char*)acceptKey
    );
    if (rlen <= 0) return false;
    return s_client.write((const uint8_t*)resp, (size_t)rlen) == (size_t)rlen;
}

void WifiLink::processIncomingLine(const char* line) {
    char typeBuf[24] = {};
    if (extractJsonString(line, "type", typeBuf, sizeof(typeBuf))) {
        if (strcasecmp(typeBuf, "PING") == 0) {
            sendPongFrame();
            return;
        }
    }

    char cmdName[32] = {};
    if (!extractJsonString(line, "command", cmdName, sizeof(cmdName))) return;

    char cmdId[48] = {};
    if (!extractJsonString(line, "command_id", cmdId, sizeof(cmdId))) {
        snprintf(cmdId, sizeof(cmdId), "CMD-ANON");
    }

    CmdType ctype = mapCommandName(cmdName);
    if (ctype == CmdType::NONE) {
        sendReplyFrame(cmdId, false);
        return;
    }

    RobotCommand cmd = {};
    cmd.type = ctype;
    cmd.source = CmdSource::WIFI_APP;
    strncpy(cmd.commandId, cmdId, sizeof(cmd.commandId) - 1);
    cmd.receivedMs = millis();

    float v = 0.0f;
    if (extractJsonFloat(line, "target_distance_m", v) || extractJsonFloat(line, "distance_m", v)) {
        cmd.targetDistanceM = v;
    }
    if (extractJsonFloat(line, "target_angle_deg", v) || extractJsonFloat(line, "angle_deg", v)) {
        cmd.targetAngleDeg = v;
    }
    if (extractJsonFloat(line, "duration_s", v) || extractJsonFloat(line, "duration_sec", v)) {
        cmd.durationSec = v;
    }
    if (extractJsonFloat(line, "speed_limit_mps", v)) {
        cmd.speedLimitMps = v;
    }

    if (!s_cmdQueue || xQueueSend(s_cmdQueue, &cmd, 0) != pdTRUE) {
        sendReplyFrame(cmdId, false);
    }
}

bool WifiLink::sendTextFrame(const char* json) {
    if (!s_client || !s_client.connected() || !json) return false;
    size_t len = strlen(json);
    if (s_clientIsWs) {
        uint8_t hdr[4];
        size_t hdrLen = 0;
        hdr[0] = 0x81; // FIN + Text
        if (len <= 125) {
            hdr[1] = (uint8_t)len;
            hdrLen = 2;
        } else {
            hdr[1] = 126;
            hdr[2] = (uint8_t)((len >> 8) & 0xFF);
            hdr[3] = (uint8_t)(len & 0xFF);
            hdrLen = 4;
        }
        if (s_client.write(hdr, hdrLen) != hdrLen) return false;
        return s_client.write((const uint8_t*)json, len) == len;
    } else {
        if (s_client.write((const uint8_t*)json, len) != len) return false;
        const uint8_t nl = '\n';
        return s_client.write(&nl, 1) == 1;
    }
}

void WifiLink::formatJsonFloat(char* out, size_t outSize, float val, int decimals) {
    if (!isfinite(val)) {
        snprintf(out, outSize, "0.0");
        return;
    }
    float factor = powf(10.0f, (float)decimals);
    float rounded = roundf(val * factor) / factor;
    if (fabsf(rounded) < 0.5f / factor) rounded = 0.0f;

    snprintf(out, outSize, "%.*f", decimals, (double)rounded);
    char* dot = strchr(out, '.');
    if (dot) {
        size_t l = strlen(out);
        while (l > (size_t)(dot - out) + 2 && out[l - 1] == '0') {
            out[--l] = '\0';
        }
    }
}

bool WifiLink::computeHmacHex(const char* canonical, char* outHex65) {
    const mbedtls_md_info_t* md = mbedtls_md_info_from_type(MBEDTLS_MD_SHA256);
    if (!md) return false;
    uint8_t mac[32];
    if (mbedtls_md_hmac(md,
                        (const unsigned char*)WifiConfig::HMAC_SECRET,
                        strlen(WifiConfig::HMAC_SECRET),
                        (const unsigned char*)canonical,
                        strlen(canonical),
                        mac) != 0) {
        return false;
    }
    static const char HEX_DIGITS[] = "0123456789abcdef";
    for (int i = 0; i < 32; i++) {
        outHex65[i * 2]     = HEX_DIGITS[(mac[i] >> 4) & 0x0F];
        outHex65[i * 2 + 1] = HEX_DIGITS[mac[i] & 0x0F];
    }
    outHex65[64] = '\0';
    return true;
}

void WifiLink::buildTelemetryJson(const TelemetrySnapshot& snap, int64_t packetId, char* out, size_t outSize) {
    char sVbat[16], sDist[16], sPitch[16], sRoll[16], sYaw[16];
    formatJsonFloat(sVbat, sizeof(sVbat), snap.batteryVoltageV, 2);
    formatJsonFloat(sDist, sizeof(sDist), snap.distanceM, 3);
    formatJsonFloat(sPitch, sizeof(sPitch), snap.pitchDeg, 2);
    formatJsonFloat(sRoll, sizeof(sRoll), snap.rollDeg, 2);
    formatJsonFloat(sYaw, sizeof(sYaw), snap.yawDeg, 2);

    const char* stateStr = robotStateWireName(snap.mode, snap.motionDir, snap.isRecovering);
    const char* chgBool  = snap.isCharging ? "true" : "false";
    bool hasLastCmd = (snap.lastCommand[0] != '\0');
    bool hasLatency = (snap.commandLatencyMs >= 0);

    // Alfabetik anahtar sirasi: security.rs::sign_json_map ile birebir uyumlu!
    char canonical[JSON_BUF_SIZE];
    int cpos = 0;
    cpos += snprintf(canonical + cpos, sizeof(canonical) - cpos,
                     "battery_pct=%d|battery_voltage_v=%s|",
                     snap.batteryPct, sVbat);
    if (hasLatency) {
        cpos += snprintf(canonical + cpos, sizeof(canonical) - cpos,
                         "command_latency_ms=%ld|", (long)snap.commandLatencyMs);
    }
    cpos += snprintf(canonical + cpos, sizeof(canonical) - cpos,
                     "distance_traveled_m=%s|hardware_chg_pin=%d|is_charging=%s|",
                     sDist, snap.hardwareChgPin, chgBool);
    if (hasLastCmd) {
        cpos += snprintf(canonical + cpos, sizeof(canonical) - cpos,
                         "last_command=%s|", snap.lastCommand);
    }
    cpos += snprintf(canonical + cpos, sizeof(canonical) - cpos,
                     "packet_id=%lld|pitch_deg=%s|robot_state=%s|roll_deg=%s|yaw_deg=%s|",
                     (long long)packetId, sPitch, stateStr, sRoll, sYaw);

    int pos = 0;
    pos += snprintf(out + pos, outSize - pos,
                    "{\"battery_pct\":%d,\"battery_voltage_v\":%s",
                    snap.batteryPct, sVbat);
    if (hasLatency) {
        pos += snprintf(out + pos, outSize - pos,
                        ",\"command_latency_ms\":%ld", (long)snap.commandLatencyMs);
    }
    pos += snprintf(out + pos, outSize - pos,
                    ",\"distance_traveled_m\":%s,\"hardware_chg_pin\":%d,\"is_charging\":%s",
                    sDist, snap.hardwareChgPin, chgBool);
    if (hasLastCmd) {
        pos += snprintf(out + pos, outSize - pos,
                        ",\"last_command\":\"%s\"", snap.lastCommand);
    }
    pos += snprintf(out + pos, outSize - pos,
                    ",\"packet_id\":%lld,\"pitch_deg\":%s,\"robot_state\":\"%s\",\"roll_deg\":%s,\"yaw_deg\":%s",
                    (long long)packetId, sPitch, stateStr, sRoll, sYaw);

#if ENABLE_FRAME_HMAC
    char hmacHex[65];
    if (computeHmacHex(canonical, hmacHex)) {
        pos += snprintf(out + pos, outSize - pos, ",\"hmac\":\"%s\"", hmacHex);
    }
#endif
    snprintf(out + pos, outSize - pos, "}");
}

void WifiLink::buildControlReplyJson(const char* type, const char* commandId, char* out, size_t outSize) {
    char canonical[160];
    if (commandId && commandId[0]) {
        snprintf(canonical, sizeof(canonical), "command_id=%s|type=%s|", commandId, type);
    } else {
        snprintf(canonical, sizeof(canonical), "type=%s|", type);
    }

    int pos = 0;
    if (commandId && commandId[0]) {
        pos += snprintf(out + pos, outSize - pos,
                        "{\"command_id\":\"%s\",\"type\":\"%s\"", commandId, type);
    } else {
        pos += snprintf(out + pos, outSize - pos, "{\"type\":\"%s\"", type);
    }

#if ENABLE_FRAME_HMAC
    char hmacHex[65];
    if (computeHmacHex(canonical, hmacHex)) {
        pos += snprintf(out + pos, outSize - pos, ",\"hmac\":\"%s\"", hmacHex);
    }
#endif
    snprintf(out + pos, outSize - pos, "}");
}

void WifiLink::sendTelemetryFrame(const TelemetrySnapshot& snap) {
    if (!s_client || !s_client.connected() || s_clientHandshakePending) return;
    s_packetCounter++;
    char json[JSON_BUF_SIZE];
    buildTelemetryJson(snap, s_packetCounter, json, sizeof(json));
    sendTextFrame(json);
}

void WifiLink::sendReplyFrame(const char* commandId, bool accepted) {
    if (!s_client || !s_client.connected() || s_clientHandshakePending) return;
    char json[256];
    buildControlReplyJson(accepted ? "ACK" : "NACK", commandId, json, sizeof(json));
    sendTextFrame(json);
}

void WifiLink::sendPongFrame() {
    if (!s_client || !s_client.connected() || s_clientHandshakePending) return;
    char json[192];
    buildControlReplyJson("PONG", nullptr, json, sizeof(json));
    sendTextFrame(json);
}
