# Alt-Graf: Flutter UI, Tema, Sabitler ve Ekranlar (`flutter_ui`)

> **Kapsam:** `lib/main.dart`, `lib/core/*`, 4 ekran (`lib/views/*`), 7 genel UI widget'ı (`lib/widgets/*`, `live_camera_panel.dart` hariç) ve `test/widget_test.dart`.

---

## Lokal Bağlantı Grafı

```mermaid
flowchart LR
    MAIN["main.dart (RobotEvaluatorApp)"] --> HOME["home_screen.dart (3 Sekme)"]
    HOME -->|Tab 0 Kart / Push| MON["test_monitor_screen.dart"]
    HOME -->|Tab 1| SIM["robot_simulation_screen.dart"]
    HOME -->|Tab 2| REP["report_screen.dart"]
    HOME --> DLG["robot_connection_dialog.dart"]
    MON --> LCP["live_camera_panel.dart"]
    MON --> CV["camera_view_widget.dart"]
    MON --> LTC["live_telemetry_chart_widget.dart"]
    MON --> PG["pitch_gauge_widget.dart"]
    MON --> BAT["battery_indicator_widget.dart"]
    MON --> SB["status_badge_widget.dart"]
    SIM --> CANVAS["robot_simulation_canvas.dart"]
```

---

## Düğümler ve Sorumluluklar

| Düğüm ID | Dosya | Ana Semboller | Kritik Değişmezler / Notlar |
|---|---|---|---|
| `dart:main` | `lib/main.dart` | `main`, `RobotEvaluatorApp` | `AppTheme.darkTheme`, `HomeScreen` açılışı |
| `dart:core/app_constants` | `lib/core/app_constants.dart` | `AppConstants` | `rust_core/src/constants.rs` ile senkron (`arucoMarkerId=0`, `8.0 cm`, `1000 ms`, `2000 ms`) |
| `dart:core/app_exceptions` | `lib/core/app_exceptions.dart` | `AppException`, `ConnectionTimeoutException`, ... | `TIMEOUT_2000MS`, `CORRUPTED_PACKET`, `RULE_VIOLATION` |
| `dart:core/app_theme` | `lib/core/app_theme.dart` | `AppTheme` | Koyu Material 3 (`#1E202B`, `#00ADB5`, `#2EC4B6`, `#E71D36`) |
| `dart:view/home_screen` | `lib/views/home_screen.dart` | `HomeScreen` | Alt navigasyon: 0=Hakem & Robot, 1=Simülasyon, 2=Raporlar |
| `dart:view/test_monitor_screen` | `lib/views/test_monitor_screen.dart` | `TestMonitorScreen` | Bağlı değilken test yasak; test başlayana kadar açılan görevin `checklistPreview` listesi gösterilir; canlıda G3 kamera + dock kaydı ister, dock yalnız `CHG=1` iken kaydedilir; canlıda G2 manuel butonları gizli; `dispose()` kamera+hakemi durdurur |
| `dart:view/robot_simulation_screen` | `lib/views/robot_simulation_screen.dart` | `RobotSimulationScreen` | W-A-S-D klavye + dokunmatik kontrol; sanal köprü bağlıysa çıkışta motor durdurulmaz |
| `dart:view/report_screen` | `lib/views/report_screen.dart` | `ReportScreen` | Gerçek/Simülasyon izole sekmesi; bozuk dosya uyarısı; `.pdf + .signed.json` paylaşım |
| `dart:widget/battery_indicator` | `lib/widgets/battery_indicator_widget.dart` | `BatteryIndicatorWidget` | Pil %, Volt (V) ve donanımsal `CHG` durumu |
| `dart:widget/camera_view` | `lib/widgets/camera_view_widget.dart` | `CameraViewWidget` | `0.8–1.2 m` kabul bandı ve `30 cm` dock konisi çizimi |
| `dart:widget/live_telemetry_chart` | `lib/widgets/live_telemetry_chart_widget.dart` | `LiveTelemetryChartWidget` | Son 30 `pitch` örneği zaman serisi |
| `dart:widget/pitch_gauge` | `lib/widgets/pitch_gauge_widget.dart` | `PitchGaugeWidget` | `|pitch| >= 15°` kritik devrilme uyarısı |
| `dart:widget/robot_connection_dialog` | `lib/widgets/robot_connection_dialog.dart` | `showRobotConnectionDialog` | IP (`192.168.4.1`), Port (`8080`), Protokol (`WS/WSS/UDP/TCP`) |
| `dart:widget/robot_simulation_canvas` | `lib/widgets/robot_simulation_canvas.dart` | `SimulationViewMode`, `RobotSimulationCanvas` | Çok perspektifli 2D/izometrik/üstten çizim |
| `dart:widget/status_badge` | `lib/widgets/status_badge_widget.dart` | `StatusBadgeWidget` | Bağlantı + robot durum rozeti |
| `test:widget` | `test/widget_test.dart` | `main` | 340 px dar ekran `RenderFlex overflow` ve bağlantısız test engeli kontrolleri |

---

## Kurallar
- 340 px genişlikte `RenderFlex overflow` oluşmamalıdır (`test/widget_test.dart` doğrular).
- `TestMonitorScreen` içinde yeni stream/controller eklenirse `dispose()` temizliği zorunludur.
