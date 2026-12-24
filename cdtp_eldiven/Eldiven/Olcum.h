#pragma once
#include "Hatlar.h"

inline float sar(float a){while(a>180)a-=360; while(a< -180)a+=360;return a;}
inline int16_t sayi(const uint8_t *b){return (int16_t)((uint16_t(b[0])<<8)|b[1]);}


// Birim yerçekimi yönü. Her sensörün masadaki yönünü ayrı saklarız.
struct V {
  float x,y,z;
  V operator+(V a) const {return {x+a.x,y+a.y,z+a.z};}
  V operator-(V a) const {return {x-a.x,y-a.y,z-a.z};}
  V operator*(float k) const {return {x*k,y*k,z*k};}
  float dot(V a) const {return x*a.x+y*a.y+z*a.z;}
  V capraz(V a) const {return {y*a.z-z*a.y,z*a.x-x*a.z,x*a.y-y*a.x};}
  float boy() const {return sqrtf(dot(*this));}
  V birim() const {float q=boy();return q>0.001f?(*this)*(1.f/q):V{};}
  V teget(V n) const {return ((*this)-n*dot(n)).birim();}
};
inline float aci(V a,V b){return atan2f(a.capraz(b).boy(),a.dot(b))*57.29578f;}
struct Algilayici {
  V yon={};
  float buk=0,yat=0,hiz=0,g=0,z=0;
  bool basladi=false,filtre=false;
  uint32_t son=0,uyanma=0;
  uint8_t onceki[14]={};
  uint32_t degisti=0;
  // 0 güncel, 1 uyanıyor, 2 yanıt yok, 3 kimlik, 4 aktarım,
  // 5 donmuş veri, 6 geçersiz ivme, 7 hat düşük, 8 yanlış adres.
  uint8_t hata=1, kimlik=0;
  uint32_t deneme=0;
  bool tekrar(uint8_t kod, uint32_t t) {
    basladi=filtre=false;
    hata=kod;
    deneme=t;
    return false;
  }
  bool oku(int no, uint32_t t) {
    if(!basladi) {
      if(hata!=1 && t-deneme<350) return false;
      if(!hatHazir(no)) return tekrar(7,t);
      uint8_t kim=0;
      kimlik=0;
      if(!okuReg(no,0x75,&kim,1)) {
        bool farkli=okuReg(no,0x75,&kim,1,0x69) && (kim==0x68 || kim==0x70);
        kimlik=kim;
        return tekrar(farkli?8:2,t);
      }
      kimlik=kim;
      // WHO_AM_I ve I²C adresi farklı kavramlardır.
      // 0x68 = MPU6050, 0x70 = MPU6500 uyumlu. İkisi de 0x68 adresinde.
      if(kim!=0x68 && kim!=0x70) return tekrar(3,t);
      // Uyandır, alçak geçiren filtre, 100 Hz, ±250 °/s, ±2 g.
      if(!yazReg(no,0x6B,1)||!yazReg(no,0x1A,4)||!yazReg(no,0x19,9)||
         !yazReg(no,0x1B,0)||!yazReg(no,0x1C,0)) return tekrar(4,t);
      if(kim==0x70 && !yazReg(no,0x1D,4)) return tekrar(4,t);
      // Ölçekleri geri oku. Yanlış ölçekle açı hesaplama.
      uint8_t cfg[5]={};
      if(!okuReg(no,0x19,cfg,kim==0x70?5:4) || cfg[0]!=9 || (cfg[1]&7)!=4 ||
         (cfg[2]&0x18) || (cfg[3]&0x18) || (kim==0x70 && (cfg[4]&15)!=4))
        return tekrar(4,t);
      uyanma=t; basladi=true; filtre=false; hata=1;
      return false;
    }
    if(t-uyanma<100) return false;
    uint8_t d[14];
    if(!okuReg(no,0x3B,d,14)) return tekrar(4,t);
    if(!filtre || memcmp(d,onceki,14)) {memcpy(onceki,d,14);degisti=t;}
    if(t-degisti>200) return tekrar(5,t);
    float x=sayi(d)/16384.f, y=sayi(d+2)/16384.f;
    z=sayi(d+4)/16384.f;
    float gx=sayi(d+8)/131.f,gy=sayi(d+10)/131.f,gz=sayi(d+12)/131.f;
    g=sqrtf(x*x+y*y+z*z); hiz=sqrtf(gx*gx+gy*gy+gz*gz);
    if(g<0.15f || g>2.5f){filtre=false; hata=6; return false;}
    V olcum=V{x,y,z}.birim();
    float dt=(t-son)*.001f;
    if(!filtre || dt>.1f){yon=olcum; filtre=true;}
    else {
      V w=V{gx,gy,gz}*0.017453293f;
      V tahmin=(yon+yon.capraz(w)*dt).birim();
      float k=(fabsf(g-1)<.16f)?dt/(.115f+dt):.01f;
      yon=(tahmin*(1-k)+olcum*k).birim();
    }
    buk=-atan2f(yon.y,yon.z)*57.29578f;
    yat=-atan2f(yon.x,hypotf(yon.y,yon.z))*57.29578f;
    son=t; hata=0;
    return true;
  }
};

struct Poz {V v[3];};
struct Ayar {
  uint32_t surum=0;
  Poz acik={}, kapali={};
  bool duz() const {
    if(surum!=0x27D30301) return false;
    for(auto v:acik.v) if(!(fabsf(v.boy()-1)<.01f))return false;
    return fabsf(acik.v[0].x)<.96f;
  }
  bool uygun() const {
    if(!duz()) return false;
    for(auto v:kapali.v) if(!(fabsf(v.boy()-1)<.01f))return false;
    if(aci(acik.v[0],kapali.v[0])>12) return false;
    for(int i=1;i<=2;++i) {
      float d=aci(acik.v[i],kapali.v[i]);
      // Eldivenin tam yumruğu işarette ~146°, ortada ~132° ölçüldü.
      // 180°'ye yaklaşırken bükülme ekseni belirsizleşir.
      if(!(d>=35 && d<=165))return false;
    }
    return true;
  }
};
// Eksen ayrı tutulur. Eski masa ve yumruk kaydı aynı biçimde okunur.
struct Eksen { Poz acik; V yon; };
struct Kalibrasyon {
  V asagi={};
  bool yonVar() const { return fabsf(asagi.boy()-1)<.01f; }
  bool yonKaydet(V v){
    Preferences h;
    if(!h.begin("eldiven27v",false))return false;
    Eksen a={kullan.acik,v},kontrol={};
    bool ok=h.putBytes("asagi",&a,sizeof(a))==sizeof(a) &&
      h.getBytes("asagi",&kontrol,sizeof(a))==sizeof(a) &&
      memcmp(&a,&kontrol,sizeof(a))==0;
    h.end();
    if(ok)asagi=v;
    return ok;
  }
  Ayar kullan={};
  Poz toplam={},ilk={};
  uint32_t bas=0;
  uint16_t adet=0;
  uint8_t durum=KAL_YOK,kalan=0;
  bool ikisi=false;
  uint8_t kayitDurumu(){return kullan.uygun()?HAZIR:(kullan.duz()?DUZ_OK:KAL_YOK);}
  void yukle(){
    Preferences h;
    if(h.begin("eldiven27v",true)){
      if(h.getBytesLength("poz")==sizeof(Ayar)) h.getBytes("poz",&kullan,sizeof(Ayar));
      Eksen d={};
      if(kullan.duz() && h.getBytesLength("asagi")==sizeof(d) &&
         h.getBytes("asagi",&d,sizeof(d))==sizeof(d) &&
         memcmp(&kullan.acik,&d.acik,sizeof(Poz))==0 &&
         fabsf(d.yon.dot(kullan.acik.v[0]))<.01f) asagi=d.yon;
      h.end();
    }
    durum=kayitDurumu();
  }
  void gec(uint8_t s,uint32_t t){durum=s;bas=t;adet=0;toplam={};kalan=0;}
  void basla(int c,uint32_t t){
    ikisi=c=='K';
    if((c=='B' || c=='D') && !kullan.duz()){gec(HATA,t);return;}
    gec(c=='D'?YON_HAZIR:(c=='B'?BUK_HAZIR:AC_HAZIR),t);
  }
  void iptal(uint32_t t){gec(kayitDurumu(),t);}
  bool kaydet(const Ayar &a){
    Preferences h;
    if(!h.begin("eldiven27v",false))return false;
    Ayar test={};
    bool ok=h.putBytes("poz",&a,sizeof(a))==sizeof(a) &&
      h.getBytes("poz",&test,sizeof(test))==sizeof(test) &&
      memcmp(&test,&a,sizeof(a))==0;
    h.end();
    if(ok)kullan=a;
    return ok;
  }
  void isle(uint32_t t,Poz p,bool sabit){
    if((durum<AC_HAZIR || durum>BUK_OLC) && durum!=YON_HAZIR && durum!=YON_OLC)return;
    if(durum==AC_HAZIR || durum==BUK_HAZIR || durum==YON_HAZIR){
      if(t-bas>=5000)gec(durum+1,t);
      else kalan=(5000-(t-bas)+999)/1000;
      return;
    }
    if(!sabit){gec(HATA,t);return;}
    if(!adet)ilk=p;
    for(int j=0;j<3;j++){
      if(aci(p.v[j],ilk.v[j])>4.5f){gec(HATA,t);return;}
      toplam.v[j]=toplam.v[j]+p.v[j];
    }
    ++adet;
    if(t-bas<1250)return;
    if(adet<45){gec(HATA,t);return;}
    for(auto &v:toplam.v)v=v.birim();
    if(durum==YON_OLC){
      V n=kullan.acik.v[0];
      float d=aci(n,toplam.v[0]);
      if(d<20 || d>55){gec(HATA,t);return;}
      for(int j=1;j<3;j++){
        if(fabsf(aci(kullan.acik.v[j],toplam.v[j])-d)>15){gec(HATA,t);return;}
      }
      bool ok=yonKaydet(toplam.v[0].teget(n));
      gec(ok?kayitDurumu():uint8_t(KAYIT_HATA),t);
      return;
    }
    bool ac=durum==AC_OLC;
    Ayar yeni=ac?Ayar{}:kullan;
    yeni.surum=0x27D30301;
    if(ac)yeni.acik=toplam;else yeni.kapali=toplam;
    if(ac?!yeni.duz():!yeni.uygun()){gec(HATA,t);return;}
    if(!kaydet(yeni)){gec(KAYIT_HATA,t);return;}
    if(ac)asagi={};
    gec(ac?(ikisi?BUK_HAZIR:DUZ_OK):HAZIR,t);
  }
};
