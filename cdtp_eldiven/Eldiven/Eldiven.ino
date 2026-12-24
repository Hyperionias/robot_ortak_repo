// ÇDTP • Grup 27 — ESP32-C3 SuperMini, Arduino-ESP32 3.3.13
// Araçlar > USB CDC On Boot > Enabled. Seri bağlantı 115200 baud.
// USB veya alıcı üzerinden N = düz el, B = yumruk, K = ikisi, D = aşağı, X = iptal. Hareket girişi yalnız IMU.
// Çoklayıcı yok. Her satırda önce SDA, sonra SCL.
// El sırtı 4/5, işaret 6/7, orta 0/1. Üç AD0 da GND.
#include "Ortak.h"
#include "Hareket.h"
#include "Olcum.h"

Paket veri={};
Karar secici;
Algilayici imu[3];
Kalibrasyon kal;

String adres;
bool radyo=false;
uint32_t sonOku=0,sonGonder=0;
QueueHandle_t istekler=nullptr;
void al(const esp_now_recv_info_t *bilgi,const uint8_t *data,int len){
  if(!bilgi || len!=sizeof(Istek) || memcmp(bilgi->src_addr,ALICI,6))return;
  Istek p; memcpy(&p,data,sizeof(p));
  if(p.imza==ISTEK && kalKomut(p.islem) && p.crc==denetim(&p,sizeof(p)-2))
    xQueueOverwrite(istekler,&p);
}
void kalibre(int c,uint32_t t){
  if(!kalKomut(c))return;
  if(c=='X') kal.iptal(t); else kal.basla(c,t);
  secici.kilitle();
}

void setup(){
  Serial.begin(115200);
  hatlariAc();
  kal.yukle();
  istekler=xQueueCreate(1,sizeof(Istek));
  radyo=agBaslat() && esEkle(ALICI) && istekler && esp_now_register_recv_cb(al)==ESP_OK;
  adres=WiFi.macAddress();
  veri.imza=IMZA;
  veri.oturum=esp_random();
}
void loop(){
  uint32_t t=millis();
  for(int n=0;n<16 && Serial.available();n++) kalibre(Serial.read(),t);
  static uint32_t onceki=0;
  Istek istek;
  if(istekler && xQueueReceive(istekler,&istek,0)==pdTRUE &&
     istek.oturum==veri.oturum && veri.sira-istek.sira<12 && istek.sira!=onceki){
    onceki=istek.sira;
    kalibre(istek.islem,t);
  }
  if(t-sonOku<16){delay(1);return;}
  bool kesinti=t-sonOku>90;
  sonOku=t;
  veri.saglik=0;
  // Üç hattı sırayla oku. Bir sensör yoksa diğer ikisini yine göster.
  bool sabit=true,guvenli=true,hizli=false;
  for(int j=0;j<3;j++){
    auto &s=imu[j];
    bool ok=s.oku(j,t);
    veri.hata[j]=s.hata;
    veri.kim[j]=s.kimlik;
    veri.mg[j]=ok?lroundf(s.g*1000):0;
    veri.z[j]=ok?lroundf(s.z*1000):0;
    if(!ok){
      sabit=guvenli=false;continue;
    }
    veri.saglik|=(1u<<j);
    if(s.hiz>13 || fabsf(s.g-1)>.15f) sabit=false;
    if(s.hiz>160 || fabsf(s.g-1)>.32f) hizli=true;
  }
  veri.mux=(veri.saglik==7);
  kesinti = kesinti || millis()-t>60;
  Poz poz={{imu[0].yon,imu[1].yon,imu[2].yon}};
  kal.isle(t,poz,sabit && !kesinti);
  const Ayar &a=kal.kullan;
  bool duz=a.duz(), tam=a.uygun();
  // ref=5 kayıtlı ölçüm profili, ref=6 kişisel iki poz kalibrasyonu.
  // İki profilde de yön eşiği 30 derece. ESP-NOW paketi ve COM5 alıcısı aynı kalır.
  bool profil=duz && !tam && adres.equalsIgnoreCase("84:C7:BB:FC:A3:78");
  veri.kayit=tam?6:(profil?5:(duz?1:0));
  // Elin yerel eksenleri. Sensörün ters veya eğimli durması sorun oluşturmaz.
  V n=duz?a.acik.v[0]:V{0,0,1};
  V sag=V{1,0,0}.teget(n), ileri=n.capraz(sag);
  veri.asagi=kal.yonVar();
  if(veri.asagi){ileri=kal.asagi*(-1.f); sag=ileri.capraz(n);}
  V el=poz.v[0];
  float z=el.dot(n);
  float yat=-atan2f(el.dot(sag),hypotf(el.dot(ileri),z))*57.29578f;
  float eg=-atan2f(el.dot(ileri),z)*57.29578f;
  float derece[2]={}, yuzde[2]={};
  float sapma=aci(el,n);
  const float yumruk[2]={145.8f,130.8f};
  const float yumrukBilek=11.32f;
  bool ikiBukuk=profil;
  for(int j=1;j<=2;j++){
    V f=poz.v[j], ilk=a.acik.v[j];
    if(!duz)derece[j-1]=fabsf(sar(imu[j].buk-imu[0].buk));
    else if(profil){
      float toplam=aci(f,ilk);
      derece[j-1]=fmaxf(0,toplam-sapma);
      yuzde[j-1]=100.f*derece[j-1]/(yumruk[j-1]-yumrukBilek);
      ikiBukuk=ikiBukuk && toplam>=yumruk[j-1]*.8f;
    }
    else if(!tam)derece[j-1]=aci(f,ilk);
    else {
      // Yumruğun yönü, her parmağın bükülme düzlemini ayrı belirler.
      V son=a.kapali.v[j], b=son.teget(ilk);
      float kapEg=-atan2f(a.kapali.v[0].dot(ileri),a.kapali.v[0].dot(n))*57.29578f;
      float fark=sar(atan2f(f.dot(b),f.dot(ilk))*57.29578f-eg);
      derece[j-1]=fmaxf(0.f,fark);
      yuzde[j-1]=100.f*fark/(aci(ilk,son)-kapEg);
      if(yuzde[j-1]<-25 || yuzde[j-1]>155)guvenli=false;
    }
  }
  // Kapalı parmaklar bilek eğimiyle birlikte de DUR önceliğini korur.
  if(ikiBukuk || (profil && imu[1].z>.12f && imu[2].z>.12f)){
    for(auto &y:yuzde)y=fmaxf(60.f,y);
  }
  veri.yatis=lroundf(10*yat);veri.egim=lroundf(10*eg);
  veri.isaret=lroundf(10*derece[0]);veri.orta=lroundf(10*derece[1]);
  veri.yuzde1=constrain(int(roundf(yuzde[0])),0,100);
  veri.yuzde2=constrain(int(roundf(yuzde[1])),0,100);
  veri.durum=kal.durum;veri.kalan=kal.kalan;
  if(profil && kal.durum==DUZ_OK)veri.durum=HAZIR;
  guvenli=guvenli && !kesinti && veri.saglik==7 && z>0 && veri.durum==HAZIR;
  // Yön için yüzdeleri değil, bilek etkisi çıkarılmış açıları kullan.
  bool yumrukVar=veri.yuzde1>=60 && veri.yuzde2>=60;
  veri.komut=secici.hesapla(t,guvenli,veri.yatis,veri.egim,veri.isaret,
                            veri.orta,yumrukVar,hizli);
  veri.serbest=secici.izin;
  if(t-sonGonder>=40){
    sonGonder=t;
    veri.ms=t; ++veri.sira;
    veri.crc=paketCRC(veri);
    bool kuyruk=radyo && esp_now_send(ALICI,(const uint8_t*)&veri,sizeof veri)==ESP_OK;
    yaz(veri,kuyruk,adres.c_str(),"TX",-1);
  }
  delay(1);
}
