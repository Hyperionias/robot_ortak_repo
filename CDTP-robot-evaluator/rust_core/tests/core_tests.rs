use std::f64::consts::PI;
use std::io::Write;
use std::net::{TcpListener, UdpSocket as StdUdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use kornia_apriltag::family::TagFamily;
use serde_json::{Map, Value};

use robot_core::arbiter::MissionArbiter;
use robot_core::ffi::{ConnectionMode, RobotCoreEngine};
use robot_core::models::{
    EvaluationReport, MissionType, MotionClassification, RobotState, RobotTelemetry, TestResult, WifiTransportProtocol,
};
use robot_core::report::AuditReportVault;
use robot_core::security::OwaspSecurityGuard;
use robot_core::telemetry::TelemetryStateService;
use robot_core::transport::{
    build_tls13_client_config, HardwareTransport, ReconnectConfig, TransportEvent, EMPTY_SHA256_HEX,
};
use robot_core::vision::{AprilTagVisionTracker, Point2D, VisionPoseEstimate};

fn render_tag36h11_image(
    tag_id: usize,
    width: usize,
    height: usize,
    offset_x: usize,
    offset_y: usize,
    cell_px: usize,
) -> Vec<u8> {
    let fam = TagFamily::tag36_h11().unwrap();
    let code = fam.code_data[tag_id];
    // Tag36H11 total_width = 10 (1 quiet white border + 8x8 black/data + 1 quiet white border)
    let mut grid = [[255u8; 10]; 10];
    for r in 1..=8 {
        for c in 1..=8 {
            grid[r][c] = 0;
        }
    }
    for i in 0..fam.nbits {
        let bit_pos = fam.nbits - 1 - i;
        let is_white = ((code >> bit_pos) & 1) != 0;
        let gx = (fam.bit_x[i] as isize + 1) as usize;
        let gy = (fam.bit_y[i] as isize + 1) as usize;
        grid[gy][gx] = if is_white { 255 } else { 0 };
    }

    let mut img = vec![235u8; width * height];
    for gy in 0..10 {
        for gx in 0..10 {
            let val = grid[gy][gx];
            for py in 0..cell_px {
                for px in 0..cell_px {
                    let y = offset_y + gy * cell_px + py;
                    let x = offset_x + gx * cell_px + px;
                    if x < width && y < height {
                        img[y * width + x] = val;
                    }
                }
            }
        }
    }
    img
}

fn marker_corners(cx: f64, cy: f64, side: f64, deg: f64) -> Vec<Point2D> {
    let h = side / 2.0;
    let r = deg * PI / 180.0;
    let rot = |x: f64, y: f64| Point2D {
        x: cx + x * r.cos() - y * r.sin(),
        y: cy + x * r.sin() + y * r.cos(),
    };
    vec![rot(-h, -h), rot(h, -h), rot(h, h), rot(-h, h)]
}

fn tel(ms: i64, pitch: f64, state: RobotState, dist: f64) -> RobotTelemetry {
    RobotTelemetry {
        timestamp_ms: ms,
        packet_id: ms / 1000,
        pitch_deg: pitch,
        roll_deg: 0.0,
        yaw_deg: 0.0,
        battery_pct: 85,
        battery_voltage_v: 12.1,
        is_charging: false,
        hardware_chg_pin: 0,
        robot_state: state,
        last_command: None,
        command_latency_ms: None,
        distance_traveled_m: dist,
        crc: None,
    }
}

#[test]
fn test_1_kornia_apriltag_real_detection_and_homography() {
    let mut tracker = AprilTagVisionTracker::new();
    tracker.target_tag_id = 0;

    // 640x480 gri görüntü üzerinde gerçek Tag36H11 (ID 0) üret ve tespit et
    let gray1 = render_tag36h11_image(0, 640, 480, 100, 180, 12);
    let p1 = tracker.process_gray_frame(&gray1, 640, 480, Some(1000)).unwrap();
    assert!(p1.is_marker_detected, "Tag36H11 ID=0 tespit edilmeli");
    assert_eq!(p1.marker_id, 0);
    assert!(p1.displacement_meters < 0.02);

    // 10 hücre * 12 px = 120 px dış kenar, siyah sınır 8*12 = 96 px -> ~0.08 m / 96 px = 0.000833 m/px
    // 120 px sağa kayma ≈ 0.10 m (homografi veya ölçekle)
    let gray2 = render_tag36h11_image(0, 640, 480, 220, 180, 12);
    let p2 = tracker.process_gray_frame(&gray2, 640, 480, Some(1100)).unwrap();
    assert!(p2.is_marker_detected);
    assert!(
        (p2.displacement_meters - 0.10).abs() < 0.015,
        "Beklenen ~0.10m, ölçülen {}",
        p2.displacement_meters
    );
}

#[test]
fn test_2_perspective_homography_under_tilted_tripod() {
    let mut tracker = AprilTagVisionTracker::new();
    // Eğik tripod perspektifi simülasyonu: yamuk (trapez) 4 köşe (üst kenar daha dar)
    let start_corners = vec![
        Point2D { x: 184.0, y: 205.0 },
        Point2D { x: 256.0, y: 205.0 },
        Point2D { x: 264.0, y: 275.0 },
        Point2D { x: 176.0, y: 275.0 },
    ];
    let p0 = tracker.process_marker_detection(true, 0, start_corners, 640.0, 480.0, Some(1000));
    assert!(p0.displacement_meters < 0.01);

    // 10x daha uzakta kaydırılmış merkez (1.0m eşdeğeri): ortalama kenar ~80px -> 80px = 0.08m => 1000px = 1.0m
    let moved_corners = vec![
        Point2D { x: 1184.0, y: 205.0 },
        Point2D { x: 1256.0, y: 205.0 },
        Point2D { x: 1264.0, y: 275.0 },
        Point2D { x: 1176.0, y: 275.0 },
    ];
    let p1 = tracker.process_marker_detection(true, 0, moved_corners, 640.0, 480.0, Some(2000));
    assert!(
        (0.8..=1.2).contains(&p1.displacement_meters),
        "Homografi eğik kamerada 1.0m civarı ölçmeli: {}",
        p1.displacement_meters
    );
}

#[test]
fn test_3_dock_90_deg_cone_and_motion_classes() {
    let mut tracker = AprilTagVisionTracker::new();
    tracker.process_marker_detection(
        true,
        0,
        marker_corners(100.0, 240.0, 80.0, 0.0),
        640.0,
        480.0,
        Some(1000),
    );
    assert!(tracker.calibrate_dock_at_current_position());

    // Koninin içinde: +200 px (0.20 m) ileri yönde -> r=0.20 <= 0.30, açı=0° <= 45°
    let inside = tracker.process_marker_detection(
        true,
        0,
        marker_corners(300.0, 240.0, 80.0, 0.0),
        640.0,
        480.0,
        Some(1100),
    );
    assert!(inside.in_docking_cone);

    // Yandan (90° dışında): +200 px Y yönünde -> r=0.20 <= 0.30 AMA açı=90° > 45°! (Denetim #7 düzeltmesi)
    let side = tracker.process_marker_detection(
        true,
        0,
        marker_corners(100.0, 440.0, 80.0, 0.0),
        640.0,
        480.0,
        Some(1200),
    );
    assert!(
        !side.in_docking_cone,
        "90° koni açısı dışındaki yan yaklaşma reddedilmeli"
    );

    // YUV420 stride & BGRA8888 dönüştürme
    let y = vec![1, 2, 3, 99, 4, 5, 6, 99];
    assert_eq!(
        AprilTagVisionTracker::extract_gray(&y, 3, 2, 4, 0).unwrap(),
        vec![1, 2, 3, 4, 5, 6]
    );
    let bgra = vec![0, 0, 255, 255, 0, 255, 0, 255]; // Kırmızı ve Yeşil
    let g_bgra = AprilTagVisionTracker::extract_gray(&bgra, 2, 1, 8, 1).unwrap();
    assert!(g_bgra[0] > 70 && g_bgra[1] > 140);
}

#[test]
fn test_4_security_strict_hmac_and_replay_protection() {
    let mut guard = OwaspSecurityGuard::new(Some("TEST_SECRET_2026".into()), true);
    let token = guard.issue_session_token("C1", "REFEREE", 60_000);
    assert!(guard.verify_session_token(&token, None));
    assert!(!guard.verify_session_token(&format!("{token}x"), None));

    // Denetim #9: `hmac` alanı çıkarılmış paket strict modda reddedilmeli
    let unsigned = r#"{"timestamp_ms":1000,"packet_id":1,"pitch_deg":1.0}"#;
    assert!(
        guard
            .validate_and_parse_incoming_frame(unsigned, false, false)
            .is_err(),
        "HMAC alanı olmayan paket reddedilmeli"
    );

    let mut m = Map::new();
    m.insert("timestamp_ms".into(), Value::from(1000));
    m.insert("packet_id".into(), Value::from(1));
    m.insert("pitch_deg".into(), Value::from(1.0));
    m.insert("nonce".into(), Value::from("nonce_abc"));
    let h = guard.sign_json_map(&m);
    m.insert("hmac".into(), Value::from(h));
    let signed = Value::Object(m).to_string();

    assert!(guard
        .validate_and_parse_incoming_frame(&signed, false, false)
        .is_ok());
    // Replay aynı nonce reddedilir
    assert!(guard
        .validate_and_parse_incoming_frame(&signed, false, false)
        .is_err());
}

#[test]
fn test_5_transport_tcp_split_chunks_and_udp_port() {
    // 1. TCP iki parça halinde gelen JSON çerçevesi bozulmadan birleştirilmeli (Denetim #4)
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let pkt = r#"{"timestamp_ms":1730386800000,"packet_id":7,"pitch_deg":1.2,"battery_pct":90,"battery_voltage_v":12.1,"is_charging":false,"hardware_chg_pin":0,"robot_state":"BALANCING"}"#;
        let mid = pkt.len() / 2;
        stream.write_all(pkt[..mid].as_bytes()).unwrap();
        stream.flush().unwrap();
        thread::sleep(Duration::from_millis(40));
        stream.write_all(format!("{}\n", &pkt[mid..]).as_bytes()).unwrap();
        stream.flush().unwrap();
        thread::sleep(Duration::from_millis(150));
    });

    let sec = Arc::new(Mutex::new(OwaspSecurityGuard::new(None, false)));
    let transport = HardwareTransport::new(sec);
    assert!(transport
        .connect(WifiTransportProtocol::TcpSocket, "127.0.0.1".into(), port)
        .unwrap());

    let mut got_telemetry = false;
    for _ in 0..20 {
        for ev in transport.drain_events() {
            if let TransportEvent::Telemetry(t) = ev {
                assert_eq!(t.packet_id, 7);
                got_telemetry = true;
            }
        }
        if got_telemetry {
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    assert!(got_telemetry, "Bölünmüş TCP JSON çerçevesi okunmalı");
    transport.disconnect();
    handle.join().unwrap();

    // 2. UDP kapalı porta bağlandığında false dönmeli (sahte "connected" yok!)
    let unused_udp = StdUdpSocket::bind("127.0.0.1:0").unwrap();
    let dead_port = unused_udp.local_addr().unwrap().port();
    drop(unused_udp);
    let sec2 = Arc::new(Mutex::new(OwaspSecurityGuard::new(None, false)));
    let transport2 = HardwareTransport::new(sec2);
    let ok = transport2
        .connect(WifiTransportProtocol::UdpDatagram, "127.0.0.1".into(), dead_port)
        .unwrap();
    assert!(!ok, "Cevap vermeyen UDP portu bağlı sayılmamalı");
}

#[test]
fn test_6_arbiter_regressions_g1_g2_g3_g4() {
    let mut arbiter = MissionArbiter::new();

    // Görev 1 Denetim #6: ileri gidip geri dönmek yerine 2.0m'ye daha ileri giderse KALDI olmalı
    arbiter.start_mission(MissionType::StaticBalance, false);
    let mut t = 0i64;
    for _ in 0..30 {
        t += 1000;
        arbiter.evaluate_tick(&tel(t, 0.5, RobotState::Balancing, 0.0), None, 1.0, None);
    }
    t += 1000;
    arbiter.evaluate_tick(&tel(t, 2.0, RobotState::MovingForward, 1.0), None, 1.0, None);
    for _ in 0..4 {
        t += 1000;
        arbiter.evaluate_tick(&tel(t, 0.2, RobotState::Balancing, 1.0), None, 1.0, None);
    }
    // Geri dönmek yerine +1.0m daha ileri (2.0m)!
    t += 1000;
    arbiter.evaluate_tick(&tel(t, 2.0, RobotState::MovingForward, 2.0), None, 1.0, None);
    for _ in 0..4 {
        t += 1000;
        arbiter.evaluate_tick(&tel(t, 0.2, RobotState::Balancing, 2.0), None, 1.0, None);
    }
    t += 1000;
    arbiter.evaluate_tick(&tel(t, 9.5, RobotState::Recovering, 2.0), None, 1.0, None);
    t += 1000;
    arbiter.evaluate_tick(&tel(t, 0.5, RobotState::Balancing, 2.0), None, 1.0, None);
    t += 1000;
    arbiter.evaluate_tick(&tel(t, -9.5, RobotState::Recovering, 2.0), None, 1.0, None);
    t += 1000;
    arbiter.evaluate_tick(&tel(t, 0.5, RobotState::Balancing, 2.0), None, 1.0, None);
    let r1 = arbiter.stop_mission();
    assert!(!r1.is_passed, "İleri devam edip geri dönmeyen robot geçemez");

    // Görev 1 doğru geri dönüşle GEÇTİ
    arbiter.start_mission(MissionType::StaticBalance, false);
    let mut t = 0i64;
    for _ in 0..30 {
        t += 1000;
        arbiter.evaluate_tick(&tel(t, 0.5, RobotState::Balancing, 0.0), None, 1.0, None);
    }
    t += 1000;
    arbiter.evaluate_tick(&tel(t, 2.0, RobotState::MovingForward, 1.0), None, 1.0, None);
    for _ in 0..4 {
        t += 1000;
        arbiter.evaluate_tick(&tel(t, 0.2, RobotState::Balancing, 1.0), None, 1.0, None);
    }
    t += 1000;
    arbiter.evaluate_tick(&tel(t, -2.0, RobotState::MovingBackward, 0.0), None, 1.0, None);
    for _ in 0..4 {
        t += 1000;
        arbiter.evaluate_tick(&tel(t, 0.2, RobotState::Balancing, 0.0), None, 1.0, None);
    }
    t += 1000;
    arbiter.evaluate_tick(&tel(t, 9.5, RobotState::Recovering, 0.0), None, 1.0, None);
    t += 1000;
    arbiter.evaluate_tick(&tel(t, 0.5, RobotState::Balancing, 0.0), None, 1.0, None);
    t += 1000;
    arbiter.evaluate_tick(&tel(t, -9.5, RobotState::Recovering, 0.0), None, 1.0, None);
    t += 1000;
    arbiter.evaluate_tick(&tel(t, 0.5, RobotState::Balancing, 0.0), None, 1.0, None);
    let r1_ok = arbiter.stop_mission();
    assert!(r1_ok.is_passed, "G1 tam senaryo geçmeli: {}", r1_ok.summary_notes);

    // Görev 2 Denetim #5: İLERİ komutunda geri giderse geçemez
    arbiter.start_mission(MissionType::WearableControl, false);
    arbiter.register_wearable_command("CMD_FORWARD", Some(1000), 0.0, 0.0, 0.0, "Uygulama");
    arbiter.evaluate_tick(
        &tel(1800, -2.0, RobotState::MovingBackward, 0.55),
        None,
        1.0,
        Some(1800),
    );
    arbiter.evaluate_tick(
        &tel(2800, 0.2, RobotState::Balancing, 0.55),
        None,
        1.0,
        Some(2800),
    );
    assert!(!arbiter.stop_mission().is_passed);

    // Görev 4 Denetim #8: 1.05m bandına ulaştıktan sonra anlık 1.24m taşması denemeyi kilitlemez
    arbiter.start_mission(MissionType::IntegratedMission, true);
    for i in 1..=5 {
        arbiter.evaluate_tick(&tel(i * 1000, 0.4, RobotState::Balancing, 0.2), None, 1.0, None);
    }
    arbiter.evaluate_tick(&tel(6000, 1.5, RobotState::MovingForward, 1.05), None, 1.0, None);
    arbiter.evaluate_tick(&tel(7000, 1.5, RobotState::MovingForward, 1.24), None, 1.0, None);
    let mut dock_tel = tel(8000, 0.2, RobotState::Charging, 0.15);
    dock_tel.is_charging = true;
    dock_tel.hardware_chg_pin = 1;
    arbiter.evaluate_tick(&dock_tel, None, 1.0, None);
    let g4_res = arbiter.stop_mission();
    assert!(g4_res.is_passed, "G4 ufak taşmada geçmeli: {}", g4_res.summary_notes);
}

#[test]
fn test_7_report_ed25519_pdf_and_corrupted_file_detection() {
    let temp_dir = std::env::temp_dir().join(format!(
        "cdtp_rust_test_{}",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(1)
    ));
    let mut vault = AuditReportVault::new(Some(temp_dir.clone()), None).unwrap();

    let res = TestResult::new_utc(
        "TEST-001".into(),
        MissionType::StaticBalance,
        true,
        5,
        38.4,
        Some(1.01),
        Some(9.2),
        "GEÇTİ: ğüşıöç İĞÜŞÖÇ — 1.1 ✓ 1.2 ✓ 1.3 ✓ 1.4 ✓".into(),
    );
    let r1 = vault
        .generate_report(&[res], serde_json::json!({"sample_count": 38}), None, 120)
        .unwrap();
    assert!(r1.verify_integrity());
    assert!(AuditReportVault::verify_report_signature(&r1));

    // Saf Rust `krilla` PDF çıktısı kontrolü
    let paths = vault.export_report(&r1.report_id).unwrap();
    let pdf_bytes = std::fs::read(&paths.pdf_path).unwrap();
    assert!(pdf_bytes.starts_with(b"%PDF-"));
    assert!(pdf_bytes.len() > 2000);
    assert!(std::path::Path::new(&paths.json_path).exists());

    // Tahrif edilmiş JSON kontrolü: mührü yeniden hesaplasa bile Ed25519 imzayı geçemez
    let mut forged: EvaluationReport =
        serde_json::from_str(&std::fs::read_to_string(&paths.json_path).unwrap()).unwrap();
    forged.total_score = 35;
    forged.digital_seal_hash = EvaluationReport::compute_seal_hash(&forged.sealed_payload_value());
    assert!(forged.verify_integrity());
    assert!(!AuditReportVault::verify_report_signature(&forged));

    // Bozuk dosya kasada gizlenmemeli (Denetim #10)
    std::fs::write(temp_dir.join("bozuk.report.json"), "{invalid_json").unwrap();
    vault.reload_from_disk().unwrap();
    assert_eq!(vault.corrupted_files, vec!["bozuk.report.json".to_string()]);

    let _ = std::fs::remove_dir_all(temp_dir);
}

#[test]
fn test_8_telemetry_watchdog_2000ms() {
    let mut ts = TelemetryStateService::new();
    let t1 = tel(1000, 1.0, RobotState::Balancing, 0.0);
    assert!(ts.ingest(t1, Some(10_000)));
    assert!(!ts.check_watchdog(Some(11_500)));
    assert!(ts.check_watchdog(Some(12_100)));
}

#[test]
fn test_9_sim_real_vault_isolation_and_delete() {
    let temp_dir = std::env::temp_dir().join(format!(
        "cdtp_rust_sim_isolation_{}",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(2)
    ));
    let sim_dir = temp_dir.join("sim_reports");
    let mut real_vault = AuditReportVault::new_with_mode(Some(temp_dir.clone()), None, false).unwrap();
    let mut sim_vault = AuditReportVault::new_with_mode(Some(sim_dir.clone()), None, true).unwrap();

    // 1. Arbiter sonuçları moduna göre filtrelenmeli ve silinebilmeli
    let mut arbiter = MissionArbiter::new();
    arbiter.start_mission(MissionType::StaticBalance, false);
    let r_real = arbiter.stop_mission_with_mode(false);
    arbiter.start_mission(MissionType::WearableControl, false);
    let r_sim = arbiter.stop_mission_with_mode(true);
    assert!(!r_real.is_simulation);
    assert!(r_sim.is_simulation);
    assert_eq!(arbiter.completed_results.len(), 2);

    // 2. Gerçek kasa yalnız gerçek sonuçları, sim kasası yalnız sim sonuçlarını alır
    let rep_real = real_vault
        .generate_report(&arbiter.completed_results, serde_json::json!({}), None, 0)
        .unwrap();
    let rep_sim = sim_vault
        .generate_report(&arbiter.completed_results, serde_json::json!({}), None, 0)
        .unwrap();

    assert!(!rep_real.is_simulation);
    assert!(rep_real.report_id.starts_with("RAPOR-"));
    assert_eq!(rep_real.results.len(), 1);
    assert_eq!(rep_real.results[0].mission_code, "GÖREV_1");
    assert!(AuditReportVault::verify_report_signature(&rep_real));

    assert!(rep_sim.is_simulation);
    assert!(rep_sim.report_id.starts_with("SIM-RAPOR-"));
    assert_eq!(rep_sim.results.len(), 1);
    assert_eq!(rep_sim.results[0].mission_code, "GÖREV_2");
    assert!(AuditReportVault::verify_report_signature(&rep_sim));

    // Simülasyon PDF çıktısı "Simülasyon Deneme Raporu" olarak üretilmeli
    let sim_paths = sim_vault.export_report(&rep_sim.report_id).unwrap();
    assert!(std::path::Path::new(&sim_paths.pdf_path).exists());

    // 3. Simülasyon oturumu temizlenince gerçek sonuç korunmalı
    let removed = arbiter.clear_results_by_mode(true);
    assert_eq!(removed, 1);
    assert_eq!(arbiter.completed_results.len(), 1);
    assert!(!arbiter.completed_results[0].is_simulation);

    // 4. Tekil rapor silme ve tümünü silme (signing key korunmalı, alt sim_reports klasörüne dokunulmamalı)
    assert!(sim_vault.delete_report(&rep_sim.report_id).unwrap());
    assert!(sim_vault.reports.is_empty());
    assert!(!std::path::Path::new(&sim_paths.pdf_path).exists());

    // İkinci bir gerçek rapor ekle ve clear_all ile tüm gerçek raporları sil
    let rep_real_2 = real_vault
        .generate_report(&arbiter.completed_results, serde_json::json!({}), None, 0)
        .unwrap();
    assert_ne!(rep_real.report_id, rep_real_2.report_id);
    let cleared = real_vault.clear_all().unwrap();
    assert_eq!(cleared, 2);
    assert!(real_vault.reports.is_empty());
    assert!(temp_dir.join(".signing_key_ed25519.bin").exists());
    assert!(sim_dir.exists());

    let _ = std::fs::remove_dir_all(temp_dir);
}

#[test]
fn test_10_g2_requires_all_4_commands() {
    let mut arbiter = MissionArbiter::new();

    // 1. Tek komut başarılı olsa bile 4 yön doğrulanmadan Görev 2 KALDI olmalı
    arbiter.start_mission(MissionType::WearableControl, false);
    arbiter.register_wearable_command("CMD_FORWARD", Some(1000), 0.0, 0.0, 0.0, "Uygulama");
    arbiter.evaluate_tick(
        &tel(1800, 1.5, RobotState::MovingForward, 0.55),
        None,
        1.0,
        Some(1800),
    );
    arbiter.evaluate_tick(
        &tel(2800, 0.2, RobotState::Balancing, 0.55),
        None,
        1.0,
        Some(2800),
    );
    let r_partial = arbiter.stop_mission();
    assert!(
        !r_partial.is_passed,
        "Sadece 1/4 komut ile Görev 2 geçemez: {}",
        r_partial.summary_notes
    );

    // 2. 4 yön komutunun tamamı <= 2.0 sn tepki + doğru yön + dengeli duruş ile GEÇTİ olmalı
    arbiter.start_mission(MissionType::WearableControl, false);

    // CMD_FORWARD
    arbiter.register_wearable_command("CMD_FORWARD", Some(1000), 0.0, 0.0, 0.0, "Uygulama");
    arbiter.evaluate_tick(
        &tel(1800, 1.5, RobotState::MovingForward, 0.55),
        None,
        1.0,
        Some(1800),
    );
    arbiter.evaluate_tick(
        &tel(2800, 0.2, RobotState::Balancing, 0.55),
        None,
        1.0,
        Some(2800),
    );

    // CMD_BACKWARD
    arbiter.register_wearable_command("CMD_BACKWARD", Some(4000), 0.55, 0.0, 0.0, "Uygulama");
    arbiter.evaluate_tick(
        &tel(4800, -1.5, RobotState::MovingBackward, 0.05),
        None,
        1.0,
        Some(4800),
    );
    arbiter.evaluate_tick(
        &tel(5800, 0.2, RobotState::Balancing, 0.05),
        None,
        1.0,
        Some(5800),
    );

    // CMD_LEFT (yaw 0 -> 90)
    arbiter.register_wearable_command("CMD_LEFT", Some(7000), 0.05, 0.0, 0.0, "Uygulama");
    let mut left_tel = tel(7800, 0.3, RobotState::TurningLeft, 0.05);
    left_tel.yaw_deg = 90.0;
    arbiter.evaluate_tick(&left_tel, None, 1.0, Some(7800));
    let mut left_stop = tel(8800, 0.2, RobotState::Balancing, 0.05);
    left_stop.yaw_deg = 90.0;
    arbiter.evaluate_tick(&left_stop, None, 1.0, Some(8800));

    // CMD_RIGHT (yaw 90 -> 0)
    arbiter.register_wearable_command("CMD_RIGHT", Some(10000), 0.05, 0.0, 90.0, "Uygulama");
    let mut right_tel = tel(10800, 0.3, RobotState::TurningRight, 0.05);
    right_tel.yaw_deg = 0.0;
    arbiter.evaluate_tick(&right_tel, None, 1.0, Some(10800));
    let mut right_stop = tel(11800, 0.2, RobotState::Balancing, 0.05);
    right_stop.yaw_deg = 0.0;
    arbiter.evaluate_tick(&right_stop, None, 1.0, Some(11800));

    let r_full = arbiter.stop_mission();
    assert!(
        r_full.is_passed,
        "4/4 komut doğrulanınca Görev 2 geçmeli: {}",
        r_full.summary_notes
    );
}

#[test]
fn test_11_transport_sequence_replay_json_pong_and_reconnect_reset() {
    let sec = Arc::new(Mutex::new(OwaspSecurityGuard::new(None, false)));
    let transport = HardwareTransport::new(sec.clone());

    // Boşluklu JSON PONG validate_and_parse_incoming_frame üzerinden geçip Connected üretmeli
    assert!(transport.process_raw_frame(r#"{"type": "PONG"}"#).is_none());
    let events = transport.drain_events();
    assert!(
        events.iter().any(|e| matches!(e, TransportEvent::Connected)),
        "Boşluklu JSON PONG bağlantıyı aktif etmeli"
    );

    // Monotonic packet_id kontrolü: 10 kabul, tekrar 10 veya 9 reddedilir
    let pkt10 = r#"{"timestamp_ms":1730386800000,"packet_id":10,"pitch_deg":0.5,"battery_pct":80,"battery_voltage_v":12.0,"is_charging":false,"hardware_chg_pin":0,"robot_state":"BALANCING"}"#;
    let pkt9 = r#"{"timestamp_ms":1730386801000,"packet_id":9,"pitch_deg":0.5,"battery_pct":80,"battery_voltage_v":12.0,"is_charging":false,"hardware_chg_pin":0,"robot_state":"BALANCING"}"#;
    assert!(transport.process_raw_frame(pkt10).is_some());
    assert!(transport.process_raw_frame(pkt10).is_none());
    assert!(transport.process_raw_frame(pkt9).is_none());
    assert_eq!(transport.metrics().corrupted_packets, 2);

    // Yeniden bağlantıda sıra takibi sıfırlanır (packet_id=1 kabul edilmeli)
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let pkt1 = "{\"timestamp_ms\":1730386802000,\"packet_id\":1,\"pitch_deg\":0.4,\"battery_pct\":80,\"battery_voltage_v\":12.0,\"is_charging\":false,\"hardware_chg_pin\":0,\"robot_state\":\"BALANCING\"}\n";
        stream.write_all(pkt1.as_bytes()).unwrap();
        stream.flush().unwrap();
        thread::sleep(Duration::from_millis(120));
    });
    assert!(transport
        .connect(WifiTransportProtocol::TcpSocket, "127.0.0.1".into(), port)
        .unwrap());
    let mut got_pkt1 = false;
    for _ in 0..20 {
        for ev in transport.drain_events() {
            if let TransportEvent::Telemetry(t) = ev {
                if t.packet_id == 1 {
                    got_pkt1 = true;
                }
            }
        }
        if got_pkt1 {
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    assert!(got_pkt1, "Yeniden bağlantı sonrası packet_id=1 kabul edilmeli");
    transport.disconnect();
    handle.join().unwrap();
}

#[test]
fn test_12_report_multipage_pdf_and_full_ed25519_key() {
    let mut vault = AuditReportVault::new(None, None).unwrap();
    let mut results = Vec::new();
    for i in 1..=10 {
        results.push(TestResult::new_utc(
            format!("TEST-{i:03}"),
            match i % 4 {
                1 => MissionType::StaticBalance,
                2 => MissionType::WearableControl,
                3 => MissionType::AutoDockingCharge,
                _ => MissionType::IntegratedMission,
            },
            true,
            5,
            35.0,
            Some(1.0),
            Some(4.5),
            "Çoklu sayfa PDF testi için uzun değerlendirme notu: tüm şartname kriterleri başarıyla sağlandı ve doğrulandı.".repeat(2),
        ));
    }
    let report = vault
        .generate_report(
            &results,
            serde_json::json!({"sample_count": 300, "avg_pitch_deg": 0.42}),
            Some("a".repeat(64)),
            1200,
        )
        .unwrap();
    let pdf = AuditReportVault::build_pdf_bytes(&report).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(pdf.len() > 3000);
}

#[test]
fn test_13_g2_cmd_stop_and_glove_latency_no_fake_zero() {
    let mut arbiter = MissionArbiter::new();
    arbiter.start_mission(MissionType::WearableControl, false);

    // 1. İlk telemetride eldiven komutu yok
    arbiter.evaluate_tick(&tel(1000, 0.2, RobotState::Balancing, 0.0), None, 1.0, Some(1000));

    // 2. Eldiven CMD_FORWARD telemetriyle aynı karede MovingForward ile geliyor (command_latency_ms yok -> yapay 0.00 sn olmamalı)
    let mut t_glove = tel(2000, 1.5, RobotState::MovingForward, 0.50);
    t_glove.last_command = Some("CMD_FORWARD".into());
    arbiter.evaluate_tick(&t_glove, None, 1.0, Some(2000));
    let rx = arbiter
        .current_progress()
        .command_reaction_seconds
        .expect("Tepki süresi ölçülmeli");
    assert!(rx > 0.05 && rx <= 2.0, "Yapay 0.00 sn olmamalı: {rx}");

    // Dengeli duruşla CMD_FORWARD doğrulanır (1/4)
    let mut t_stop_fwd = tel(3000, 0.1, RobotState::Balancing, 0.50);
    t_stop_fwd.last_command = Some("CMD_FORWARD".into());
    arbiter.evaluate_tick(&t_stop_fwd, None, 1.0, Some(3000));

    // 3. CMD_STOP doğrulama: g2_verified_commands kümesine eklenebilmeli ve yine 4 yön olmadan geçmemeli
    let mut t_cmd_stop = tel(4000, 0.1, RobotState::Balancing, 0.50);
    t_cmd_stop.last_command = Some("CMD_STOP".into());
    t_cmd_stop.command_latency_ms = Some(120);
    arbiter.evaluate_tick(&t_cmd_stop, None, 1.0, Some(4000));
    let prog = arbiter.current_progress();
    assert!(
        prog.status_detail.contains("(+DUR)"),
        "CMD_STOP doğrulandığında DUR bilgisi görünmeli: {}",
        prog.status_detail
    );
    assert!(
        !arbiter.stop_mission().is_passed,
        "CMD_STOP dahil olsa bile 4 yön komutu tamamlanmadan Görev 2 geçemez"
    );
}

#[test]
fn test_14_g3_start_already_charging_premature_drop_and_high_fps_vision() {
    // 1. Başlangıçta dock içinde ve şarjda başlarsa 3.1/3.2 erken tetiklenmez; çıkınca sıfırlanır
    let mut arbiter = MissionArbiter::new();
    arbiter.start_mission(MissionType::AutoDockingCharge, false);
    let mut init_chg = tel(1000, 0.1, RobotState::Charging, 0.05);
    init_chg.is_charging = true;
    init_chg.hardware_chg_pin = 1;
    arbiter.evaluate_tick(&init_chg, None, 1.0, Some(1000));
    assert!(!arbiter.current_progress().checklist_states[0]);

    // İstasyondan çıkar -> normale döner -> şarjsız dock girişi -> 1.5 sn sonra şarj -> çıkışta sönme -> tekrar dock
    arbiter.evaluate_tick(&tel(2000, 0.1, RobotState::Balancing, 0.60), None, 1.0, Some(2000));
    arbiter.evaluate_tick(&tel(3000, 0.1, RobotState::StationDocking, 0.10), None, 1.0, Some(3000));
    let mut chg_on = tel(4500, 0.1, RobotState::Charging, 0.05);
    chg_on.is_charging = true;
    chg_on.hardware_chg_pin = 1;
    arbiter.evaluate_tick(&chg_on, None, 1.5, Some(4500));
    assert!(arbiter.current_progress().checklist_states[1]);

    // Dock içindeyken şarj kesilip 2.5 sn dock içinde kalırsa premature drop hatası işaretlenir
    arbiter.evaluate_tick(&tel(5000, 0.1, RobotState::Balancing, 0.05), None, 0.5, Some(5000));
    arbiter.evaluate_tick(&tel(7500, 0.1, RobotState::Balancing, 0.05), None, 2.5, Some(7500));
    let res_drop = arbiter.stop_mission();
    assert!(!res_drop.is_passed);
    assert!(
        res_drop.summary_notes.contains("erken kesilme"),
        "Dock içi erken şarj kesilmesi raporlanmalı: {}",
        res_drop.summary_notes
    );

    // 2. High-FPS on_vision_pose Görev 3 koni giriş/çıkışını 1 Hz telemetri beklemeden yakalar
    let mut arbiter2 = MissionArbiter::new();
    arbiter2.start_mission(MissionType::AutoDockingCharge, false);
    let mut tracker = AprilTagVisionTracker::new();
    tracker.process_marker_detection(true, 0, marker_corners(100.0, 240.0, 80.0, 0.0), 640.0, 480.0, Some(1000));
    assert!(tracker.calibrate_dock_at_current_position());

    let p_in = tracker.process_marker_detection(true, 0, marker_corners(120.0, 240.0, 80.0, 0.0), 640.0, 480.0, Some(1050));
    arbiter2.on_vision_pose(&p_in, Some(1050));
    // Bir kare daha (prev_in_dock kurulduktan sonra) değil: ilk karede prev_in_dock None -> Some(true),
    // dışarı çıkıp tekrar girince 33ms hassasiyetle dock girişi işaretlenir
    let p_out = tracker.process_marker_detection(true, 0, marker_corners(500.0, 240.0, 80.0, 0.0), 640.0, 480.0, Some(1100));
    arbiter2.on_vision_pose(&p_out, Some(1100));
    let p_in2 = tracker.process_marker_detection(true, 0, marker_corners(120.0, 240.0, 80.0, 0.0), 640.0, 480.0, Some(1133));
    arbiter2.on_vision_pose(&p_in2, Some(1133));
    assert!(
        arbiter2.current_progress().checklist_states[0],
        "on_vision_pose 30 FPS ile dock girişini yakalamalı"
    );
    let _ = VisionPoseEstimate { ..p_in2 };
}

#[test]
fn test_15_transport_auto_reconnect_backoff_circuit_breaker_and_tls13_pinning() {
    // 1. TLS 1.3 sertifika pinning doğrulama (boş hash reddedilir, geçerli 64 hex kabul edilir)
    assert!(build_tls13_client_config(Some(EMPTY_SHA256_HEX)).is_err());
    assert!(build_tls13_client_config(Some("invalid_pin")).is_err());
    assert!(build_tls13_client_config(Some(&"a".repeat(64))).is_ok());
    assert!(build_tls13_client_config(None).is_ok());

    // 2. ESP32 canonical float + HMAC formatı require_hmac=true ile doğrulanmalı + düz PONG reddedilmeli
    let sec_strict = Arc::new(Mutex::new(OwaspSecurityGuard::new(None, true)));
    let tr_strict = HardwareTransport::new(sec_strict.clone());
    assert!(tr_strict.process_raw_frame("PONG").is_none());
    assert!(tr_strict.drain_events().is_empty());

    let mut esp_map = Map::new();
    esp_map.insert("battery_pct".into(), Value::from(0));
    esp_map.insert("battery_voltage_v".into(), Value::from(12.0));
    esp_map.insert("distance_traveled_m".into(), Value::from(0.31));
    esp_map.insert("hardware_chg_pin".into(), Value::from(0));
    esp_map.insert("is_charging".into(), Value::from(false));
    esp_map.insert("packet_id".into(), Value::from(1));
    esp_map.insert("pitch_deg".into(), Value::from(1.4));
    esp_map.insert("robot_state".into(), Value::from("BALANCING"));
    esp_map.insert("roll_deg".into(), Value::from(0.0));
    esp_map.insert("yaw_deg".into(), Value::from(45.2));
    let hmac = sec_strict.lock().unwrap().sign_json_map(&esp_map);
    // ESP32 tarafının üreteceği alfabetik JSON dizesini birebir test et
    let esp_json = format!(
        "{{\"battery_pct\":0,\"battery_voltage_v\":12.0,\"distance_traveled_m\":0.31,\"hardware_chg_pin\":0,\"is_charging\":false,\"packet_id\":1,\"pitch_deg\":1.4,\"robot_state\":\"BALANCING\",\"roll_deg\":0.0,\"yaw_deg\":45.2,\"hmac\":\"{hmac}\"}}"
    );
    assert!(
        tr_strict.process_raw_frame(&esp_json).is_some(),
        "ESP32 canonical JSON + HMAC sıkı modda kabul edilmeli"
    );

    // 3. Auto-reconnect ve circuit breaker testi (TCP sunucu kapatılınca geri bağlanma dener)
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        drop(stream); // Hemen kopar
        drop(listener); // Portu kapat -> retry başarısız olunca circuit breaker açılmalı
    });

    let sec = Arc::new(Mutex::new(OwaspSecurityGuard::new(None, false)));
    let tr = HardwareTransport::new(sec);
    tr.set_reconnect_config(ReconnectConfig {
        initial_delay_ms: 20,
        max_delay_ms: 40,
        max_retries: 2,
    });
    assert!(tr
        .connect(WifiTransportProtocol::TcpSocket, "127.0.0.1".into(), port)
        .unwrap());

    let mut breaker_opened = false;
    // Windows kapalı porta bağlanmayı ~2 sn sonra reddeder; iki deneme için yeterli süre tanı
    for _ in 0..400 {
        let m = tr.metrics();
        if m.is_circuit_breaker_open {
            breaker_opened = true;
            assert_eq!(m.reconnect_attempts, 2);
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    assert!(breaker_opened, "Yeniden bağlanma tükenince circuit breaker açılmalı");
    tr.disconnect();
    handle.join().unwrap();
}

/// Tepe kamerası: etiket saha üzerinde (x, y) metre konumunda, `deg` derece (saat yönü) dönük.
/// `phone_deg` telefonun tutuşudur: 0 = yatay, 180 = ters yatay, 90/270 = dikey.
fn camera_view(x: f64, y: f64, deg: f64, phone_deg: usize) -> (Vec<u8>, usize, usize) {
    const W: usize = 1280;
    const H: usize = 720;
    const PX_PER_M: f64 = 700.0;
    let cell = 0.08 * PX_PER_M / 8.0;
    let tag = render_tag36h11_image(0, 100, 100, 0, 0, 10);
    let (sin, cos) = (deg * PI / 180.0).sin_cos();
    let (cx, cy) = (300.0 + x * PX_PER_M, 360.0 + y * PX_PER_M);
    let mut img = vec![235u8; W * H];
    for py in 0..H {
        for px in 0..W {
            let mut sum = 0.0;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (dx, dy) = (px as f64 + ox - cx, py as f64 + oy - cy);
                let u = (dx * cos + dy * sin) / cell * 10.0 + 50.0;
                let v = (dy * cos - dx * sin) / cell * 10.0 + 50.0;
                sum += if (0.0..100.0).contains(&u) && (0.0..100.0).contains(&v) {
                    tag[v as usize * 100 + u as usize] as f64
                } else {
                    235.0
                };
            }
            img[py * W + px] = (sum / 4.0) as u8;
        }
    }
    match phone_deg {
        0 => (img, W, H),
        180 => (img.into_iter().rev().collect(), W, H),
        90 | 270 => {
            let mut out = vec![0u8; W * H];
            for py in 0..H {
                for px in 0..W {
                    let (nx, ny) = if phone_deg == 90 {
                        (H - 1 - py, px)
                    } else {
                        (py, W - 1 - px)
                    };
                    out[ny * H + nx] = img[py * W + px];
                }
            }
            (out, H, W)
        }
        _ => unreachable!(),
    }
}

fn see(t: &mut AprilTagVisionTracker, x: f64, y: f64, deg: f64, phone: usize, ms: i64) -> VisionPoseEstimate {
    let (img, w, h) = camera_view(x, y, deg, phone);
    let p = t.process_gray_frame(&img, w, h, Some(ms)).unwrap();
    assert!(p.is_marker_detected, "etiket okunmalı: {deg}° telefon {phone}°");
    p
}

fn angle_diff(a: f64, b: f64) -> f64 {
    (a - b + 180.0).rem_euclid(360.0) - 180.0
}

#[test]
fn test_16_camera_heading_has_no_90_degree_ambiguity_in_any_phone_orientation() {
    for phone in [0, 90, 180, 270] {
        let mut t = AprilTagVisionTracker::new();
        let h0 = see(&mut t, 0.0, 0.0, 0.0, phone, 1000).heading_deg;
        for (i, deg) in [30.0, 60.0, 90.0, 135.0, 180.0, 270.0, 330.0].into_iter().enumerate() {
            let h = see(&mut t, 0.0, 0.0, deg, phone, 2000 + i as i64 * 1000).heading_deg;
            assert!(
                angle_diff(h - h0, deg).abs() < 3.0,
                "telefon {phone}°: {deg}° dönüş {} ölçüldü",
                angle_diff(h, h0)
            );
        }
    }
}

#[test]
fn test_17_dock_survives_origin_reset_and_side_approach_is_rejected() {
    for phone in [0, 90, 180, 270] {
        let mut t = AprilTagVisionTracker::new();
        // Robot istasyonda önü istasyona (180°) dönük; önce dock, sonra başlangıçta orijin
        see(&mut t, 0.0, 0.0, 180.0, phone, 1000);
        assert!(t.calibrate_dock_at_current_position());
        see(&mut t, 0.6, 0.0, 0.0, phone, 2000);
        t.reset_origin(None, None);
        let start = see(&mut t, 0.6, 0.0, 0.0, phone, 3000);
        let d = start.dock_distance_meters.unwrap();
        assert!((d - 0.6).abs() < 0.09, "telefon {phone}°: dock 0.60 m yerine {d}");
        assert!(!start.in_docking_cone);
        assert!(see(&mut t, 0.2, 0.0, 180.0, phone, 4000).in_docking_cone);
        assert!(!see(&mut t, 0.0, 0.2, 180.0, phone, 5000).in_docking_cone);
    }
}

#[test]
fn test_18_forward_direction_learned_for_any_tag_mount_and_phone_orientation() {
    for phone in [0, 90, 180] {
        for mount in [0.0, 90.0, 180.0, 270.0] {
            let mut t = AprilTagVisionTracker::new();
            let mut tel = tel(1000, 0.0, RobotState::MovingForward, 0.0);
            let mut ms = 1000;
            let mut drive = |t: &mut AprilTagVisionTracker, state, from: f64, to: f64| {
                tel.robot_state = state;
                t.sync_with_telemetry(&tel, 0.0);
                let mut last = MotionClassification::StaticBalance;
                for i in 0..=5 {
                    ms += 200;
                    let x = from + (to - from) * i as f64 / 5.0;
                    last = see(t, x, 0.0, mount, phone, ms).motion_class;
                }
                last
            };
            let f = drive(&mut t, RobotState::MovingForward, 0.0, 0.4);
            assert_eq!(f, MotionClassification::MovingForward, "montaj {mount}° telefon {phone}°");
            let b = drive(&mut t, RobotState::MovingBackward, 0.4, 0.0);
            assert_eq!(b, MotionClassification::MovingBackward, "montaj {mount}° telefon {phone}°");
        }
    }
}

#[test]
fn test_19_telemetry_yaw_positive_is_left_and_odometry_follows_track() {
    let mut t = AprilTagVisionTracker::new();
    t.odometry_along_track = true;
    let mut step = |ms: i64, yaw: f64, x: f64| {
        let mut tel = tel(ms, 0.0, RobotState::Balancing, x);
        tel.yaw_deg = yaw;
        t.sync_with_telemetry(&tel, 0.0).motion_class
    };
    step(1000, 0.0, 0.0);
    assert_eq!(step(2000, 90.0, 0.0), MotionClassification::TurningLeft);
    assert_eq!(step(3000, 0.0, 0.0), MotionClassification::TurningRight);
    step(4000, 90.0, 0.0);
    step(5000, 180.0, 0.0);
    step(6000, 180.0, 0.0);
    // Robot arkasını dönmüşken de tekerlek yolu artıyorsa ileri gidiyordur
    assert_eq!(step(7000, 180.0, 0.3), MotionClassification::MovingForward);
}

#[test]
fn test_20_g3_marker_loss_while_charging_is_not_undocking() {
    let run = |lost_ticks: &[i64], really_leaves: bool, off_at: i64| {
        let mut arbiter = MissionArbiter::new();
        arbiter.start_mission(MissionType::AutoDockingCharge, false);
        let mut tracker = AprilTagVisionTracker::new();
        tracker.process_marker_detection(true, 0, marker_corners(120.0, 240.0, 80.0, 0.0), 640.0, 480.0, Some(500));
        assert!(tracker.calibrate_dock_at_current_position());
        for sec in 1..=16_i64 {
            let ms = sec * 1000;
            let docked = (3..=8).contains(&sec) || sec >= 12 || !really_leaves && sec > 8;
            let charging = (4..off_at).contains(&sec) || sec >= 13;
            let x = if docked { 120.0 } else { 500.0 };
            let seen = !lost_ticks.contains(&sec);
            let corners = if seen { marker_corners(x, 240.0, 80.0, 0.0) } else { vec![] };
            let pose = tracker.process_marker_detection(seen, 0, corners, 640.0, 480.0, Some(ms));
            arbiter.on_vision_pose(&pose, Some(ms));
            let mut t = tel(ms, 0.1, if charging { RobotState::Charging } else { RobotState::Balancing }, 0.0);
            t.is_charging = charging;
            t.hardware_chg_pin = i32::from(charging) as _;
            arbiter.evaluate_tick(&t, Some(&pose), 1.0, Some(ms));
        }
        arbiter.stop_mission()
    };
    // Etiket hiç kaybolmadan
    let clean = run(&[], true, 9);
    assert!(clean.is_passed, "{}", clean.summary_notes);
    // Şarjdayken kısa kayıp istasyondan çıkış sayılmaz
    let lost = run(&[5], true, 9);
    assert!(lost.is_passed, "{}", lost.summary_notes);
    // Çekilirken el etiketi kapatırsa ölçüm bozulmaz
    let hand = run(&[8, 9, 10], true, 9);
    assert!(hand.is_passed, "{}", hand.summary_notes);
    // Gerçek hatalar hâlâ yakalanır: geç sönme ve dock içinde erken kesilme
    assert!(!run(&[], true, 12).is_passed);
    let drop = run(&[5], false, 8);
    assert!(!drop.is_passed);
    assert!(drop.summary_notes.contains("erken kesilme"), "{}", drop.summary_notes);
}

/// Telefon + simülatör kaydı: (gönderim ms, durum, komut, mesafe, yaw). Gelişler Wi-Fi gecikmesiyle kayar.
fn replay_g2(stale_cmd: &str, delay_ms: impl Fn(usize) -> i64) -> TestResult {
    use RobotState::{Balancing as B, MovingBackward as MB, MovingForward as MF, TurningLeft as TL, TurningRight as TR};
    let log: &[(i64, RobotState, &str, f64, f64)] = &[
        (1000, B, "", 0.0, 0.0), (2000, B, "", 0.0, 0.0),
        (2500, MF, "CMD_FORWARD", 0.0, 0.0), (3000, MF, "CMD_FORWARD", 0.0, 0.0),
        (4000, MF, "CMD_FORWARD", 0.203, 0.0), (4900, B, "CMD_FORWARD", 0.496, 0.0),
        (5150, B, "CMD_FORWARD", 0.496, 0.0), (6000, B, "CMD_FORWARD", 0.5, 0.0),
        (7000, B, "CMD_STOP", 0.5, 0.0), (8000, B, "CMD_STOP", 0.5, 0.0),
        (8300, MB, "CMD_BACKWARD", 0.5, 0.0), (9000, MB, "CMD_BACKWARD", 0.468, 0.0),
        (10000, MB, "CMD_BACKWARD", 0.087, 0.0), (10400, B, "CMD_BACKWARD", 0.004, 0.0),
        (11000, B, "CMD_BACKWARD", 0.0, 0.0), (12000, B, "CMD_BACKWARD", 0.0, 0.0),
        (13000, B, "CMD_STOP", 0.0, 0.0),
        (14000, TL, "CMD_LEFT", 0.0, 0.0), (14300, TL, "CMD_LEFT", 0.0, 0.0),
        (15000, TL, "CMD_LEFT", 0.0, 60.54), (15600, B, "CMD_LEFT", 0.0, 88.53),
        (16000, B, "CMD_LEFT", 0.0, 89.98), (17000, B, "CMD_LEFT", 0.0, 90.0),
        (18000, B, "CMD_STOP", 0.0, 90.0), (19000, B, "CMD_STOP", 0.0, 90.0),
        (19400, TR, "CMD_RIGHT", 0.0, 90.0), (20000, TR, "CMD_RIGHT", 0.0, 77.95),
        (20900, B, "CMD_RIGHT", 0.0, 1.47), (21150, B, "CMD_RIGHT", 0.0, 1.41),
        (22000, B, "CMD_RIGHT", 0.0, 0.0), (23000, B, "CMD_RIGHT", 0.0, 0.0),
        (24000, B, "CMD_STOP", 0.0, 0.0), (25000, B, "CMD_STOP", 0.0, 0.0),
    ];
    let mut tracker = AprilTagVisionTracker::new();
    tracker.odometry_along_track = true;
    let mut arbiter = MissionArbiter::new();
    arbiter.start_mission(MissionType::WearableControl, false);
    let mut arrival = 0;
    for (i, &(sent, state, cmd, dist, yaw)) in log.iter().enumerate() {
        arrival = (sent + delay_ms(i)).max(arrival + 1);
        // Testten önce sürülmüş robot: ilk kare eski konumda, etiket eski komutta
        let stale = cmd.is_empty() && !stale_cmd.is_empty();
        let mut t = tel(arrival, 0.0, state, if stale && i == 0 { 0.5 } else { dist });
        let cmd = if stale { stale_cmd } else { cmd };
        t.packet_id = i as i64;
        t.yaw_deg = yaw;
        t.last_command = (!cmd.is_empty()).then(|| cmd.to_string());
        let pose = tracker.sync_with_telemetry(&t, 0.0);
        arbiter.evaluate_tick(&t, Some(&pose), 1.0, None);
    }
    arbiter.stop_mission()
}

#[test]
fn test_21_g2_survives_bursty_wifi_arrivals() {
    assert!(replay_g2("", |_| 0).is_passed);
    let mut failed = vec![];
    for i in 0..33 {
        for d in [100, 300, 600, 900] {
            let r = replay_g2("", |k| if k == i { d } else { 20 });
            if !r.is_passed {
                failed.push(format!("paket {i} +{d} ms: {}", r.summary_notes));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn test_22_g2_ignores_command_label_left_from_before_the_test() {
    for cmd in ["CMD_FORWARD", "CMD_BACKWARD", "CMD_LEFT", "CMD_RIGHT", "CMD_STOP", "CMD_START_AUTODOCK"] {
        let r = replay_g2(cmd, |_| 0);
        assert!(r.is_passed, "{cmd}: {}", r.summary_notes);
    }
    // Eski etiket + elle taşınan robot, hiç komut verilmeden doğrulanmış sayılmaz
    let mut arbiter = MissionArbiter::new();
    arbiter.start_mission(MissionType::WearableControl, false);
    for (ms, dist) in [(1000, 0.0), (2000, 0.0), (3000, 0.5), (4000, 0.5), (5000, 0.5)] {
        let mut t = tel(ms, 0.0, RobotState::Balancing, dist);
        t.last_command = Some("CMD_FORWARD".into());
        t.command_latency_ms = Some(200);
        arbiter.evaluate_tick(&t, None, 1.0, Some(ms));
    }
    let r = arbiter.stop_mission();
    assert!(r.summary_notes.contains("0/4"), "{}", r.summary_notes);
}

#[test]
fn test_23_live_distance_starts_at_zero_and_simulation_at_its_start_point() {
    let mut e = RobotCoreEngine::new(None, None, true).unwrap();
    let measure = |e: &mut RobotCoreEngine, x: f64| {
        e.process_incoming_telemetry(tel(1000, 0.0, RobotState::Balancing, x), 0.0);
        e.vision.latest_pose.as_ref().unwrap().displacement_meters
    };
    // Canlı robot: 0.90 m ileri gitmek 0.75 m değil 0.90 m ölçülür
    assert_eq!(measure(&mut e, 0.0), 0.0);
    assert_eq!(measure(&mut e, 0.9), 0.9);
    // Uygulama içi simülasyon 0.15 m'den başlar
    e.set_mode(ConnectionMode::MockSimulation);
    assert_eq!(measure(&mut e, 0.15), 0.0);
    // Simülasyondan canlıya dönünce yine 0
    e.set_mode(ConnectionMode::LiveWebSocket);
    assert_eq!(measure(&mut e, 0.0), 0.0);
    // Kullanıcının ayarladığı başlangıç yeniden bağlanınca korunur
    measure(&mut e, 0.5);
    e.vision.reset_origin(None, None);
    e.set_mode(ConnectionMode::LiveWebSocket);
    assert_eq!(measure(&mut e, 1.5), 1.0);
}
