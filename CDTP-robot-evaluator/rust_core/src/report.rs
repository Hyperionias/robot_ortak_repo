use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine;
use chrono::Utc;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect};
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::{Font, TextDirection};
use krilla::Document;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::constants::{APP_VERSION, FACULTY, GROUP_NAME, POINTS_PER_SUBTEST, PROJECT_TITLE};
use crate::models::{EvaluationReport, MissionType, TestResult};

const DEJAVU_REGULAR: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans.ttf");
const DEJAVU_BOLD: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans-Bold.ttf");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportPaths {
    pub pdf_path: String,
    pub json_path: String,
}

pub struct AuditReportVault {
    vault_dir: Option<PathBuf>,
    is_simulation_vault: bool,
    signing_key: SigningKey,
    pub reports: Vec<EvaluationReport>,
    /// Denetim Düzeltmesi (#10): Bozuk veya tahrif edilmiş dosyalar sessizce gizlenmez; kullanıcıya raporlanır.
    pub corrupted_files: Vec<String>,
}

impl AuditReportVault {
    pub fn new(vault_dir: Option<PathBuf>, signing_seed: Option<[u8; 32]>) -> Result<Self, String> {
        Self::new_with_mode(vault_dir, signing_seed, false)
    }

    pub fn new_with_mode(
        vault_dir: Option<PathBuf>,
        signing_seed: Option<[u8; 32]>,
        is_simulation_vault: bool,
    ) -> Result<Self, String> {
        let seed = if let Some(s) = signing_seed {
            s
        } else if let Some(ref dir) = vault_dir {
            fs::create_dir_all(dir).map_err(|e| format!("Kasa dizini oluşturulamadı: {e}"))?;
            let key_path = dir.join(".signing_key_ed25519.bin");
            if key_path.exists() {
                let raw = fs::read(&key_path).map_err(|e| format!("Anahtar okunamadı: {e}"))?;
                if raw.len() == 32 {
                    let mut arr = [0u8; 32];
                    arr.copy_from_slice(&raw);
                    arr
                } else {
                    Self::create_and_save_seed(&key_path)?
                }
            } else {
                Self::create_and_save_seed(&key_path)?
            }
        } else {
            let mut arr = [0u8; 32];
            rand::thread_rng().fill_bytes(&mut arr);
            arr
        };

        let signing_key = SigningKey::from_bytes(&seed);
        let mut vault = Self {
            vault_dir,
            is_simulation_vault,
            signing_key,
            reports: Vec::new(),
            corrupted_files: Vec::new(),
        };
        vault.reload_from_disk()?;
        Ok(vault)
    }

    fn create_and_save_seed(path: &Path) -> Result<[u8; 32], String> {
        let mut arr = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut arr);
        fs::write(path, arr).map_err(|e| format!("İmza anahtarı kaydedilemedi: {e}"))?;
        Ok(arr)
    }

    pub fn is_persistent(&self) -> bool {
        self.vault_dir.is_some()
    }

    pub fn reload_from_disk(&mut self) -> Result<(), String> {
        self.reports.clear();
        self.corrupted_files.clear();
        let Some(ref dir) = self.vault_dir else {
            return Ok(());
        };
        fs::create_dir_all(dir).map_err(|e| format!("Kasa dizini açılamadı: {e}"))?;
        let mut files: Vec<PathBuf> = fs::read_dir(dir)
            .map_err(|e| format!("Kasa okunamadı: {e}"))?
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.ends_with(".report.json"))
                    .unwrap_or(false)
            })
            .collect();
        files.sort();
        for f in files {
            match fs::read_to_string(&f)
                .ok()
                .and_then(|s| serde_json::from_str::<EvaluationReport>(&s).ok())
            {
                Some(rep) => self.reports.push(rep),
                None => {
                    if let Some(name) = f.file_name().and_then(|n| n.to_str()) {
                        self.corrupted_files.push(name.to_string());
                    }
                }
            }
        }
        self.reports.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(())
    }

    pub fn select_scoring_results(all: &[TestResult]) -> Vec<TestResult> {
        let mut selected = Vec::new();
        for m in [
            MissionType::StaticBalance,
            MissionType::WearableControl,
            MissionType::AutoDockingCharge,
        ] {
            if let Some(last) = all.iter().rfind(|r| r.mission_type() == m) {
                selected.push(last.clone());
            }
        }
        let g4: Vec<&TestResult> = all
            .iter()
            .filter(|r| r.mission_type() == MissionType::IntegratedMission)
            .collect();
        if !g4.is_empty() {
            let start = g4
                .iter()
                .rposition(|r| r.test_id == "G4-DENEME-1")
                .unwrap_or_else(|| g4.len().saturating_sub(4));
            let slice = &g4[start..];
            let tail = if slice.len() > 4 {
                &slice[slice.len() - 4..]
            } else {
                slice
            };
            for r in tail {
                selected.push((*r).clone());
            }
        }
        selected
    }

    pub fn max_score_for(selected: &[TestResult]) -> i32 {
        let mut seen = std::collections::HashSet::new();
        let mut max = 0;
        for r in selected {
            let m = r.mission_type();
            if seen.insert(m) {
                max += if m == MissionType::IntegratedMission {
                    4 * POINTS_PER_SUBTEST
                } else {
                    POINTS_PER_SUBTEST
                };
            }
        }
        max
    }

    pub fn hash_vision_log(frames: &[crate::vision::VisionFrameLogEntry]) -> String {
        let val = serde_json::to_value(frames).unwrap_or(Value::Array(vec![]));
        let canon = EvaluationReport::canonical_json(&val);
        let mut hasher = Sha256::new();
        hasher.update(canon.as_bytes());
        hex::encode(hasher.finalize())
    }

    pub fn generate_report(
        &mut self,
        results: &[TestResult],
        telemetry_summary: Value,
        vision_log_sha256: Option<String>,
        vision_frame_count: usize,
    ) -> Result<EvaluationReport, String> {
        let filtered: Vec<TestResult> = results
            .iter()
            .filter(|r| r.is_simulation == self.is_simulation_vault)
            .cloned()
            .collect();
        let selected = Self::select_scoring_results(&filtered);
        if selected.is_empty() {
            return Err("Mühürlenecek hakem kararı yok.".into());
        }
        let now = Utc::now();
        let total_score: i32 = selected.iter().map(|r| r.score).sum();
        let distinct_missions: std::collections::HashSet<MissionType> =
            selected.iter().map(|r| r.mission_type()).collect();
        let is_overall_passed =
            distinct_missions.len() == 4 && selected.iter().all(|r| r.is_passed);

        let stamp = now.format("%Y%m%d-%H%M%S").to_string();
        let prefix = if self.is_simulation_vault {
            "SIM-RAPOR"
        } else {
            "RAPOR"
        };
        let mut seq_num = self.reports.len() + 1;
        let mut report_id = format!("{prefix}-{stamp}-{seq_num:03}");
        if let Some(ref dir) = self.vault_dir {
            while dir.join(format!("{report_id}.report.json")).exists()
                || self.reports.iter().any(|r| r.report_id == report_id)
            {
                seq_num += 1;
                report_id = format!("{prefix}-{stamp}-{seq_num:03}");
            }
        } else {
            while self.reports.iter().any(|r| r.report_id == report_id) {
                seq_num += 1;
                report_id = format!("{prefix}-{stamp}-{seq_num:03}");
            }
        }

        let prev_hash = self.reports.last().map(|r| r.digital_seal_hash.clone());

        let mut report = EvaluationReport::new_unsigned_with_mode(
            report_id,
            now,
            selected.clone(),
            total_score,
            Self::max_score_for(&selected),
            is_overall_passed,
            telemetry_summary,
            vision_log_sha256,
            vision_frame_count,
            prev_hash,
            self.is_simulation_vault,
        );

        let sig = self.signing_key.sign(report.digital_seal_hash.as_bytes());
        let b64 = base64::engine::general_purpose::STANDARD;
        report.signature_ed25519 = Some(b64.encode(sig.to_bytes()));
        report.public_key_ed25519 = Some(b64.encode(self.signing_key.verifying_key().to_bytes()));

        if let Some(ref dir) = self.vault_dir {
            let file_path = dir.join(format!("{}.report.json", report.report_id));
            if file_path.exists() {
                return Err(format!(
                    "Rapor zaten mühürlenmiş, üzerine yazılamaz: {}",
                    report.report_id
                ));
            }
            let json_str = serde_json::to_string_pretty(&report)
                .map_err(|e| format!("JSON serileştirme hatası: {e}"))?;
            fs::write(&file_path, json_str)
                .map_err(|e| format!("Rapor dosyaya yazılamadı: {e}"))?;
        }

        self.reports.push(report.clone());
        Ok(report)
    }

    pub fn delete_report(&mut self, report_id: &str) -> Result<bool, String> {
        let Some(idx) = self.reports.iter().position(|r| r.report_id == report_id) else {
            return Ok(false);
        };
        self.reports.remove(idx);
        if let Some(ref dir) = self.vault_dir {
            for suffix in [".report.json", ".pdf", ".signed.json"] {
                let p = dir.join(format!("{report_id}{suffix}"));
                match fs::remove_file(&p) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(format!("Rapor dosyası silinemedi ({report_id}{suffix}): {e}")),
                }
            }
        }
        Ok(true)
    }

    pub fn clear_all(&mut self) -> Result<usize, String> {
        let count = self.reports.len();
        self.reports.clear();
        self.corrupted_files.clear();
        if let Some(ref dir) = self.vault_dir {
            if dir.exists() {
                let entries = fs::read_dir(dir).map_err(|e| format!("Kasa dizini okunamadı: {e}"))?;
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_file() {
                        continue;
                    }
                    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                        continue;
                    };
                    if name.ends_with(".report.json")
                        || name.ends_with(".pdf")
                        || name.ends_with(".signed.json")
                    {
                        fs::remove_file(&path)
                            .map_err(|e| format!("Dosya silinemedi ({name}): {e}"))?;
                    }
                }
            }
        }
        Ok(count)
    }

    pub fn verify_report_signature(report: &EvaluationReport) -> bool {
        if !report.verify_integrity() {
            return false;
        }
        let (Some(ref sig_b64), Some(ref pk_b64)) =
            (&report.signature_ed25519, &report.public_key_ed25519)
        else {
            return false;
        };
        let b64 = base64::engine::general_purpose::STANDARD;
        let Ok(sig_bytes) = b64.decode(sig_b64) else {
            return false;
        };
        let Ok(pk_bytes) = b64.decode(pk_b64) else {
            return false;
        };
        let Ok(sig_arr): Result<[u8; 64], _> = sig_bytes.try_into() else {
            return false;
        };
        let Ok(pk_arr): Result<[u8; 32], _> = pk_bytes.try_into() else {
            return false;
        };
        let Ok(vk) = VerifyingKey::from_bytes(&pk_arr) else {
            return false;
        };
        let sig = Signature::from_bytes(&sig_arr);
        vk.verify(report.digital_seal_hash.as_bytes(), &sig).is_ok()
    }

    pub fn verify_chain(&self) -> bool {
        for i in 1..self.reports.len() {
            if self.reports[i].previous_report_hash.as_deref()
                != Some(self.reports[i - 1].digital_seal_hash.as_str())
            {
                return false;
            }
        }
        true
    }

    /// Denetim Düzeltmesi (#10): Hem `.pdf` (krilla ile saf Rust) hem `.signed.json` yollarını üretir.
    pub fn export_report(&self, report_id: &str) -> Result<ExportPaths, String> {
        let report = self
            .reports
            .iter()
            .find(|r| r.report_id == report_id)
            .ok_or_else(|| format!("Rapor bulunamadı: {report_id}"))?;
        if !Self::verify_report_signature(report) {
            return Err("Güvenlik Hatası: Mühür veya imza geçersiz, rapor dışa aktarılamaz!".into());
        }
        let dir = self
            .vault_dir
            .as_ref()
            .ok_or_else(|| "Kalıcı depolama yok: PDF dosyaya yazılamadı.".to_string())?;
        let pdf_bytes = Self::build_pdf_bytes(report)?;
        let json_str = serde_json::to_string_pretty(report)
            .map_err(|e| format!("JSON serileştirme hatası: {e}"))?;

        let pdf_path = dir.join(format!("{}.pdf", report.report_id));
        let json_path = dir.join(format!("{}.signed.json", report.report_id));
        fs::write(&pdf_path, pdf_bytes).map_err(|e| format!("PDF yazılamadı: {e}"))?;
        fs::write(&json_path, json_str).map_err(|e| format!("İmzalı JSON yazılamadı: {e}"))?;

        Ok(ExportPaths {
            pdf_path: pdf_path.to_string_lossy().to_string(),
            json_path: json_path.to_string_lossy().to_string(),
        })
    }

    /// Saf Rust `krilla` ile Türkçe UTF-8 (DejaVu Sans) gömülü A4 PDF üretir.
    pub fn build_pdf_bytes(report: &EvaluationReport) -> Result<Vec<u8>, String> {
        let regular = Font::new(DEJAVU_REGULAR.to_vec().into(), 0)
            .ok_or_else(|| "DejaVuSans.ttf yüklenemedi".to_string())?;
        let bold = Font::new(DEJAVU_BOLD.to_vec().into(), 0)
            .ok_or_else(|| "DejaVuSans-Bold.ttf yüklenemedi".to_string())?;

        let mut doc = Document::new();
        let a4_w = 595.28_f32;
        let a4_h = 841.89_f32;
        let margin = 36.0_f32;
        let mut page = doc.start_page_with(
            PageSettings::from_wh(a4_w, a4_h).ok_or_else(|| "A4 sayfa oluşturulamadı".to_string())?,
        );
        let mut surface = page.surface();

        let dark = rgb::Color::new(30, 32, 43);
        let muted = rgb::Color::new(100, 108, 120);
        let teal = rgb::Color::new(0, 140, 150);
        let status_rgb = if report.is_overall_passed {
            rgb::Color::new(16, 140, 90)
        } else {
            rgb::Color::new(200, 35, 50)
        };

        let mut y = 44.0_f32;
        macro_rules! ensure_space {
            ($needed:expr) => {
                if y + ($needed) > a4_h - 40.0 {
                    surface.finish();
                    page.finish();
                    page = doc.start_page_with(
                        PageSettings::from_wh(a4_w, a4_h)
                            .ok_or_else(|| "A4 sayfa oluşturulamadı".to_string())?,
                    );
                    surface = page.surface();
                    y = 44.0;
                }
            };
        }

        // Kurumsal başlık
        surface.set_fill(Some(Fill {
            paint: muted.into(),
            ..Default::default()
        }));
        for line in [
            FACULTY.to_string(),
            format!("Çok Disiplinli Tasarım Projesi — {GROUP_NAME} • {APP_VERSION}"),
            PROJECT_TITLE.to_string(),
        ] {
            surface.draw_text(
                Point::from_xy(margin, y),
                regular.clone(),
                8.5,
                &line,
                false,
                TextDirection::Auto,
            );
            y += 12.0;
        }

        // Yatay çizgi
        y += 4.0;
        Self::draw_rect(&mut surface, margin, y, a4_w - 2.0 * margin, 1.0, muted);
        y += 22.0;

        // Başlık
        surface.set_fill(Some(Fill {
            paint: dark.into(),
            ..Default::default()
        }));
        let doc_title = if report.is_simulation {
            "Simülasyon Deneme Raporu (Jüri Dışı)"
        } else {
            "Mühürlü Değerlendirme Raporu"
        };
        surface.draw_text(
            Point::from_xy(margin, y),
            bold.clone(),
            16.0,
            doc_title,
            false,
            TextDirection::Auto,
        );
        y += 20.0;

        let env_label = if report.is_simulation {
            "SİMÜLASYON (Sanal Robot)"
        } else {
            "GERÇEK ROBOT (Saha Testi)"
        };
        for (k, v) in [
            ("Rapor No", report.report_id.as_str()),
            ("Test Ortamı", env_label),
            ("Oluşturma (UTC)", report.created_at.as_str()),
            ("Modül Sorumlusu", report.module_responsible.as_str()),
        ] {
            y = Self::draw_kv(&mut surface, &bold, &regular, dark, margin, y, k, v);
        }

        // Sonuç kutusu
        y += 6.0;
        Self::draw_rect(&mut surface, margin, y, a4_w - 2.0 * margin, 26.0, status_rgb);
        surface.set_fill(Some(Fill {
            paint: rgb::Color::new(255, 255, 255).into(),
            ..Default::default()
        }));
        let res_banner = format!(
            "{}   |   Görev Puanı: {} / {}",
            if report.is_overall_passed {
                "GENEL SONUÇ: BAŞARILI"
            } else {
                "GENEL SONUÇ: BAŞARISIZ / EKSİK"
            },
            report.total_score,
            report.max_score
        );
        surface.draw_text(
            Point::from_xy(margin + 10.0, y + 17.0),
            bold.clone(),
            10.5,
            &res_banner,
            false,
            TextDirection::Auto,
        );
        y += 42.0;

        // Hakem kararları tablosu
        surface.set_fill(Some(Fill {
            paint: teal.into(),
            ..Default::default()
        }));
        surface.draw_text(
            Point::from_xy(margin, y),
            bold.clone(),
            11.5,
            "Hakem Kararları",
            false,
            TextDirection::Auto,
        );
        y += 16.0;

        surface.set_fill(Some(Fill {
            paint: dark.into(),
            ..Default::default()
        }));
        for r in &report.results {
            ensure_space!(24.0);
            surface.set_fill(Some(Fill {
                paint: dark.into(),
                ..Default::default()
            }));
            let head = format!(
                "{} • {} • {} (+{} Puan) • {:.1} sn",
                r.test_id,
                r.mission_code,
                if r.is_passed { "GEÇTİ" } else { "KALDI" },
                r.score,
                r.elapsed_seconds
            );
            surface.draw_text(
                Point::from_xy(margin, y),
                bold.clone(),
                8.5,
                &head,
                false,
                TextDirection::Auto,
            );
            y += 11.0;

            for chunk in Self::wrap_text(&r.summary_notes, 92) {
                ensure_space!(12.0);
                surface.set_fill(Some(Fill {
                    paint: dark.into(),
                    ..Default::default()
                }));
                surface.draw_text(
                    Point::from_xy(margin + 8.0, y),
                    regular.clone(),
                    7.8,
                    &chunk,
                    false,
                    TextDirection::Auto,
                );
                y += 10.0;
            }
            y += 4.0;
        }

        // Telemetri & Kamera özeti
        y += 8.0;
        ensure_space!(32.0);
        surface.set_fill(Some(Fill {
            paint: teal.into(),
            ..Default::default()
        }));
        surface.draw_text(
            Point::from_xy(margin, y),
            bold.clone(),
            11.5,
            "Telemetri ve Kamera Özeti",
            false,
            TextDirection::Auto,
        );
        y += 15.0;

        let t_str = report.telemetry_summary.to_string();
        for chunk in Self::wrap_text(&t_str, 95) {
            ensure_space!(12.0);
            surface.set_fill(Some(Fill {
                paint: dark.into(),
                ..Default::default()
            }));
            surface.draw_text(
                Point::from_xy(margin, y),
                regular.clone(),
                7.8,
                &chunk,
                false,
                TextDirection::Auto,
            );
            y += 10.0;
        }
        ensure_space!(14.0);
        y = Self::draw_kv(
            &mut surface,
            &bold,
            &regular,
            dark,
            margin,
            y,
            "Kamera Kare Sayısı",
            &report.vision_frame_count.to_string(),
        );
        let cam_hash = report.vision_log_sha256.as_deref().unwrap_or("—");
        ensure_space!(Self::kv_height(cam_hash));
        y = Self::draw_kv(
            &mut surface,
            &bold,
            &regular,
            dark,
            margin,
            y,
            "Kamera Log SHA-256",
            cam_hash,
        );
        y += 6.0;

        // Kriptografik mühür ve Ed25519 imza
        ensure_space!(30.0);
        surface.set_fill(Some(Fill {
            paint: teal.into(),
            ..Default::default()
        }));
        surface.draw_text(
            Point::from_xy(margin, y),
            bold.clone(),
            11.5,
            "Dijital Mühür ve Ed25519 İmza",
            false,
            TextDirection::Auto,
        );
        y += 15.0;

        for (k, v) in [
            ("İçerik SHA-256", report.digital_seal_hash.as_str()),
            (
                "Önceki Mühür",
                report
                    .previous_report_hash
                    .as_deref()
                    .unwrap_or("— (zincirin ilk raporu)"),
            ),
            ("Ed25519 İmza", report.signature_ed25519.as_deref().unwrap_or("—")),
            ("Açık Anahtar", report.public_key_ed25519.as_deref().unwrap_or("—")),
            (
                "Parmak İzi",
                report.public_key_fingerprint().as_deref().unwrap_or("—"),
            ),
        ] {
            ensure_space!(Self::kv_height(v));
            y = Self::draw_kv(&mut surface, &bold, &regular, dark, margin, y, k, v);
        }

        // Alt bilgi
        if y > a4_h - 32.0 {
            surface.finish();
            page.finish();
            page = doc.start_page_with(
                PageSettings::from_wh(a4_w, a4_h)
                    .ok_or_else(|| "A4 sayfa oluşturulamadı".to_string())?,
            );
            surface = page.surface();
        }

        // Alt bilgi
        surface.set_fill(Some(Fill {
            paint: muted.into(),
            ..Default::default()
        }));
        surface.draw_text(
            Point::from_xy(margin, a4_h - 24.0),
            regular,
            7.2,
            &format!(
                "Doğrulama: Eşlik eden '{}.signed.json' bağlayıcıdır. Mühür: {}...",
                report.report_id,
                &report.digital_seal_hash[..16.min(report.digital_seal_hash.len())]
            ),
            false,
            TextDirection::Auto,
        );

        surface.finish();
        page.finish();
        doc.finish()
            .map_err(|e| format!("PDF oluşturma hatası: {e:?}"))
    }

    fn wrap_chars(s: &str, max_chars: usize) -> Vec<String> {
        if s.is_empty() {
            return vec![String::new()];
        }
        let chars: Vec<char> = s.chars().collect();
        chars
            .chunks(max_chars.max(1))
            .map(|c| c.iter().collect())
            .collect()
    }

    fn kv_height(v: &str) -> f32 {
        let lines = Self::wrap_chars(v, 76).len().max(1);
        (lines as f32) * 10.5 + 3.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_kv(
        surface: &mut krilla::surface::Surface,
        bold: &Font,
        regular: &Font,
        color: rgb::Color,
        x: f32,
        y: f32,
        k: &str,
        v: &str,
    ) -> f32 {
        surface.set_fill(Some(Fill {
            paint: color.into(),
            ..Default::default()
        }));
        surface.draw_text(
            Point::from_xy(x, y),
            bold.clone(),
            8.2,
            k,
            false,
            TextDirection::Auto,
        );
        let chunks = Self::wrap_chars(v, 76);
        let mut cur_y = y;
        for chunk in &chunks {
            surface.draw_text(
                Point::from_xy(x + 115.0, cur_y),
                regular.clone(),
                8.0,
                chunk,
                false,
                TextDirection::Auto,
            );
            cur_y += 10.5;
        }
        cur_y + 3.0
    }

    fn draw_rect(
        surface: &mut krilla::surface::Surface,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: rgb::Color,
    ) {
        if let Some(rect) = Rect::from_xywh(x, y, w, h) {
            let mut pb = PathBuilder::new();
            pb.push_rect(rect);
            if let Some(path) = pb.finish() {
                surface.set_fill(Some(Fill {
                    paint: color.into(),
                    ..Default::default()
                }));
                surface.draw_path(&path);
            }
        }
    }

    fn wrap_text(s: &str, max_chars: usize) -> Vec<String> {
        let mut lines = Vec::new();
        let mut current = String::new();
        for word in s.split_whitespace() {
            if word.chars().count() > max_chars {
                if !current.is_empty() {
                    lines.push(std::mem::take(&mut current));
                }
                for part in Self::wrap_chars(word, max_chars) {
                    lines.push(part);
                }
                continue;
            }
            if current.chars().count() + word.chars().count() + 1 > max_chars && !current.is_empty()
            {
                lines.push(current);
                current = word.to_string();
            } else {
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(word);
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
        lines
    }
}
