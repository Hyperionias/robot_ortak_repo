#pragma once
// Paketteki açılar 0,1° birimindedir. 500 tam olarak 50,0° demektir.
// 30° normal hareketi eldiven hesaplar. Alıcı öncelik kararını aşağıda verir.
struct YonKarari {
  uint8_t komut;
  bool izin;
  bool oncelikli;
};

constexpr YonKarari yonSec(bool gecerli,bool yumruk,int isaret,int orta,int egim,
                           bool normalIzin,uint8_t normalKomut){
  if(!gecerli || yumruk)return {DUR,false,false};
  // Parmaklar bilekten önce gelir. İkisi de 50° ise büyük açı seçilir.
  // Tam eşitlikte işaret parmağı önceliklidir.
  if(isaret>=500 || orta>=500){
    if(isaret>=orta)return {SOL,true,true};
    return {SAG,true,true};
  }
  if(egim>=500 && egim<=900)return {ILERI,true,true};
  if(egim<=-500 && egim>=-900)return {GERI,true,true};
  if(!normalIzin)return {DUR,false,false};
  return {normalKomut,true,false};
}

