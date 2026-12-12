# Alt-Graf: İletişim, OWASP Güvenlik ve 1 Hz Telemetri (`comms_security`)

> **Kapsam:** `rust_core/src/transport.rs`, `rust_core/src/security.rs`, `rust_core/src/telemetry.rs`, `lib/models/robot_telemetry.dart`, `lib/services/telemetry_service.dart`, `protocol.json`, `config/microservices_config.json`.

---

## Lokal Bağlantı Grafı

```mermaid
flowchart LR
    ROBOT["Robot ESP32 (WS/WSS/TCP/UDP)"] -->|Ham çerçeve| TRN["transport.rs (HardwareTransport)"]
    TRN -->|validate_and_parse_incoming_frame| SEC["security.rs (OwaspSecurityGuard)"]
    SEC -->|RobotTelemetry| FFI["ffi.rs::poll_tick"]
    FFI -->|ingest| TEL["telemetry.rs (TelemetryStateService)"]
    TEL -->|">2000ms -> TimeoutAlert"| ARB["arbiter.rs::notify_connection_timeout_violation"]
    FFI -->|create_secure_command_envelope| SEC
    SEC -->|ACK/NACK 2x450ms| TRN
```

---

## Düğümler ve Sorumluluklar

| Düğüm ID | Dosya | Ana Semboller | Kritik Değişmezler |
|---|---|---|---|
| `rust:transport` | `rust_core/src/transport.rs` | `HardwareTransport`, `TransportEvent`, `TransportLinkMetrics` | Tüm protokollerde kullanıcının seçtiği port kullanılır; TCP `BufReader::read_line`; UDP ilk geçerli telemetri/PONG gelene kadar `Connecting` kalır |
| `rust:security` | `rust_core/src/security.rs` | `OwaspSecurityGuard`, `TokenBucketRateLimiter`, `ApiGatewayAuditRecord` | `require_hmac=true` iken imzasız paket reddedilir; HMAC-SHA256 + JWT + monotonic `packet_id` + nonce (`5000 ms` replay penceresi) |
| `rust:telemetry` | `rust_core/src/telemetry.rs` | `TelemetryStateService`, `TelemetryAnalyticsSnapshot` | `t_now - t_last > 2000 ms` olduğunda Watchdog `TimeoutAlert` tetikler |
| `dart:models/robot_telemetry` | `lib/models/robot_telemetry.dart` | `RobotTelemetry`, `TelemetryValidationResult` | `snake_case` + `camelCase` uyumu, CRC16-Modbus hesabı, `maxAllowedVoltage = 24.0 V` |
| `dart:svc/telemetry_service` | `lib/services/telemetry_service.dart` | `TelemetryConnectionStatus`, `ITelemetryService` | `disconnected`, `connecting`, `connected`, `timeoutAlert` |
| `cfg:protocol` | `protocol.json` | `RobotTelemetryAndCommandProtocol` | 1 Hz, 500 ms heartbeat, 2000 ms timeout; *DRIFT: Ö4.2 hâlâ ArUco ID:42 yazar* |
| `cfg:microservices_config` | `config/microservices_config.json` | — | Statik referans; çalışma zamanında yüklenmiyor |

---

## Kritik Kurallar (Ö4.1)
- **Heartbeat & Yeniden Bağlanma:** 500 ms `PING`/`PONG` RTT ölçümü, üstel geri çekilme (Exponential Backoff + Jitter) ve `packet_id` kayıp/bozuk paket sayacı.
- **2 Saniye Kuralı:** `poll_tick()` her 250 ms'de bir `telemetry_state.check_watchdog(None)` kontrolü yapar; kopma `> 2000 ms` olursa bağlantı `TimeoutAlert` olur ve aktif görev derhal başarısız sayılır.
- **Açık İş:** Gerçek robot firmware ekibiyle CRC/HMAC ve `ACK`/`PONG` çerçeve biçiminin sahada kilitlenmesi bekleniyor.
