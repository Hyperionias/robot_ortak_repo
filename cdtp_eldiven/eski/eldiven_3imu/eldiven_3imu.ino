// ÇDTP Eldiven (GÖNDERİCİ) - ESP32-C3 + 3x MPU6050 (işaret, orta, yüzük parmak)
// Haberleşme: ESP-NOW (yayın adresi, MAC yazmaya gerek yok)
// I2C: ESP32-C3 SDA GPIO6, SCL GPIO7 -> TCA9548A multiplexer (adres 0x70, A0-A2 GND)
// IMU'lar (MPU6050, adres 0x68, AD0 boş/GND): İşaret kanal 0, Orta kanal 1, Yüzük kanal 2
// Arduino IDE: Board "ESP32C3 Dev Module", Tools -> USB CDC On Boot: Enabled
//
// Komutlar (parmak "bükülü" = kalibrasyona göre ESIK_ON dereceden fazla):
//   Yalnız işaret          -> ILERI
//   İşaret + orta          -> GERI
//   Yalnız orta            -> SAG
//   Yalnız yüzük           -> SOL
//   Hepsi açık / diğer     -> DUR
//   Üçü birden (yumruk) YUMRUK_MS tut -> komut modu AÇ/KAPA (LED)
// Güvenlik: komut BEKLEME_MS sürmeli; DUR hemen; HAREKETSIZ_MS DUR -> mod kapanır.
// Serial 115200

#include <Wire.h>
#include <WiFi.h>
#include <esp_now.h>
#include <esp_wifi.h>

#define LED_PIN 8          // C3 SuperMini mavi LED (ters mantık: LOW = yanık)
#define LED_ACIK LOW
#define SDA_PIN 6
#define SCL_PIN 7
#define IMU_ADR 0x68
#define TCA_ADR 0x70
#define N 3
const char* isim[N] = {"Isaret", "Orta", "Yuzuk"};
const uint8_t kanal[N] = {0, 1, 2};

void sec(int i) {
  Wire.beginTransmission(TCA_ADR);
  Wire.write(1 << kanal[i]);
  Wire.endTransmission();
}

// --- ayarlanabilir değerler ---
const float ALFA = 0.98;
const float ESIK_ON = 45.0;                // bükülü sayılma açısı
const float ESIK_OFF = 30.0;               // açık sayılma açısı (histerezis)
const unsigned long BEKLEME_MS = 400;
const unsigned long YUMRUK_MS = 1000;
const unsigned long HAREKETSIZ_MS = 15000;
const unsigned long SUSKUN_MS = 800;
const unsigned long GONDER_MS = 100;       // komut değişmese de 10 Hz gönder (alıcı failsafe için)
const uint8_t ESPNOW_KANAL = 1;            // twip_firmware SoftAP kanalı ile eşleşmeli

uint8_t yayin[6] = {0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF};

typedef struct {
  char komut[8];
  float aci[N];
  uint8_t aktif;
  uint32_t sayac;
} Paket;
Paket paket;

bool var[N] = {false};
float aci[N] = {0}, sifir[N] = {0}, gyOfs[N] = {0};
bool bukulu[N] = {false};

bool aktif = false;
String komut = "DUR", aday = "DUR";
unsigned long adayZaman = 0, durZaman = 0, modZaman = 0, sonGonder = 0;
bool yumrukta = false, yumrukTetik = false;
unsigned long yumrukBas = 0;
unsigned long sonZaman;

void yaz(int i, uint8_t reg, uint8_t val) {
  sec(i);
  Wire.beginTransmission(IMU_ADR);
  Wire.write(reg); Wire.write(val);
  Wire.endTransmission();
}

bool baslat(int i) {
  sec(i);
  Wire.beginTransmission(IMU_ADR);
  if (Wire.endTransmission() != 0) return false;
  yaz(i, 0x6B, 0x00);  // uyandır
  yaz(i, 0x1A, 0x03);  // DLPF ~44 Hz
  yaz(i, 0x1B, 0x00);  // gyro ±250 °/s
  yaz(i, 0x1C, 0x00);  // ivme ±2 g
  return true;
}

// parmak eğim açısı (pitch, ivmeden) ve gyro Y hızı
bool oku(int i, float &accPitch, float &gy) {
  sec(i);
  Wire.beginTransmission(IMU_ADR);
  Wire.write(0x3B);
  if (Wire.endTransmission(false) != 0) return false;
  if (Wire.requestFrom((uint8_t)IMU_ADR, (uint8_t)14) != 14) return false;
  int16_t ax = Wire.read() << 8 | Wire.read();
  int16_t ay = Wire.read() << 8 | Wire.read();
  int16_t az = Wire.read() << 8 | Wire.read();
  Wire.read(); Wire.read();  // sıcaklık
  Wire.read(); Wire.read();  // gx
  int16_t rgy = Wire.read() << 8 | Wire.read();
  Wire.read(); Wire.read();  // gz
  accPitch = atan2(-(float)ax, sqrt((float)ay * ay + (float)az * az)) * 180.0 / PI;
  gy = rgy / 131.0;
  return true;
}

void kalibreEt() {
  Serial.println("Kalibrasyon: eli ACIK, DUZ ve SABIT tut (3 sn)...");
  delay(1000);
  float aT[N] = {0}, gT[N] = {0};
  int ok[N] = {0};
  for (int k = 0; k < 200; k++) {
    for (int i = 0; i < N; i++) {
      float a, g;
      if (var[i] && oku(i, a, g)) { aT[i] += a; gT[i] += g; ok[i]++; }
    }
    delay(10);
  }
  for (int i = 0; i < N; i++) {
    if (ok[i] == 0) continue;
    aci[i] = sifir[i] = aT[i] / ok[i];
    gyOfs[i] = gT[i] / ok[i];
  }
  Serial.println("Kalibrasyon tamam. Komut modu icin yumruk yapip 1 sn tut.");
}

void modDegistir(bool yeni, const char* neden) {
  aktif = yeni;
  digitalWrite(LED_PIN, aktif ? LED_ACIK : !LED_ACIK);
  modZaman = durZaman = millis();
  komut = aday = "DUR";
  Serial.printf(">>> Komut modu %s (%s)\n", aktif ? "ACIK" : "KAPALI", neden);
}

String desen() {
  bool I = bukulu[0], O = bukulu[1], Y = bukulu[2];
  if ( I && !O && !Y) return "ILERI";
  if ( I &&  O && !Y) return "GERI";
  if (!I &&  O && !Y) return "SAG";
  if (!I && !O &&  Y) return "SOL";
  return "DUR";
}

void gonder() {
  memset(&paket, 0, sizeof(paket));
  strncpy(paket.komut, komut.c_str(), sizeof(paket.komut) - 1);
  for (int i = 0; i < N; i++) paket.aci[i] = aci[i] - sifir[i];
  paket.aktif = aktif;
  static uint32_t sayac = 0;
  paket.sayac = sayac++;
  esp_now_send(yayin, (uint8_t*)&paket, sizeof(paket));
}

void setup() {
  Serial.begin(115200);
  pinMode(LED_PIN, OUTPUT);
  digitalWrite(LED_PIN, !LED_ACIK);

  Wire.begin(SDA_PIN, SCL_PIN, 400000);
  delay(200);
  Wire.beginTransmission(TCA_ADR);
  Serial.println(Wire.endTransmission() == 0 ? "Multiplexer: OK" : "Multiplexer BULUNAMADI");
  for (int i = 0; i < N; i++) {
    var[i] = baslat(i);
    Serial.printf("%s IMU: %s\n", isim[i], var[i] ? "OK" : "BULUNAMADI");
  }

  WiFi.mode(WIFI_STA);
  WiFi.disconnect();
  esp_wifi_set_channel(ESPNOW_KANAL, WIFI_SECOND_CHAN_NONE);
  if (esp_now_init() != ESP_OK) Serial.println("ESP-NOW baslatilamadi!");
  esp_now_peer_info_t es = {};
  memcpy(es.peer_addr, yayin, 6);
  es.channel = ESPNOW_KANAL;
  es.encrypt = false;
  esp_now_add_peer(&es);
  Serial.print("Eldiven MAC: "); Serial.println(WiFi.macAddress());

  kalibreEt();
  sonZaman = micros();
}

void loop() {
  unsigned long su = micros();
  float dt = (su - sonZaman) / 1e6;
  sonZaman = su;
  unsigned long simdi = millis();

  for (int i = 0; i < N; i++) {
    float a, g;
    if (!var[i] || !oku(i, a, g)) continue;
    aci[i] = ALFA * (aci[i] + (g - gyOfs[i]) * dt) + (1 - ALFA) * a;
    float b = fabs(aci[i] - sifir[i]);
    if (!bukulu[i] && b > ESIK_ON) bukulu[i] = true;
    else if (bukulu[i] && b < ESIK_OFF) bukulu[i] = false;
  }

  // yumruk (üçü bükülü) YUMRUK_MS -> mod değiştir
  bool yumruk = bukulu[0] && bukulu[1] && bukulu[2];
  if (yumruk) {
    if (!yumrukta) { yumrukta = true; yumrukBas = simdi; yumrukTetik = false; }
    else if (!yumrukTetik && simdi - yumrukBas >= YUMRUK_MS) {
      modDegistir(!aktif, "yumruk");
      yumrukTetik = true;
    }
  } else yumrukta = false;

  if (!aktif || simdi - modZaman < SUSKUN_MS || yumruk) {
    komut = aday = "DUR";
  } else {
    String d = desen();
    if (d != aday) { aday = d; adayZaman = simdi; }
    if (aday == "DUR") komut = "DUR";
    else if (simdi - adayZaman >= BEKLEME_MS) komut = aday;
  }

  if (aktif) {
    if (komut != "DUR") durZaman = simdi;
    else if (simdi - durZaman >= HAREKETSIZ_MS) modDegistir(false, "hareketsizlik");
  }

  static String sonKomut = "";
  if (komut != sonKomut || simdi - sonGonder >= GONDER_MS) {
    gonder();
    sonGonder = simdi;
    if (komut != sonKomut) {
      Serial.printf("I:%5.1f O:%5.1f Y:%5.1f mod:%d -> %s\n",
                    aci[0] - sifir[0], aci[1] - sifir[1], aci[2] - sifir[2],
                    aktif, komut.c_str());
      sonKomut = komut;
    }
  }

  static unsigned long sonVeri = 0;   // arayüz için 10 Hz veri satırı
  if (simdi - sonVeri >= 100) {
    sonVeri = simdi;
    Serial.printf("VERI:%.1f,%.1f,%.1f,%d,%s\n",
                  aci[0] - sifir[0], aci[1] - sifir[1], aci[2] - sifir[2], aktif, komut.c_str());
  }

  delay(10);
}
