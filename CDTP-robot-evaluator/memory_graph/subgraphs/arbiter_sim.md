# Alt-Graf: Otomatik Hakem Motoru ve 60 Hz Simülasyon (`arbiter_sim`)

> **Kapsam:** `rust_core/src/arbiter.rs`, `rust_core/src/simulation.rs`, `rust_core/src/constants.rs`, `lib/microservices/mission_arbiter_service/mission_arbiter_microservice.dart`, `lib/services/robot_simulation_engine.dart`, `lib/services/mission_evaluator_service.dart`, `lib/models/mission_type.dart`, `lib/models/robot_state.dart`, `lib/models/test_result.dart`.

---

## Lokal Bağlantı Grafı

```mermaid
flowchart LR
    SIM_D["RobotSimulationEngine (16ms timer)"] -->|simStep(0.016, emitTelemetry=step%62==0)| SIM_R["simulation.rs (60Hz Ters Sarkaç)"]
    SIM_R -->|~1Hz RobotTelemetry| FFI["ffi.rs::process_incoming_telemetry"]
    FFI -->|evaluate_tick| ARB_R["arbiter.rs (MissionArbiter)"]
    VIS["vision.rs::process_camera_frame"] -->|on_vision_pose| ARB_R
    ARB_R -->|arbiter_progress & arbiter_results| ARB_D["MissionArbiterMicroservice"]
```

---

## Görev 1–4 Otomatik Hakem Kuralları (`rust_core/src/arbiter.rs`)

| Görev | Kod | Başarı (PASS) Kriterleri (Her Biri 5 Puan) | Denetim Düzeltmesi |
|---|---|---|---|
| **Görev 1** | `GÖREV_1` | 1.1 Kesintisiz `>= 30.0 s` statik denge (`\|pitch\| < 15°`); 1.2 İleri `0.8–1.2 m` + `>= 3.0 s` durma; 1.3 Başlangıca geri dönüş (`<= 0.35 m` / ters vektör `>= 0.8 m`) + `>= 3.0 s` durma; 1.4 `+10°` ve `-10°` iki yönlü darbeden `<= 10.0 s` toparlanma | #6: Hareket olursa 1.1 sayacı sıfırlanır; 1.3 yalnız skaler mesafe değil geri dönüş projeksiyonu ister |
| **Görev 2** | `GÖREV_2` | 4 hareket komutu (`CMD_FORWARD`, `CMD_BACKWARD`, `CMD_LEFT`, `CMD_RIGHT`) + duruş; her biri için `<= 2.0 s` fiziksel tepki, doğru işaret yönü, `0.4–0.7 m` adım / `90° ± 20°` dönüş | #5: Canlı modda manuel komut barı UI'da gizli; tek komutla geçme engellendi; testten önceki `last_command` etiketi yok sayılır |
| **Görev 3** | `GÖREV_3` | Dock (`r <= 0.30 m` & `\|açı\| <= 45°`) girişinde `<= 5.0 s` `CHG=1`; çekilince `<= 2.0 s` `CHG=0`; tekrar konunca `<= 5.0 s` `CHG=1`; canlıda kamera + dock kaydı şart (`missingPreparation`); `CHG=1` iken etiket kaybı çıkış sayılmaz | #7: `CHG=0` ve `!inDock` olay sırası bağımsız eşleştirme |
| **Görev 4** | `GÖREV_4` | 4 bağımsız deneme (`4 × 5 = 20` puan): 5 sn bekleme → `0.8–1.2 m` ilerleme → dock & şarj; her durdurma = 1 deneme, 4 sonrası seri sıfırlanır | #8: `0.8–1.2 m` bandına girince adım geçer; yalnız `> 1.5 m` aşırı taşmada kalıcı fail |

---

## Senkron Sabitler (`constants.rs` ↔ `app_constants.dart`)
- `TELEMETRY_INTERVAL_MS = 1000`, `MAX_DISCONNECT_TOLERANCE_MS = 2000`
- `STATIC_BALANCE_TARGET_SECONDS = 30.0`, `DISTANCE_MIN_METERS = 0.8`, `DISTANCE_MAX_METERS = 1.2`, `STOP_VERIFICATION_MIN_SECONDS = 3.0`
- `MAX_PITCH_FAIL_DEG = 15.0`, `RECOVERY_IMPULSE_DEG = 10.0`, `RECOVERY_MAX_SECONDS = 10.0`
- `COMMAND_RESPONSE_MAX_SECONDS = 2.0`, `CHARGE_DETECT_MAX_SECONDS = 5.0`, `CHARGE_OFF_MAX_SECONDS = 2.0`
- `DOCK_RADIUS_METERS = 0.30`, `DOCK_HALF_CONE_DEG = 45.0` (`90°` koni), `MAX_ALLOWED_VOLTAGE = 24.0`
