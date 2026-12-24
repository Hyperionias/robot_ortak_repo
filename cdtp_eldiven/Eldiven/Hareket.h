#pragma once
// Girişler 0,1 derece cinsindedir. Örneğin 300 = 30,0 derece.
// 3 IMU: el sırtı eğimi ileri/geri, işaret sol, orta sağ.
struct Karar {
  static constexpr int ESIK=300;
  bool izin=false, yataySay=false;
  uint32_t acikAn=0, adayAn=0;
  uint8_t aday=DUR, aktif=DUR;
  void kilitle(){ izin=false; yataySay=false; aday=aktif=DUR; }

  uint8_t hesapla(uint32_t t,bool gecerli,int yat,int eg,int isaret,int orta,
                  bool yumruk,bool hizli=false){
    const int x=yat<0?-yat:yat, y=eg<0?-eg:eg;
    const bool sol=isaret>=ESIK, sag=orta>=ESIK;
    if(!gecerli || yumruk || x>=900 || y>=900){
      kilitle();return DUR;
    }
    // Açılış, yumruk ve sinyal kaybından sonra açık ve düz el aranır.
    if(!hizli && !sol && !sag && x<=120 && y<=120){
      if(!yataySay){yataySay=true;acikAn=t;}
      if(t-acikAn>=200)izin=true;
      aday=aktif=DUR;return DUR;
    }
    yataySay=false;
    uint8_t yeni=DUR;
    if(izin && !hizli){
      // İki parmak birden ya da parmak ve eğim birlikte eşiği geçerse DUR.
      if(y<ESIK && sol!=sag) yeni=sol?SOL:SAG;
      if(!sol && !sag && y>=ESIK && y-x>=80) yeni=eg>0?ILERI:GERI;
    }
    // Yeni komut 160 ms boyunca kararlı olmalı. Eşik altına inilince hemen dur.
    if(yeni!=aday){aday=yeni;adayAn=t;aktif=DUR;}
    if(yeni==DUR){aktif=DUR;return DUR;}
    if(t-adayAn>=160)aktif=yeni;
    return aktif;
  }
};

