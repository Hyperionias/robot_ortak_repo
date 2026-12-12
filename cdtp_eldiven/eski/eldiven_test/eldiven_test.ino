// ÇDTP Eldiven - ESP32 + TCA9548A + 6x MPU6050 test kodu
// Kanal 0-4: parmaklar (başparmak..serçe), kanal 5: el sırtı referans
// Çıktı: her parmağın el sırtına göre bükülme açısı (derece), Serial 115200

#include <Wire.h>

#define SDA_PIN 21
#define SCL_PIN 22
#define TCA_ADDR 0x70
#define MPU_ADDR 0x68
#define N_IMU 6
#define REF_CH 5

const char* isim[N_IMU] = {"Bas", "Isaret", "Orta", "Yuzuk", "Serce", "El"};
float aci[N_IMU] = {0};        // filtrelenmiş pitch açıları
float sifir[N_IMU] = {0};      // kalibrasyon ofsetleri
float gyroOfs[N_IMU] = {0};
bool imuVar[N_IMU] = {false};
const float ALFA = 0.98;       // complementary filtre katsayısı
unsigned long sonZaman;

void tcaSec(uint8_t ch) {
  Wire.beginTransmission(TCA_ADDR);
  Wire.write(1 << ch);
  Wire.endTransmission();
}

bool mpuBaslat() {
  Wire.beginTransmission(MPU_ADDR);
  Wire.write(0x6B); Wire.write(0x00);          // uykudan uyandır
  if (Wire.endTransmission() != 0) return false;
  Wire.beginTransmission(MPU_ADDR);
  Wire.write(0x1A); Wire.write(0x03);          // DLPF ~44 Hz
  Wire.endTransmission();
  Wire.beginTransmission(MPU_ADDR);
  Wire.write(0x1B); Wire.write(0x00);          // gyro ±250 °/s
  Wire.endTransmission();
  Wire.beginTransmission(MPU_ADDR);
  Wire.write(0x1C); Wire.write(0x00);          // ivme ±2 g
  Wire.endTransmission();
  return true;
}

// ivmeden pitch açısı ve gyro Y hızı oku
bool mpuOku(float &accPitch, float &gyroY) {
  Wire.beginTransmission(MPU_ADDR);
  Wire.write(0x3B);
  if (Wire.endTransmission(false) != 0) return false;
  if (Wire.requestFrom(MPU_ADDR, 14) != 14) return false;
  int16_t ax = Wire.read() << 8 | Wire.read();
  int16_t ay = Wire.read() << 8 | Wire.read();
  int16_t az = Wire.read() << 8 | Wire.read();
  Wire.read(); Wire.read();                    // sıcaklık
  Wire.read(); Wire.read();                    // gx
  int16_t gy = Wire.read() << 8 | Wire.read();
  Wire.read(); Wire.read();                    // gz
  accPitch = atan2(-(float)ax, sqrt((float)ay * ay + (float)az * az)) * 180.0 / PI;
  gyroY = gy / 131.0;                          // °/s
  return true;
}

void kalibreEt() {
  Serial.println("Kalibrasyon: eli DUZ ve SABIT tut (3 sn)...");
  delay(1000);
  const int N = 200;
  float accTop[N_IMU] = {0}, gyroTop[N_IMU] = {0};
  for (int k = 0; k < N; k++) {
    for (int i = 0; i < N_IMU; i++) {
      if (!imuVar[i]) continue;
      tcaSec(i);
      float a, g;
      if (mpuOku(a, g)) { accTop[i] += a; gyroTop[i] += g; }
    }
    delay(10);
  }
  for (int i = 0; i < N_IMU; i++) {
    gyroOfs[i] = gyroTop[i] / N;
    aci[i] = accTop[i] / N;
  }
  // referansa göre sıfır noktası
  for (int i = 0; i < N_IMU; i++) sifir[i] = aci[i] - aci[REF_CH];
  Serial.println("Kalibrasyon tamam.");
}

void setup() {
  Serial.begin(115200);
  Wire.begin(SDA_PIN, SCL_PIN);
  Wire.setClock(400000);
  delay(200);

  for (int i = 0; i < N_IMU; i++) {
    tcaSec(i);
    imuVar[i] = mpuBaslat();
    Serial.printf("Kanal %d (%s): %s\n", i, isim[i], imuVar[i] ? "OK" : "BULUNAMADI");
  }
  kalibreEt();
  sonZaman = micros();
}

void loop() {
  unsigned long simdi = micros();
  float dt = (simdi - sonZaman) / 1e6;
  sonZaman = simdi;

  for (int i = 0; i < N_IMU; i++) {
    if (!imuVar[i]) continue;
    tcaSec(i);
    float a, g;
    if (!mpuOku(a, g)) continue;
    // complementary filtre: gyro kısa vadede, ivme uzun vadede
    aci[i] = ALFA * (aci[i] + (g - gyroOfs[i]) * dt) + (1 - ALFA) * a;
  }

  // her parmak: kendi açısı - el sırtı açısı - kalibrasyon ofseti
  for (int i = 0; i < N_IMU - 1; i++) {
    float bukulme = aci[i] - aci[REF_CH] - sifir[i];
    Serial.printf("%s:%6.1f  ", isim[i], bukulme);
  }
  Serial.printf("El:%6.1f\n", aci[REF_CH]);

  // basit komut örneği (eşikleri test ederek ayarlayın)
  // float isaret = aci[1] - aci[REF_CH] - sifir[1];
  // if (isaret > 60) -> "ILERI" komutu

  delay(20);  // ~50 Hz
}
