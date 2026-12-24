#pragma once
#include <Arduino.h>
#include <Wire.h>
#include <driver/gpio.h>

// Her satır bağımsız bir I²C hattı. Üç GY-521'in de AD0 ucu GND'de.
constexpr uint8_t MPU = 0x68;
constexpr uint8_t EL_SDA = 4, EL_SCL = 5;

// İki parmak için küçük, sadece ana cihaz olarak çalışan yazılım I²C sürücüsü.
// HIGH = hattı bırak, LOW = aşağı çek. Hatlarda 3,3 V pull-up gerekir.
class ParmakHatti {
  uint8_t sda, scl;
  static void bekle() { delayMicroseconds(5); }
  void veri(bool bir) { digitalWrite(sda, bir ? HIGH : LOW); }
  void indir() { digitalWrite(scl, LOW); }
  bool kaldir() {
    digitalWrite(scl, HIGH);
    uint32_t t = micros();
    while (!digitalRead(scl)) {
      if (micros()-t >= 300) return false;  // kopuk/kilitli hat döngüyü durdurmasın
    }
    return true;
  }
  bool baslat() {
    veri(true); bekle();
    if (!kaldir()) return false;
    bekle();
    if (!digitalRead(sda)) return false;
    veri(false); bekle(); indir();
    return true;
  }
  bool bitir() {
    indir(); veri(false); bekle();
    bool ok = kaldir();
    bekle(); veri(true); bekle();
    return ok && digitalRead(sda);
  }
  bool bitAktar(bool giden, bool &gelen) {
    veri(giden); bekle();
    if (!kaldir()) return false;
    bekle();
    gelen = digitalRead(sda);
    indir();
    return true;
  }
  bool gonder(uint8_t b) {
    bool bit = false;
    for (uint8_t m=0x80; m; m>>=1)
      if (!bitAktar(b & m, bit)) return false;
    return bitAktar(true, bit) && !bit;  // dokuzuncu darbe, sensör onayı
  }
  bool al(uint8_t &b, bool son) {
    bool bit = false;
    b=0;
    for (int j=0; j<8; ++j) {
      if (!bitAktar(true, bit)) return false;
      b = (b<<1) | bit;
    }
    return bitAktar(son, bit);  // son baytta NACK
  }
public:
  ParmakHatti(uint8_t d, uint8_t c): sda(d), scl(c) {}
  void ac() {
    pinMode(sda,OUTPUT_OPEN_DRAIN | PULLUP);
    veri(true);
    pinMode(scl,OUTPUT_OPEN_DRAIN | PULLUP);
    digitalWrite(scl,HIGH);
    bekle();
  }
  bool hazir() {
    veri(true);
    if (!kaldir()) return false;
    bekle();
    if (digitalRead(sda)) return true;
    // İşlem yarım kaldıysa SDA'yı serbest bırakmayı dene.
    for(int k=0;k<9 && !digitalRead(sda);++k){
      indir(); bekle();
      if (!kaldir()) return false;
      bekle();
    }
    return bitir();
  }
  bool yaz(uint8_t r, uint8_t b) {
    bool ok=baslat() && gonder(MPU<<1) && gonder(r) && gonder(b);
    return bitir() && ok;
  }
  bool oku(uint8_t adres, uint8_t r, uint8_t *d, size_t n) {
    bool ok=baslat() && gonder(adres<<1) && gonder(r)
            && baslat() && gonder((adres<<1)|1);
    for (size_t i=0; i<n && ok; ++i) ok=al(d[i],i+1==n);
    return bitir() && ok;
  }
};

static ParmakHatti parmak[2]={{6,7},{0,1}};  // işaret, orta (SDA,SCL)
static bool elAcik=false;
inline void hatlariAc() {
  elAcik=Wire.begin(EL_SDA,EL_SCL,100000);
  Wire.setTimeOut(12);
  for(auto &hat:parmak) hat.ac();
}
inline bool hatHazir(int no) {
  if(no!=0) return parmak[no-1].hazir();
  if(!elAcik) elAcik=Wire.begin(EL_SDA,EL_SCL,100000);
  return elAcik && gpio_get_level((gpio_num_t)EL_SDA) && gpio_get_level((gpio_num_t)EL_SCL);
}
inline bool yazReg(int no, uint8_t r, uint8_t v) {
  if(no!=0) return parmak[no-1].yaz(r,v);
  Wire.beginTransmission(MPU);
  Wire.write(r); Wire.write(v);
  return Wire.endTransmission()==0;
}
inline bool okuReg(int no, uint8_t r, uint8_t *d, size_t n, uint8_t adres=MPU) {
  if(no!=0) return parmak[no-1].oku(adres,r,d,n);
  Wire.beginTransmission(adres); Wire.write(r);
  if(Wire.endTransmission(false)!=0 || Wire.requestFrom(adres,n,true)!=n) return false;
  for(size_t j=0;j<n;++j) d[j]=Wire.read();
  return true;
}

