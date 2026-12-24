#pragma once
#include <stdint.h>
#include <stddef.h>

// Eldiven alicisi: paket dogrulama ve yon karari.
// Kaynak: cdtp_eldiven/Alici (Alici.ino + Oncelik.h + Ortak.h). Karar kurallari
// birebir aynidir; protokol degisirse iki taraf birlikte guncellenmelidir.
// Donanim bagimliligi yoktur, bu yuzden PC'de de derlenip sinanabilir.

enum GloveCmd : uint8_t {
    GLOVE_DUR = 0, GLOVE_ILERI = 1, GLOVE_GERI = 2, GLOVE_SOL = 3, GLOVE_SAG = 4
};

struct __attribute__((packed)) GlovePacket {
    uint32_t imza, oturum, sira, ms;
    int16_t  yatis, egim, isaret, orta;   // 0.1 derece
    uint8_t  yuzde1, yuzde2, saglik, durum, komut, serbest, kalan, mux;
    uint8_t  kayit, asagi, hata[3], kim[3];
    uint16_t mg[3];
    int16_t  z[3];
    uint16_t crc;
};
static_assert(sizeof(GlovePacket) == 54, "Eldiven protokol boyutu");

struct GloveDecision {
    uint8_t komut;      // GloveCmd
    bool    valid;      // Baglanti var, uc IMU saglam, kalibrasyon hazir
    bool    priority;   // 50 derece onceligi etkin
};

class GloveReceiver {
public:
    static constexpr uint32_t TIMEOUT_MS = 250;

    // Boyut, imza, komut araligi ve CRC16 denetimi
    static bool decode(const uint8_t* data, int len, GlovePacket& out);

    // Oturum/sira denetimi; eski veya yinelenen paketi almaz
    bool accept(const GlovePacket& p, uint32_t nowMs);

    // Yumruk > parmak 50 derece > bilek 50 derece > eldivenin 30 derece karari
    static uint8_t select(bool valid, bool fist, int index, int middle, int pitch,
                          bool normalAllowed, uint8_t normalCmd, bool& priority);

    struct Mailbox {
        GlovePacket packet;
        uint32_t    rxMs;
        bool        any;
    };
    const Mailbox& mailbox() const { return box_; }
    // Yeni paket gelmese de her cevrimde cagrilmali (zaman asimi burada islenir)
    GloveDecision  update(const Mailbox& m, uint32_t nowMs);

private:
    Mailbox  box_      = {};
    bool     rearm_    = true;    // Acilista, yumruk ve kopmadan sonra acik el aranir
    bool     counting_ = false;
    uint32_t openMs_   = 0;
    uint32_t session_  = 0;
    uint32_t lastRxMs_ = 0;
};
