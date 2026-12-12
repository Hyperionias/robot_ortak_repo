use std::f64::consts::PI;
use std::io::Write;
use std::net::{TcpListener, UdpSocket as StdUdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use kornia_apriltag::family::TagFamily;
use serde_json::{Map, Value};

use robot_core::arbiter::MissionArbiter;
use robot_core::models::{
    EvaluationReport, MissionType, RobotState, RobotTelemetry, TestResult, WifiTransportProtocol,
};
use robot_core::report::AuditReportVault;
use robot_core::security::OwaspSecurityGuard;
use robot_core::telemetry::TelemetryStateService;
use robot_core::transport::{HardwareTransport, TransportEvent};
use robot_core::vision::{AprilTagVisionTracker, Point2D};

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
