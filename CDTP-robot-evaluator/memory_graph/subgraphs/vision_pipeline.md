# Alt-Graf: Kamera ve AprilTag Görüntü İşleme Hattı (`vision_pipeline`)

> **Kapsam:** `lib/widgets/live_camera_panel.dart`, `lib/services/aruco_camera_tracker.dart`, `lib/services/camera_service.dart`, `lib/microservices/vision_tracking_service/vision_tracking_microservice.dart`, `rust_core/src/vision.rs`.

---

## Lokal Bağlantı Grafı

```mermaid
flowchart LR
    LCP["LiveCameraPanel (Overlay + Tap-to-Focus + Odak Kilidi)"] --> ACT["ArucoCameraTracker (720p, YUV420/BGRA8888)"]
    ACT -->|processCameraFrame| FFI["robot_core_vision_process_frame"]
    FFI --> VAT["AprilTagVisionTracker (kornia-apriltag Tag36H11 ID:0)"]
    VAT -->|4 köşe -> 3x3 H_origin_inv| POSE["VisionPoseEstimate (worldX, worldY, headingDeg, displacement)"]
    POSE -->|on_vision_pose| ARB["MissionArbiter"]
    ACT -->|emitExternalPose| VTM["VisionTrackingMicroservice (poseStream)"]
    VTM --> LCP
```

---

## Düğümler ve Sorumluluklar

| Düğüm ID | Dosya | Ana Semboller | Kritik Değişmezler |
|---|---|---|---|
| `dart:widget/live_camera_panel` | `lib/widgets/live_camera_panel.dart` | `LiveCameraPanel`, `_MarkerOverlayPainter` | `onTapDown` ile normalize `(0..1)` odaklama; "Odakla" & "Odağı kilitle"; kalibrasyon yalnız `isMarkerDetected` iken aktif |
| `dart:svc/aruco_camera_tracker` | `lib/services/aruco_camera_tracker.dart` | `ArucoCameraTracker` | `ResolutionPreset.high` (720p), sürekli `FocusMode.auto`, Android `yuv420` (`format=0`) / iOS `bgra8888` (`format=1`), `_processing` drop-frame kilidi |
| `dart:svc/camera_service` | `lib/services/camera_service.dart` | `MotionClassification`, `ICameraService` | 7 sınıf: `staticBalance`, `movingForward`, `movingBackward`, `turningRight`, `turningLeft`, `recovering`, `lost` |
| `dart:ms/vision_tracking` | `lib/microservices/vision_tracking_service/vision_tracking_microservice.dart` | `VisionSource`, `VisionPoseEstimate`, `VisionTrackingMicroservice` | `VisionSource.arucoCamera` (`apriltagCamera`) vs `telemetryDerived` ayrımı |
| `rust:vision` | `rust_core/src/vision.rs` | `AprilTagVisionTracker`, `VisionPoseEstimate`, `VisionFrameLogEntry` | `Tag36H11` ID `0` (`0.08 m`); 4 köşeden 8×8 Gauss eliminasyonu ile düzlemsel homografi `H` |

---

## Teknik Sözleşme & Matematik
1. **Düzlemsel Homografi (Denetim #1):** Sabit tripod açısındaki perspektif bozulmasını gidermek için başlangıç anında `H_origin_inv` kaydedilir; sonraki karelerde piksel merkezi zemin metre düzlemine `(world_x, world_y)` projekte edilir.
2. **Dock Koni Kontrolü (Denetim #7):** `calibrate_dock_at_current_position()` etiketin köşelerini piksel olarak kaydeder; orijin sıfırlanınca dock yeni düzlemde yeniden hesaplanır. Koni robotun boylamasına ekseninde aranır. `in_docking_cone = (r <= 0.30 m) && (|açı| <= 45°)` (toplam `90°` koni).
3. **Oturum Kare Logları (Denetim #10):** `arbiterStart` `start_recording(..., clear_previous = false)` çağırır; görevler arasında kayıtlar korunur, yalnız `clear_logs` veya oturum temizleme ile silinir.
4. **Etiket Yönü:** `kornia` `quad.corners` dönüş bilgisini taşımaz; köşeler `homography_project(±1, ±1)` ile alınır. Etiketin robota montaj açısı (90° katı) düz sürüşte `learn_mount_offset` ile öğrenilir.
5. **Telefon Tutuşu:** Hesaplar etikete göredir; yatay, ters yatay ve dikey tutuşta aynıdır. Kalibrasyondan sonra telefon oynatılmamalıdır. Çerçeve çizimi `previewRotation` kullanır.
6. **Yaw İşareti:** Telemetride pozitif = SOL (firmware), görüntü ekseninde pozitif = SAĞ; dönüşüm `sync_with_telemetry` içindedir.
7. **Adlandırma:** Dosya/sınıf adlarındaki `aruco` tarihseldir; kod ve config `AprilTag Tag36H11 ID:0` kullanır.
8. **Telemetri Sıfır Noktası:** Kamera kapalıyken mesafe canlı modda 0 m'den, uygulama içi simülasyonda `SIM_START_X = 0.15` m'den ölçülür; `ffi.rs::set_mode` mod değişince ayarlar, kullanıcının "başlangıç" ayarı yeniden bağlanınca korunur.
