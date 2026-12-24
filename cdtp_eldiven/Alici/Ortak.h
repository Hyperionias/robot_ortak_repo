#pragma once
#include <Arduino.h>
#include <WiFi.h>
#include <esp_now.h>
#include <esp_wifi.h>
#include <esp_system.h>
#include <Preferences.h>
#include <math.h>

// ESP-NOW alıcı ve verici aynı paket sürümünü ve kanalı kullanır.
constexpr uint8_t KANAL = 1;
constexpr uint32_t IMZA = 0x27434433;
constexpr uint32_t ZAMAN_ASIMI = 250;
enum Hareket : uint8_t { DUR, ILERI, GERI, SOL, SAG };
enum Durum : uint8_t { KAL_YOK, AC_HAZIR, AC_OLC, BUK_HAZIR, BUK_OLC, HAZIR, HATA, KAYIT_HATA, DUZ_OK, YON_HAZIR, YON_OLC };
struct __attribute__((packed)) Paket {
  uint32_t imza, oturum, sira, ms;
  int16_t yatis, egim, isaret, orta;  // onda bir derece
  // mux = 1 ise üç I2C hattı da sağlıklı.
  uint8_t yuzde1, yuzde2, saglik, durum, komut, serbest, kalan, mux;
  uint8_t kayit, asagi, hata[3], kim[3];
  uint16_t mg[3];   // ivme büyüklüğü, 1 g = 1000
  int16_t z[3];
  uint16_t crc;
};
static_assert(sizeof(Paket)==54, "Protokol boyutu");
inline uint16_t denetim(const void *ptr, size_t n) {
  const uint8_t *p = (const uint8_t*)ptr;
  uint16_t c = 0xFFFF;
  while(n--) {
    c ^= uint16_t(*p++) << 8;
    for(int k=0;k<8;k++) c = (c & 0x8000) ? (c << 1)^0x1021 : c << 1;
  }
  return c;
}
inline uint16_t paketCRC(const Paket &p) { return denetim(&p,sizeof(p)-2); }
// ESP-NOW için eş adresleri. STA adresi ile USB port numarası bağımsızdır.
constexpr uint8_t VERICI[6]={0x84,0xC7,0xBB,0xFC,0xA3,0x78};
constexpr uint8_t ALICI[6]={0x48,0xF6,0xEE,0x11,0x5B,0xF0};
struct __attribute__((packed)) Istek {
  uint32_t imza, oturum, sira;
  uint8_t islem;
  uint16_t crc;
};
constexpr uint32_t ISTEK=0x274B4133;
inline bool kalKomut(int c){return c=='N'||c=='B'||c=='D'||c=='K'||c=='X';}
inline bool esEkle(const uint8_t *adres){
  esp_now_peer_info_t es={};
  memcpy(es.peer_addr,adres,6);
  es.ifidx=WIFI_IF_STA; es.channel=KANAL;
  return esp_now_add_peer(&es)==ESP_OK;
}
inline bool agBaslat() {
  if(!WiFi.mode(WIFI_STA)) return false;
  WiFi.setSleep(false);
  return esp_wifi_set_channel(KANAL,WIFI_SECOND_CHAN_NONE)==ESP_OK &&
         esp_now_init()==ESP_OK;
}
inline void yaz(const Paket &p, bool ag, const char *mac, const char *rol, int link, bool uzak=false, int oncelik=-1) {
  if(!Serial) return; // Pille çalışırken USB bekleme.
  Serial.printf("{\"v\":3,\"role\":\"%s\",\"t\":%lu,\"seq\":%lu,\"mask\":%u,\"mux\":%u,\"state\":%u,"
    "\"left\":%u,\"bank\":%.1f,\"pitch\":%.1f,\"i\":%.1f,\"m\":%.1f,\"ip\":%u,\"mp\":%u,"
    "\"cmd\":%u,\"ready\":%u,\"radio\":%u,\"mac\":\"%s\",\"link\":%d,\"direct\":%u,\"err\":[%u,%u,%u],\"id\":[%u,%u,%u],\"g\":[%.3f,%.3f,%.3f],\"z\":[%.3f,%.3f,%.3f],\"ref\":%u,\"down\":%u,\"remote\":%u,\"priority\":%d}\n",
    rol,(unsigned long)p.ms,(unsigned long)p.sira,p.saglik,p.mux,p.durum,p.kalan,
    p.yatis/10.,p.egim/10.,p.isaret/10.,p.orta/10.,p.yuzde1,p.yuzde2,p.komut,p.serbest,
    unsigned(ag),mac,link,unsigned(link<0),
    p.hata[0],p.hata[1],p.hata[2],p.kim[0],p.kim[1],p.kim[2],
    p.mg[0]/1000.,p.mg[1]/1000.,p.mg[2]/1000.,p.z[0]/1000.,p.z[1]/1000.,p.z[2]/1000.,
    p.kayit,p.asagi,unsigned(uzak),oncelik);
}
