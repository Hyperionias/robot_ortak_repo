#include "glove_receiver.h"
#include <stdlib.h>
#include <string.h>

namespace {
constexpr uint32_t PACKET_MAGIC = 0x27434433;
constexpr uint8_t  STATE_READY  = 5;     // Ortak.h: Durum::HAZIR
constexpr uint8_t  ALL_IMUS     = 7;
constexpr int      PRIORITY_MIN = 500;   // 50.0 derece
constexpr int      PRIORITY_MAX = 900;   // 90.0 derece (yalniz bilek)

uint16_t crc16(const uint8_t* p, size_t n) {
    uint16_t c = 0xFFFF;
    while (n--) {
        c ^= (uint16_t)(*p++) << 8;
        for (int k = 0; k < 8; k++) {
            c = (c & 0x8000) ? (uint16_t)((c << 1) ^ 0x1021) : (uint16_t)(c << 1);
        }
    }
    return c;
}
}

bool GloveReceiver::decode(const uint8_t* data, int len, GlovePacket& out) {
    if (!data || len != (int)sizeof(GlovePacket)) return false;
    memcpy(&out, data, sizeof(out));
    return out.imza == PACKET_MAGIC && out.komut <= GLOVE_SAG &&
           out.crc == crc16(data, sizeof(GlovePacket) - sizeof(out.crc));
}

bool GloveReceiver::accept(const GlovePacket& p, uint32_t nowMs) {
    const bool newSession = p.oturum != box_.packet.oturum;
    if (box_.any) {
        if (newSession && nowMs - box_.rxMs < TIMEOUT_MS) return false;
        if (!newSession && (int32_t)(p.sira - box_.packet.sira) <= 0) return false;
    }
    box_.packet = p;
    box_.rxMs   = nowMs;
    box_.any    = true;
    return true;
}

uint8_t GloveReceiver::select(bool valid, bool fist, int index, int middle, int pitch,
                              bool normalAllowed, uint8_t normalCmd, bool& priority) {
    priority = false;
    if (!valid || fist) return GLOVE_DUR;
    if (index >= PRIORITY_MIN || middle >= PRIORITY_MIN) {
        priority = true;
        return index >= middle ? GLOVE_SOL : GLOVE_SAG;
    }
    if (pitch >= PRIORITY_MIN && pitch <= PRIORITY_MAX) {
        priority = true;
        return GLOVE_ILERI;
    }
    if (pitch <= -PRIORITY_MIN && pitch >= -PRIORITY_MAX) {
        priority = true;
        return GLOVE_GERI;
    }
    return normalAllowed ? normalCmd : (uint8_t)GLOVE_DUR;
}

GloveDecision GloveReceiver::update(const Mailbox& m, uint32_t nowMs) {
    const GlovePacket& p = m.packet;
    const bool linked = m.any && nowMs - m.rxMs < TIMEOUT_MS;
    const bool fist   = p.yuzde1 >= 60 && p.yuzde2 >= 60;
    const bool valid  = linked && p.durum == STATE_READY && p.saglik == ALL_IMUS &&
                        p.mux && (p.kayit == 5 || p.kayit == 6);

    if (!valid || fist || session_ != p.oturum || m.rxMs - lastRxMs_ >= TIMEOUT_MS) {
        rearm_    = true;
        counting_ = false;
    }
    session_  = p.oturum;
    lastRxMs_ = m.rxMs;

    if (rearm_ && valid && !fist) {
        const bool flat = p.komut == GLOVE_DUR && abs(p.yatis) <= 160 && abs(p.egim) <= 120 &&
                          p.yuzde1 <= 28 && p.yuzde2 <= 28;
        if (!flat) {
            counting_ = false;
        } else if (!counting_) {
            counting_ = true;
            openMs_   = m.rxMs;
        } else if (m.rxMs - openMs_ >= 200 && p.serbest) {
            rearm_ = false;
        }
    }

    GloveDecision d = {};
    d.valid = valid;
    d.komut = select(valid, fist, p.isaret, p.orta, p.egim,
                     !rearm_ && p.serbest, p.komut, d.priority);
    return d;
}
