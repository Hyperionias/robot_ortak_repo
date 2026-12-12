// ÇDTP Eldiven - ESP32 + tek MPU6050 (el sırtı), BUTONSUZ
// Komutlar: ILERI / GERI / SAG / SOL / DUR
// Aktifleştirme: eli TERS çevir (avuç yukarı) ve TERS_MS kadar tut -> komut modu AÇ/KAPA
// Güvenlik: eğim en az BEKLEME_MS sürmeli; DUR hemen uygulanır;
//           komut modunda HAREKETSIZ_MS boyunca DUR kalırsa mod kendiliğinden kapanır;
//           el çok eğikken / ters iken komut her zaman DUR
// LED (GPIO2, ESP32 dahili LED): yanıyorsa komut modu açık
// Serial 115200

#include <Wire.h>

#define SDA_PIN 21
#define SCL_PIN 22
#define LED_PIN 2
#define MPU_ADDR 0x68

// --- ayarlanabilir değerler ---
const float ALFA = 0.98;                   // complementary filtre katsayısı
const float ESIK_ON = 25.0;                // komut başlama açısı (derece)
const float ESIK_OFF = 15.0;               // komut bırakma açısı (histerezis)
const unsigned long BEKLEME_MS = 600;      // eğim bu kadar sürmeli
const unsigned long HAREKETSIZ_MS = 10000; // bu kadar DUR -> mod kapanır
const float TERS_G = -0.7;                 // Z ivmesi bunun altındaysa el ters
const unsigned long TERS_MS = 1000;        // ters bu kadar tutulursa mod değişir
const float SURUS_MIN_G = 0.5;             // Z bunun altındaysa (~60°+ eğik) komut yok
const unsigned long SUSKUN_MS = 800;       // mod değişince komutları bu kadar yok say

float pitch = 0, roll = 0;
float pitch0 = 0, roll0 = 0;
float gxOfs = 0, gyOfs = 0;

bool aktif = false;
String komut = "DUR", sonKomut = "", aday = "DUR";
unsigned long adayZaman = 0, durZaman = 0, modZaman = 0;
bool tersMi = false, tersTetiklendi = false;
unsigned long tersBas = 0;
unsigned long sonZaman;

void mpuYaz(uint8_t reg, uint8_t val) {
  Wire.beginTransmission(MPU_ADDR);
  Wire.write(reg); Wire.write(val);
  Wire.endTransmission();
}

// ivmeden pitch/roll, gyro hızları ve Z ivmesi (g)
bool mpuOku(float &accPitch, float &accRoll, float &gx, float &gy, float &zG) {
  Wire.beginTransmission(MPU_ADDR);
  Wire.write(0x3B);
  if (Wire.endTransmission(false) != 0) return false;
  if (Wire.requestFrom(MPU_ADDR, 14) != 14) return false;
  int16_t ax = Wire.read() << 8 | Wire.read();
  int16_t ay = Wire.read() << 8 | Wire.read();
  int16_t az = Wire.read() << 8 | Wire.read();
  Wire.read(); Wire.read();                       // sıcaklık
  int16_t rgx = Wire.read() << 8 | Wire.read();
  int16_t rgy = Wire.read() << 8 | Wire.read();
  Wire.read(); Wire.read();                       // gz
  float fx = ax / 16384.0, fy = ay / 16384.0, fz = az / 16384.0; // ±2 g aralığı
  accPitch = atan2(-fx, sqrt(fy * fy + fz * fz)) * 180.0 / PI;
  accRoll  = atan2(fy, fz) * 180.0 / PI;
  zG = fz;
  gx = rgx / 131.0;  // °/s (±250 aralığı)
  gy = rgy / 131.0;
  return true;
}

void kalibreEt() {
  Serial.println("Kalibrasyon: eli DUZ ve SABIT tut (3 sn)...");
  delay(1000);
  const int N = 200;
  float pT = 0, rT = 0, gxT = 0, gyT = 0;
  int ok = 0;
  for (int k = 0; k < N; k++) {
    float p, r, gx, gy, z;
    if (mpuOku(p, r, gx, gy, z)) { pT += p; rT += r; gxT += gx; gyT += gy; ok++; }
    delay(10);
  }
  if (ok == 0) { Serial.println("MPU okunamadi!"); return; }
  pitch = pitch0 = pT / ok;
  roll = roll0 = rT / ok;
  gxOfs = gxT / ok;
  gyOfs = gyT / ok;
  Serial.println("Kalibrasyon tamam. Komut modu icin eli ters cevirip 1 sn tut.");
}

void modDegistir(bool yeni, const char* neden) {
  aktif = yeni;
  digitalWrite(LED_PIN, aktif ? HIGH : LOW);
  modZaman = durZaman = millis();
  komut = aday = "DUR";
  Serial.printf(">>> Komut modu %s (%s)\n", aktif ? "ACIK" : "KAPALI", neden);
}

// el ters (Z < TERS_G) ve TERS_MS boyunca öyle kaldıysa modu bir kez değiştir
void tersKontrol(float zG, unsigned long simdi) {
  if (zG < TERS_G) {
    if (!tersMi) { tersMi = true; tersBas = simdi; tersTetiklendi = false; }
    else if (!tersTetiklendi && simdi - tersBas >= TERS_MS) {
      modDegistir(!aktif, "el ters cevrildi");
      tersTetiklendi = true;   // el düzelene kadar tekrar tetikleme
    }
  } else if (zG > 0.0) {
    tersMi = false;            // el tekrar yukarı baktı
  }
}

// histerezisli yön kararı
String yonBul(float p, float r) {
  float ap = fabs(p), ar = fabs(r);
  if (aday == "ILERI" && p >  ESIK_OFF && ap >= ar) return "ILERI";
  if (aday == "GERI"  && p < -ESIK_OFF && ap >= ar) return "GERI";
  if (aday == "SAG"   && r >  ESIK_OFF && ar > ap)  return "SAG";
  if (aday == "SOL"   && r < -ESIK_OFF && ar > ap)  return "SOL";
  if (ap >= ar) {
    if (p >  ESIK_ON) return "ILERI";
    if (p < -ESIK_ON) return "GERI";
  } else {
    if (r >  ESIK_ON) return "SAG";
    if (r < -ESIK_ON) return "SOL";
  }
  return "DUR";
}

void setup() {
  Serial.begin(115200);
  pinMode(LED_PIN, OUTPUT);
  digitalWrite(LED_PIN, LOW);
  Wire.begin(SDA_PIN, SCL_PIN);
  Wire.setClock(400000);
  delay(200);

  Wire.beginTransmission(MPU_ADDR);
  if (Wire.endTransmission() != 0) Serial.println("MPU6050 BULUNAMADI - kabloyu kontrol et");
  mpuYaz(0x6B, 0x00);  // uyandır
  mpuYaz(0x1A, 0x03);  // DLPF ~44 Hz
  mpuYaz(0x1B, 0x00);  // gyro ±250 °/s
  mpuYaz(0x1C, 0x00);  // ivme ±2 g

  kalibreEt();
  sonZaman = micros();
}

void loop() {
  unsigned long simdiUs = micros();
  float dt = (simdiUs - sonZaman) / 1e6;
  sonZaman = simdiUs;
  unsigned long simdi = millis();

  float aP, aR, gx, gy, zG = 1.0;
  if (mpuOku(aP, aR, gx, gy, zG)) {
    if (zG < SURUS_MIN_G) {
      // el çok eğik veya ters: roll ±180°'de sarar, filtreyi doğrudan ivmeye eşitle
      pitch = aP; roll = aR;
    } else {
      pitch = ALFA * (pitch + (gy - gyOfs) * dt) + (1 - ALFA) * aP;
      roll  = ALFA * (roll  + (gx - gxOfs) * dt) + (1 - ALFA) * aR;
    }
    tersKontrol(zG, simdi);
  }

  float p = pitch - pitch0;
  float r = roll - roll0;

  if (!aktif || simdi - modZaman < SUSKUN_MS || zG < SURUS_MIN_G) {
    komut = "DUR";
    aday = "DUR";
    if (!aktif) durZaman = simdi;
  } else {
    String yon = yonBul(p, r);
    if (yon != aday) { aday = yon; adayZaman = simdi; }

    if (aday == "DUR") komut = "DUR";                           // durma hemen
    else if (simdi - adayZaman >= BEKLEME_MS) komut = aday;     // hareket gecikmeli
  }

  if (aktif) {
    if (komut != "DUR") durZaman = simdi;
    else if (simdi - durZaman >= HAREKETSIZ_MS) modDegistir(false, "hareketsizlik");
  }

  Serial.printf("pitch:%6.1f roll:%6.1f z:%5.2fg mod:%d -> %s\n",
                p, r, zG, aktif, komut.c_str());

  if (komut != sonKomut) {
    // TODO: burada komutu Raspberry Pi'ye gönder (BLE/WiFi)
    sonKomut = komut;
  }

  delay(20);  // ~50 Hz
}
