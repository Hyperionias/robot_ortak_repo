// ÇDTP Robot (ALICI) - ESP32, eldivenden ESP-NOW ile komut alır
// Gelen komutu Serial'e (USB/UART -> Raspberry Pi) "KOMUT:ILERI" gibi satır olarak yazar.
// Failsafe: KOPMA_MS boyunca paket gelmezse "KOMUT:DUR" yazar.
// Serial 115200

#include <WiFi.h>
#include <esp_now.h>

const unsigned long KOPMA_MS = 300;

typedef struct {
  char komut[8];
  float aci[3];
  uint8_t aktif;
  uint32_t sayac;
} Paket;

volatile bool yeni = false;
Paket gelen;
unsigned long sonPaket = 0;
String sonKomut = "";
unsigned long sonVeri = 0;
uint32_t alinan = 0, kayip = 0, sonSayac = 0;
bool ilkPaket = true;
bool koptu = true;

void isle(const uint8_t* data, int len) {
  if (len != sizeof(Paket)) return;
  memcpy(&gelen, data, sizeof(Paket));
  gelen.komut[sizeof(gelen.komut) - 1] = 0;
  yeni = true;
}

#if ESP_ARDUINO_VERSION_MAJOR >= 3
void alindi(const esp_now_recv_info_t* info, const uint8_t* data, int len) { isle(data, len); }
#else
void alindi(const uint8_t* mac, const uint8_t* data, int len) { isle(data, len); }
#endif

void komutYaz(const String& k) {
  if (k == sonKomut) return;
  Serial.print("KOMUT:"); Serial.println(k);
  sonKomut = k;
}

void setup() {
  Serial.begin(115200);
  WiFi.mode(WIFI_STA);
  WiFi.disconnect();
  if (esp_now_init() != ESP_OK) Serial.println("ESP-NOW baslatilamadi!");
  esp_now_register_recv_cb(alindi);
  Serial.print("Robot MAC: "); Serial.println(WiFi.macAddress());
  komutYaz("DUR");
}

void loop() {
  unsigned long simdi = millis();
  if (yeni) {
    yeni = false;
    sonPaket = simdi;
    if (koptu) Serial.println("Eldiven baglandi");
    alinan++;
    if (!ilkPaket && gelen.sayac > sonSayac + 1) kayip += gelen.sayac - sonSayac - 1;
    ilkPaket = false;
    sonSayac = gelen.sayac;
    koptu = false;
    komutYaz(String(gelen.komut));
    if (simdi - sonVeri >= 100) {   // arayüz için 10 Hz veri satırı
      sonVeri = simdi;
      Serial.printf("VERI:%.1f,%.1f,%.1f,%d,%s,%lu,%lu\n",
                    gelen.aci[0], gelen.aci[1], gelen.aci[2], gelen.aktif, gelen.komut,
                    (unsigned long)alinan, (unsigned long)kayip);
    }
  }
  if (!koptu && simdi - sonPaket > KOPMA_MS) {
    koptu = true;
    komutYaz("DUR");
    Serial.println("UYARI: eldiven baglantisi koptu");
  }
  delay(5);
}
