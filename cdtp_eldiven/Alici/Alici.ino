// Robot tarafı ESP-NOW alıcı + USB ölçüm köprüsü. Motor pinlerine yazmaz.
#include "Ortak.h"
#include "Oncelik.h"
portMUX_TYPE kilit=portMUX_INITIALIZER_UNLOCKED;
Paket gelen={};
uint32_t zaman=0;
bool var=false, radyo=false;
String adres;
uint8_t hedefKomut=DUR;
bool yenidenBasla=true, sayiyor=false;
uint32_t acikBas=0,sonYaz=0,oturum=0,sonPaket=0;
void al(const esp_now_recv_info_t *bilgi,const uint8_t *data,int len){
  if(!bilgi || len!=sizeof(Paket) || memcmp(bilgi->src_addr,VERICI,6)) return;
  Paket q; memcpy(&q,data,sizeof q);
  if(q.imza!=IMZA || q.komut>SAG || q.crc!=paketCRC(q)) return;
  uint32_t t=millis();
  portENTER_CRITICAL(&kilit);
  if(!var || (q.oturum!=gelen.oturum && t-zaman>=ZAMAN_ASIMI) ||
     (q.oturum==gelen.oturum && int32_t(q.sira-gelen.sira)>0)){
    gelen=q;zaman=t;var=true;
  }
  portEXIT_CRITICAL(&kilit);
}
void setup(){
  Serial.begin(115200);
  radyo=agBaslat() && esEkle(VERICI) && esp_now_register_recv_cb(al)==ESP_OK;
  uint8_t kendi[6]={};
  if(esp_wifi_get_mac(WIFI_IF_STA,kendi)!=ESP_OK || memcmp(kendi,ALICI,6)) radyo=false;
  adres=WiFi.macAddress();
}
void loop(){
  portENTER_CRITICAL(&kilit);
  Paket p=gelen;uint32_t z=zaman;bool alindi=var;
  portEXIT_CRITICAL(&kilit);
  uint32_t t=millis();
  bool bag=radyo && alindi && t-z<ZAMAN_ASIMI;
  // Bilgisayar yalnız kalibrasyon isteyebilir. Yön için yalnızca eldivenin ölçümleri kullanılır.
  for(int j=0;j<16 && Serial.available();++j){
    int c=Serial.read();
    if(bag && kalKomut(c)){
      Istek istek={ISTEK,p.oturum,p.sira,uint8_t(c),0};
      istek.crc=denetim(&istek,sizeof(istek)-2);
      esp_now_send(VERICI,(const uint8_t*)&istek,sizeof(istek));
    }
  }
  bool yumruk=p.yuzde1>=60 && p.yuzde2>=60;
  bool gecerli=bag && p.durum==HAZIR && p.saglik==7 && p.mux &&
               (p.kayit==5 || p.kayit==6);
  bool saglam=gecerli && !yumruk;
  if(!saglam || oturum!=p.oturum || z-sonPaket>=ZAMAN_ASIMI) {
    yenidenBasla=true;sayiyor=false;
  }
  oturum=p.oturum; sonPaket=z;
  if(yenidenBasla && saglam){
    bool duz=p.komut==DUR && abs(p.yatis)<=160 && abs(p.egim)<=120 && p.yuzde1<=28 && p.yuzde2<=28;
    if(!duz) sayiyor=false;
    else if(!sayiyor){sayiyor=true; acikBas=z;}
    else if(z-acikBas>=200 && p.serbest) yenidenBasla=false;
  }
  // Robot denge döngüsünde DUR = sıfır doğrusal ve açısal hız hedefi.
  // Denge PID'sini durdurmayın. Bu örnekte hiçbir motor sürülmez.
  // 50° kararı yalnızca o anki geçerli veri için geçerli.
  // Öncelik sona erdiğinde önceki 30° denetimleri aynen devrededir.
  YonKarari karar=yonSec(gecerli,yumruk,p.isaret,p.orta,p.egim,
                         !yenidenBasla && p.serbest,p.komut);
  hedefKomut=karar.komut;
  if(t-sonYaz>=40){
    sonYaz=t;
    if(!bag) p={};
    p.komut=hedefKomut;
    p.serbest=karar.izin;
    yaz(p,radyo,adres.c_str(),"RX",bag?1:0,bag,karar.oncelikli?1:0);
  }
  delay(2);
}
