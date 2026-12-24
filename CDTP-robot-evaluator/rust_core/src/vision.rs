use std::f64::consts::PI;

use chrono::Utc;
use kornia_apriltag::{family::TagFamilyKind, AprilTagDecoder, DecodeTagsConfig};
use kornia_image::{Image, ImageSize};
use serde::{Deserialize, Serialize};

use crate::constants::{
    APRILTAG_DEFAULT_ID, APRILTAG_SIZE_CM, APRILTAG_SIZE_METERS, DISTANCE_MAX_METERS,
    DISTANCE_MIN_METERS, DOCK_HALF_CONE_DEG, DOCK_RADIUS_METERS,
};
use crate::models::{round_to, MotionClassification, RobotState, RobotTelemetry, VisionSource};

const DEFAULT_MARKER_PIXEL_WIDTH: f64 = 36.0;
const VELOCITY_ALPHA: f64 = 0.35;
const MOUNT_LEARN_MIN_METERS: f64 = 0.05;
const MOUNT_LEARN_TOLERANCE_RAD: f64 = 25.0 * PI / 180.0;
const CAM_FORWARD_DEADBAND_MPS: f64 = 0.05;
const CAM_TURN_DEADBAND_DPS: f64 = 15.0;
const MAX_LOGGED_FRAMES: usize = 36_000;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisionPoseEstimate {
    pub timestamp_ms: i64,
    pub marker_id: usize,
    pub is_marker_detected: bool,
    pub pixel_center: Point2D,
    pub marker_corners_px: Vec<Point2D>,
    pub marker_pixel_size: f64,
    pub meters_per_pixel: f64,
    pub world_x: f64,
    pub world_y: f64,
    pub heading_deg: f64,
    pub displacement_meters: f64,
    pub velocity_mps: f64,
    pub angular_velocity_dps: f64,
    pub motion_class: MotionClassification,
    pub fps: f64,
    pub source: VisionSource,
    pub image_width: f64,
    pub image_height: f64,
    pub dock_distance_meters: Option<f64>,
    pub in_valid_distance_band: bool,
    pub in_docking_cone: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisionFrameLogEntry {
    pub frame_index: usize,
    pub timestamp_ms: i64,
    pub mission_code: Option<String>,
    pub world_x_m: f64,
    pub world_y_m: f64,
    pub displacement_m: f64,
    pub motion: String,
    pub fps: f64,
    pub detected: bool,
    pub source: VisionSource,
}

/// 3x3 Düzlemsel Homografi: (x_meter, y_meter) <-> (u_px, v_px)
#[derive(Debug, Clone, Copy)]
struct Homography3x3 {
    m: [[f64; 3]; 3],
}

impl Homography3x3 {
    /// 4 karşılıklı noktadan (src -> dst) doğrudan lineer dönüşüm (DLT / 8x8 Gauss eliminasyonu)
    fn from_4_points(src: [Point2D; 4], dst: [Point2D; 4]) -> Option<Self> {
        let mut a = [[0.0_f64; 9]; 8];
        for i in 0..4 {
            let x = src[i].x;
            let y = src[i].y;
            let u = dst[i].x;
            let v = dst[i].y;
            a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
            a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
        }

        // Kısmi pivotlu Gauss-Jordan eliminasyonu
        for col in 0..8 {
            let mut pivot_row = col;
            let mut max_val = a[col][col].abs();
            for row in (col + 1)..8 {
                if a[row][col].abs() > max_val {
                    max_val = a[row][col].abs();
                    pivot_row = row;
                }
            }
            if max_val < 1e-12 {
                return None;
            }
            a.swap(col, pivot_row);
            let diag = a[col][col];
            for j in col..9 {
                a[col][j] /= diag;
            }
            for row in 0..8 {
                if row != col {
                    let factor = a[row][col];
                    if factor.abs() > 1e-15 {
                        for j in col..9 {
                            a[row][j] -= factor * a[col][j];
                        }
                    }
                }
            }
        }

        Some(Self {
            m: [
                [a[0][8], a[1][8], a[2][8]],
                [a[3][8], a[4][8], a[5][8]],
                [a[6][8], a[7][8], 1.0],
            ],
        })
    }

    fn apply(&self, p: Point2D) -> Option<Point2D> {
        let w = self.m[2][0] * p.x + self.m[2][1] * p.y + self.m[2][2];
        if w.abs() < 1e-12 {
            return None;
        }
        Some(Point2D {
            x: (self.m[0][0] * p.x + self.m[0][1] * p.y + self.m[0][2]) / w,
            y: (self.m[1][0] * p.x + self.m[1][1] * p.y + self.m[1][2]) / w,
        })
    }
}

pub struct AprilTagVisionTracker {
    decoder: Option<AprilTagDecoder>,
    decoder_size: (usize, usize),
    pub target_tag_id: usize,
    pub source: VisionSource,
    pub is_camera_initialized: bool,
    pub is_recording: bool,
    pub active_mission_code: Option<String>,
    pub current_fps: f64,
    pub estimated_distance_meters: f64,
    pub current_motion: MotionClassification,
    pub latest_pose: Option<VisionPoseEstimate>,
    pub recorded_frame_logs: Vec<VisionFrameLogEntry>,
    frame_counter: usize,
    pub processed_frames: usize,
    pub detected_frames: usize,

    // Simülasyon / telemetri kaynaklı durum
    origin_world_x: f64,
    origin_world_y: f64,
    prev_world_x: f64,
    prev_world_y: f64,
    prev_heading_deg: f64,
    prev_frame_ts_ms: i64,

    // Gerçek kamera (AprilTag) durumu + Homografi kalibrasyonu
    cam_origin_px: Option<Point2D>,
    cam_origin_world_from_px: Option<Homography3x3>,
    // Dock piksel olarak saklanır: kamera sabitken orijin sıfırlansa da istasyonun yeri değişmez.
    cam_dock_corners_px: Option<Vec<Point2D>>,
    cam_dock_world: Option<Point2D>,
    cam_dock_heading_rad: f64,
    // Etiketin robota montaj açısı (90° katı): sürüş yönünden otomatik öğrenilir.
    cam_mount_offset_rad: f64,
    cam_mount_anchor: Option<(Point2D, RobotState)>,
    cam_last_world: Option<Point2D>,
    cam_last_center_px: Option<Point2D>,
    cam_meters_per_px: f64,
    cam_velocity_mps: f64,
    cam_angular_dps: f64,
    cam_last_heading_deg: f64,
    cam_last_frame_ms: i64,
    last_telemetry_pitch: f64,
    last_telemetry_state: Option<RobotState>,
    /// Gerçek robotta mesafe tekerlek yolu boyuncadır; simülasyonda dünya x koordinatıdır.
    pub odometry_along_track: bool,
}

impl AprilTagVisionTracker {
    pub fn new() -> Self {
        let mpp = (APRILTAG_SIZE_CM / 100.0) / DEFAULT_MARKER_PIXEL_WIDTH;
        let init_pose = VisionPoseEstimate {
            timestamp_ms: Utc::now().timestamp_millis(),
            marker_id: APRILTAG_DEFAULT_ID,
            is_marker_detected: false,
            pixel_center: Point2D { x: 320.0, y: 240.0 },
            marker_corners_px: vec![],
            marker_pixel_size: DEFAULT_MARKER_PIXEL_WIDTH,
            meters_per_pixel: mpp,
            world_x: 0.15,
            world_y: 0.0,
            heading_deg: 0.0,
            displacement_meters: 0.0,
            velocity_mps: 0.0,
            angular_velocity_dps: 0.0,
            motion_class: MotionClassification::StaticBalance,
            fps: 30.0,
            source: VisionSource::TelemetryDerived,
            image_width: 640.0,
            image_height: 480.0,
            dock_distance_meters: None,
            in_valid_distance_band: false,
            in_docking_cone: false,
        };
        Self {
            decoder: None,
            decoder_size: (0, 0),
            target_tag_id: APRILTAG_DEFAULT_ID,
            source: VisionSource::TelemetryDerived,
            is_camera_initialized: false,
            is_recording: false,
            active_mission_code: None,
            current_fps: 30.0,
            estimated_distance_meters: 0.0,
            current_motion: MotionClassification::StaticBalance,
            latest_pose: Some(init_pose),
            recorded_frame_logs: Vec::new(),
            frame_counter: 0,
            processed_frames: 0,
            detected_frames: 0,
            origin_world_x: 0.0,
            origin_world_y: 0.0,
            prev_world_x: 0.0,
            prev_world_y: 0.0,
            prev_heading_deg: 0.0,
            prev_frame_ts_ms: 0,
            cam_origin_px: None,
            cam_origin_world_from_px: None,
            cam_dock_corners_px: None,
            cam_dock_world: None,
            cam_dock_heading_rad: 0.0,
            cam_mount_offset_rad: 0.0,
            cam_mount_anchor: None,
            cam_last_world: None,
            cam_last_center_px: None,
            cam_meters_per_px: 0.0,
            cam_velocity_mps: 0.0,
            cam_angular_dps: 0.0,
            cam_last_heading_deg: 0.0,
            cam_last_frame_ms: 0,
            last_telemetry_pitch: 0.0,
            last_telemetry_state: None,
            odometry_along_track: false,
        }
    }

    pub fn set_source(&mut self, source: VisionSource) {
        if self.source == source {
            return;
        }
        self.source = source;
        self.cam_origin_px = None;
        self.cam_origin_world_from_px = None;
        self.cam_last_world = None;
        self.cam_last_center_px = None;
        self.cam_mount_anchor = None;
        self.cam_velocity_mps = 0.0;
        self.cam_angular_dps = 0.0;
        self.cam_last_frame_ms = 0;
        self.cam_meters_per_px = 0.0;
        self.processed_frames = 0;
        self.detected_frames = 0;
    }

    /// Denetim Düzeltmesi (#10): Oturum kare logları görevler arası korunur; yalnız yeni oturumda silinir.
    pub fn start_recording(&mut self, mission_code: Option<String>, clear_previous: bool) {
        if clear_previous {
            self.recorded_frame_logs.clear();
            self.frame_counter = 0;
        }
        self.active_mission_code = mission_code;
        self.is_recording = true;
    }

    pub fn stop_recording(&mut self) {
        self.is_recording = false;
    }

    pub fn clear_session_logs(&mut self) {
        self.recorded_frame_logs.clear();
        self.frame_counter = 0;
    }

    /// Telemetriden türetilen mesafenin başlangıç noktası (kamera orijinini etkilemez).
    pub fn set_telemetry_origin(&mut self, x: f64, y: f64) {
        self.origin_world_x = x;
        self.origin_world_y = y;
        self.prev_world_x = x;
        self.prev_world_y = y;
    }

    pub fn reset_origin(&mut self, current_world_x: Option<f64>, current_world_y: Option<f64>) {
        if self.source == VisionSource::ApriltagCamera {
            self.cam_origin_px = self.cam_last_center_px;
            self.cam_origin_world_from_px = None; // Bir sonraki tespit edilen karede homografi yeniden sabitlenir
            if let Some(ref pose) = self.latest_pose {
                if pose.is_marker_detected && pose.marker_corners_px.len() == 4 {
                    self.cam_origin_world_from_px =
                        Self::build_pixel_to_meter_homography(&pose.marker_corners_px);
                }
            }
            self.on_world_frame_changed();
            self.estimated_distance_meters = 0.0;
            return;
        }
        self.origin_world_x = current_world_x.unwrap_or_else(|| {
            self.latest_pose
                .as_ref()
                .map(|p| p.world_x)
                .unwrap_or(self.origin_world_x)
        });
        self.origin_world_y = current_world_y.unwrap_or_else(|| {
            self.latest_pose
                .as_ref()
                .map(|p| p.world_y)
                .unwrap_or(0.0)
        });
        self.estimated_distance_meters = 0.0;
    }

    /// Denetim Düzeltmesi (#7): Kamera modunda dock noktası ve yaklaşma yönü vektörü birlikte kalibre edilir.
    pub fn calibrate_dock_at_current_position(&mut self) -> bool {
        if self.source != VisionSource::ApriltagCamera {
            return false;
        }
        let Some(pose) = self.latest_pose.as_ref().filter(|p| {
            p.is_marker_detected
                && p.source == VisionSource::ApriltagCamera
                && p.marker_corners_px.len() == 4
        }) else {
            return false;
        };
        self.cam_dock_corners_px = Some(pose.marker_corners_px.clone());
        self.refresh_dock_world();
        self.cam_dock_world.is_some()
    }

    /// Orijin homografisi değişince eski dünya koordinatları geçersizdir; dock yeniden hesaplanır.
    fn on_world_frame_changed(&mut self) {
        self.cam_last_world = None;
        self.cam_mount_anchor = None;
        self.refresh_dock_world();
    }

    fn refresh_dock_world(&mut self) {
        let (Some(h), Some(corners)) =
            (self.cam_origin_world_from_px, self.cam_dock_corners_px.as_ref())
        else {
            return;
        };
        self.cam_dock_world = h.apply(Self::corner_center(corners));
        self.cam_dock_heading_rad = Self::world_heading(&h, corners).unwrap_or(0.0);
    }

    fn corner_center(corners: &[Point2D]) -> Point2D {
        Point2D {
            x: corners.iter().map(|c| c.x).sum::<f64>() / 4.0,
            y: corners.iter().map(|c| c.y).sum::<f64>() / 4.0,
        }
    }

    /// Etiketin üst kenarının zemin düzlemindeki açısı (telefonun tutuşundan bağımsız).
    fn world_heading(h: &Homography3x3, corners: &[Point2D]) -> Option<f64> {
        let p0 = h.apply(corners[0])?;
        let p1 = h.apply(corners[1])?;
        Some((p1.y - p0.y).atan2(p1.x - p0.x))
    }

    /// Robot düz sürerken hareket yönü ile etiket yönünü karşılaştırıp montaj açısını (0/90/180/270°) bulur.
    fn learn_mount_offset(&mut self, world: Point2D, tag_heading: f64) {
        let state = match self.last_telemetry_state {
            Some(
                st @ (RobotState::MovingForward
                | RobotState::MovingBackward
                | RobotState::StationDocking),
            ) => st,
            _ => {
                self.cam_mount_anchor = None;
                return;
            }
        };
        let Some((from, _)) = self.cam_mount_anchor.filter(|(_, st)| *st == state) else {
            self.cam_mount_anchor = Some((world, state));
            return;
        };
        let (dx, dy) = (world.x - from.x, world.y - from.y);
        if (dx * dx + dy * dy).sqrt() < MOUNT_LEARN_MIN_METERS {
            return;
        }
        let reverse = if state == RobotState::MovingBackward { PI } else { 0.0 };
        let diff = dy.atan2(dx) + reverse - tag_heading;
        let snapped = (diff / (PI / 2.0)).round() * (PI / 2.0);
        if (diff - snapped).abs() <= MOUNT_LEARN_TOLERANCE_RAD {
            self.cam_mount_offset_rad = snapped.rem_euclid(2.0 * PI);
        }
        self.cam_mount_anchor = Some((world, state));
    }

    pub fn is_dock_calibrated(&self) -> bool {
        self.cam_dock_world.is_some()
    }

    pub fn calculate_meters_per_pixel(marker_pixel_width: f64) -> f64 {
        if marker_pixel_width <= 0.1 {
            APRILTAG_SIZE_METERS / DEFAULT_MARKER_PIXEL_WIDTH
        } else {
            APRILTAG_SIZE_METERS / marker_pixel_width
        }
    }

    /// 4 köşe tespitinden piksel -> zemin metre koordinatına 3x3 homografi kurar.
    /// Köşeler: [sol-üst, sağ-üst, sağ-alt, sol-alt] (saat yönünde kare).
    fn build_pixel_to_meter_homography(corners: &[Point2D]) -> Option<Homography3x3> {
        if corners.len() != 4 {
            return None;
        }
        let h = APRILTAG_SIZE_METERS / 2.0;
        // İşaretçi merkezi (0, 0) olacak şekilde 8x8 cm gerçek dünya karesi
        let world_square = [
            Point2D { x: -h, y: -h },
            Point2D { x: h, y: -h },
            Point2D { x: h, y: h },
            Point2D { x: -h, y: h },
        ];
        let px_quad = [corners[0], corners[1], corners[2], corners[3]];
        Homography3x3::from_4_points(px_quad, world_square)
    }

    pub fn classify_motion(
        is_marker_visible: bool,
        pitch_deg: f64,
        signed_forward_mps: f64,
        angular_vel_dps: f64,
        telemetry_state: Option<RobotState>,
    ) -> MotionClassification {
        if !is_marker_visible {
            return MotionClassification::Lost;
        }
        if pitch_deg.abs() >= 6.0 || telemetry_state == Some(RobotState::Recovering) {
            return MotionClassification::Recovering;
        }
        if angular_vel_dps < -12.0 || telemetry_state == Some(RobotState::TurningLeft) {
            return MotionClassification::TurningLeft;
        }
        if angular_vel_dps > 12.0 || telemetry_state == Some(RobotState::TurningRight) {
            return MotionClassification::TurningRight;
        }
        if signed_forward_mps > 0.04 || telemetry_state == Some(RobotState::MovingForward) {
            return MotionClassification::MovingForward;
        }
        if signed_forward_mps < -0.04 || telemetry_state == Some(RobotState::MovingBackward) {
            return MotionClassification::MovingBackward;
        }
        MotionClassification::StaticBalance
    }

    /// Denetim Düzeltmesi (#2): YUV420 Y düzlemi (format=0) ve BGRA8888 (format=1) gri dönüştürücü.
    pub fn extract_gray(
        bytes: &[u8],
        width: usize,
        height: usize,
        bytes_per_row: usize,
        format: u8,
    ) -> Result<Vec<u8>, String> {
        if width == 0 || height == 0 {
            return Err("Geçersiz görüntü boyutu".into());
        }
        if format == 1 {
            // BGRA8888 (iOS)
            let min_stride = width * 4;
            if bytes_per_row < min_stride || bytes.len() < bytes_per_row * (height - 1) + min_stride
            {
                return Err("BGRA8888 tampon boyutu yetersiz".into());
            }
            let mut out = Vec::with_capacity(width * height);
            for r in 0..height {
                let row = &bytes[r * bytes_per_row..r * bytes_per_row + min_stride];
                for px in row.chunks_exact(4) {
                    // ITU-R BT.601 luma (B=px[0], G=px[1], R=px[2])
                    let y = ((77 * px[2] as u32 + 150 * px[1] as u32 + 29 * px[0] as u32) >> 8)
                        as u8;
                    out.push(y);
                }
            }
            return Ok(out);
        }

        // YUV420 Y düzlemi (Android)
        if bytes_per_row < width || bytes.len() < bytes_per_row * (height - 1) + width {
            return Err("YUV420 Y düzlemi tampon boyutu yetersiz".into());
        }
        if bytes_per_row == width && bytes.len() == width * height {
            return Ok(bytes.to_vec());
        }
        let mut out = Vec::with_capacity(width * height);
        for r in 0..height {
            let start = r * bytes_per_row;
            out.extend_from_slice(&bytes[start..start + width]);
        }
        Ok(out)
    }

    /// Ham kamera karesini `kornia-apriltag` (Tag36H11) ile çözer ve poz kestirimi üretir.
    pub fn process_camera_frame(
        &mut self,
        bytes: &[u8],
        width: usize,
        height: usize,
        bytes_per_row: usize,
        format: u8,
        timestamp_ms: Option<i64>,
    ) -> Result<VisionPoseEstimate, String> {
        let gray = Self::extract_gray(bytes, width, height, bytes_per_row, format)?;
        self.process_gray_frame(&gray, width, height, timestamp_ms)
    }

    pub fn process_gray_frame(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
        timestamp_ms: Option<i64>,
    ) -> Result<VisionPoseEstimate, String> {
        self.source = VisionSource::ApriltagCamera;
        let size = ImageSize { width, height };
        if self.decoder.is_none() || self.decoder_size != (width, height) {
            let cfg = DecodeTagsConfig::new(vec![TagFamilyKind::Tag36H11])
                .map_err(|e| format!("AprilTag yapılandırma hatası: {e:?}"))?;
            let dec = AprilTagDecoder::new(cfg, size)
                .map_err(|e| format!("AprilTagDecoder başlatma hatası: {e:?}"))?;
            self.decoder = Some(dec);
            self.decoder_size = (width, height);
        }

        let img = Image::<u8, 1>::new(size, gray.to_vec())
            .map_err(|e| format!("kornia-image hatası: {e:?}"))?;
        let dec = self.decoder.as_mut().unwrap();
        let detections = dec
            .decode(&img)
            .map_err(|e| format!("AprilTag decode hatası: {e:?}"))?;
        dec.clear();

        // Hedef ID'yi ara; bulunamazsa ilk tespit edilen Tag36H11 işaretçisini al (saha esnekliği)
        let chosen = detections
            .iter()
            .find(|d| d.id as usize == self.target_tag_id)
            .or_else(|| detections.first());

        self.processed_frames += 1;
        let estimate = if let Some(det) = chosen {
            self.detected_frames += 1;
            // `quad.corners` görüntü konumuna göre sıralıdır ve etiketin dönüşünü taşımaz (90° belirsizlik).
            // Çözülen dönüşü içeren homografi ile etiketin kendi köşeleri [TL, TR, BR, BL] alınır.
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .into_iter()
                .map(|(x, y)| {
                    let p = det.quad.homography_project(x, y);
                    Point2D {
                        x: p.x as f64,
                        y: p.y as f64,
                    }
                })
                .collect();
            self.process_marker_detection(
                true,
                det.id as usize,
                corners,
                width as f64,
                height as f64,
                timestamp_ms,
            )
        } else {
            self.process_marker_detection(
                false,
                self.target_tag_id,
                vec![],
                width as f64,
                height as f64,
                timestamp_ms,
            )
        };

        if self.processed_frames > 300 {
            self.processed_frames /= 2;
            self.detected_frames /= 2;
        }
        Ok(estimate)
    }

    pub fn process_marker_detection(
        &mut self,
        detected: bool,
        marker_id: usize,
        corners: Vec<Point2D>,
        image_width: f64,
        image_height: f64,
        timestamp_ms: Option<i64>,
    ) -> VisionPoseEstimate {
        self.source = VisionSource::ApriltagCamera;
        self.is_camera_initialized = true;
        let now_ms = timestamp_ms.unwrap_or_else(|| Utc::now().timestamp_millis());
        let dt_sec = if self.cam_last_frame_ms > 0 {
            ((now_ms - self.cam_last_frame_ms) as f64 / 1000.0).max(0.001)
        } else {
            1.0 / 30.0
        };
        self.cam_last_frame_ms = now_ms;
        let instant_fps = 1.0 / dt_sec;
        self.current_fps = self.current_fps * 0.8 + instant_fps * 0.2;

        let estimate = if !detected || corners.len() != 4 {
            self.cam_velocity_mps *= 0.5;
            self.cam_angular_dps *= 0.5;
            self.current_motion = MotionClassification::Lost;
            self.lost_camera_pose(now_ms, image_width, image_height)
        } else {
            let center = Point2D {
                x: corners.iter().map(|c| c.x).sum::<f64>() / 4.0,
                y: corners.iter().map(|c| c.y).sum::<f64>() / 4.0,
            };
            let mut side = 0.0;
            for i in 0..4 {
                let a = corners[i];
                let b = corners[(i + 1) % 4];
                side += ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
            }
            side /= 4.0;
            let instant_mpp = Self::calculate_meters_per_pixel(side);
            self.cam_meters_per_px = if self.cam_meters_per_px <= 0.0 {
                instant_mpp
            } else {
                self.cam_meters_per_px * 0.9 + instant_mpp * 0.1
            };

            let top = Point2D {
                x: corners[1].x - corners[0].x,
                y: corners[1].y - corners[0].y,
            };
            let heading = top.y.atan2(top.x) * 180.0 / PI;

            if self.cam_origin_px.is_none() {
                self.cam_origin_px = Some(center);
            }
            if self.cam_origin_world_from_px.is_none() {
                self.cam_origin_world_from_px = Self::build_pixel_to_meter_homography(&corners);
                self.on_world_frame_changed();
            }

            // Denetim Düzeltmesi (#1): Başlangıç karesinden kurulan düzlemsel homografi ile
            // eğik tripod perspektifinde dahi gerçek metre koordinatı (world_x, world_y).
            let origin_px = self.cam_origin_px.unwrap();
            let world_pt = self
                .cam_origin_world_from_px
                .and_then(|h| h.apply(center))
                .unwrap_or_else(|| Point2D {
                    x: (center.x - origin_px.x) * self.cam_meters_per_px,
                    y: (center.y - origin_px.y) * self.cam_meters_per_px,
                });

            let displacement = (world_pt.x.powi(2) + world_pt.y.powi(2)).sqrt();
            self.estimated_distance_meters = round_to(displacement, 3);

            let tag_heading = self
                .cam_origin_world_from_px
                .and_then(|h| Self::world_heading(&h, &corners))
                .unwrap_or(heading * PI / 180.0);
            self.learn_mount_offset(world_pt, tag_heading);

            if let Some(prev_world) = self.cam_last_world {
                let dx = world_pt.x - prev_world.x;
                let dy = world_pt.y - prev_world.y;
                let forward = tag_heading + self.cam_mount_offset_rad;
                let signed = dx * forward.cos() + dy * forward.sin();
                self.cam_velocity_mps =
                    self.cam_velocity_mps * (1.0 - VELOCITY_ALPHA) + (signed / dt_sec) * VELOCITY_ALPHA;

                let mut dh = heading - self.cam_last_heading_deg;
                if dh > 180.0 {
                    dh -= 360.0;
                }
                if dh < -180.0 {
                    dh += 360.0;
                }
                self.cam_angular_dps =
                    self.cam_angular_dps * (1.0 - VELOCITY_ALPHA) + (dh / dt_sec) * VELOCITY_ALPHA;
            }

            self.cam_last_world = Some(world_pt);
            self.cam_last_center_px = Some(center);
            self.cam_last_heading_deg = heading;

            let v = if self.cam_velocity_mps.abs() < CAM_FORWARD_DEADBAND_MPS {
                0.0
            } else {
                self.cam_velocity_mps
            };
            let w = if self.cam_angular_dps.abs() < CAM_TURN_DEADBAND_DPS {
                0.0
            } else {
                self.cam_angular_dps
            };

            let recovery_hint = if self.last_telemetry_state == Some(RobotState::Recovering) {
                Some(RobotState::Recovering)
            } else {
                None
            };
            self.current_motion =
                Self::classify_motion(true, self.last_telemetry_pitch, v, w, recovery_hint);

            let (dock_dist, in_cone) = self.evaluate_camera_dock_cone(world_pt);

            VisionPoseEstimate {
                timestamp_ms: now_ms,
                marker_id,
                is_marker_detected: true,
                pixel_center: center,
                marker_corners_px: corners,
                marker_pixel_size: side,
                meters_per_pixel: self.cam_meters_per_px,
                world_x: world_pt.x,
                world_y: world_pt.y,
                heading_deg: heading,
                displacement_meters: self.estimated_distance_meters,
                velocity_mps: v,
                angular_velocity_dps: w,
                motion_class: self.current_motion,
                fps: self.current_fps,
                source: VisionSource::ApriltagCamera,
                image_width,
                image_height,
                dock_distance_meters: dock_dist,
                in_valid_distance_band: displacement >= DISTANCE_MIN_METERS
                    && displacement <= DISTANCE_MAX_METERS,
                in_docking_cone: in_cone,
            }
        };

        self.record_frame(&estimate);
        self.latest_pose = Some(estimate.clone());
        estimate
    }

    /// Denetim Düzeltmesi (#7): Kamera modunda hem `r <= 0.30 m` hem de `90° (±45°)` yaklaşma konisi denetlenir.
    fn evaluate_camera_dock_cone(&self, world_pt: Point2D) -> (Option<f64>, bool) {
        let Some(dock) = self.cam_dock_world else {
            return (None, false);
        };
        let dx = world_pt.x - dock.x;
        let dy = world_pt.y - dock.y;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > DOCK_RADIUS_METERS {
            return (Some(dist), false);
        }
        if dist < 0.03 {
            // Çok yakınsa açı kararsızlığını yoksay
            return (Some(dist), true);
        }
        // Robot istasyona önü dönük oturur ve arkasından yaklaşır; kalibrasyonda ters de durabilir.
        // Bu yüzden koni robotun boylamasına ekseninde aranır, yandan yaklaşma reddedilir.
        let axis = self.cam_dock_heading_rad + self.cam_mount_offset_rad;
        let dot = ((dx * axis.cos() + dy * axis.sin()) / dist).abs();
        let angle_deg = dot.clamp(-1.0, 1.0).acos() * 180.0 / PI;
        (Some(dist), angle_deg <= DOCK_HALF_CONE_DEG)
    }

    fn lost_camera_pose(&self, ts: i64, w: f64, h: f64) -> VisionPoseEstimate {
        VisionPoseEstimate {
            timestamp_ms: ts,
            marker_id: self.target_tag_id,
            is_marker_detected: false,
            pixel_center: self.cam_last_center_px.unwrap_or(Point2D { x: 0.0, y: 0.0 }),
            marker_corners_px: vec![],
            marker_pixel_size: 0.0,
            meters_per_pixel: self.cam_meters_per_px,
            world_x: self.latest_pose.as_ref().map(|p| p.world_x).unwrap_or(0.0),
            world_y: self.latest_pose.as_ref().map(|p| p.world_y).unwrap_or(0.0),
            heading_deg: self.cam_last_heading_deg,
            displacement_meters: self.estimated_distance_meters,
            velocity_mps: 0.0,
            angular_velocity_dps: 0.0,
            motion_class: MotionClassification::Lost,
            fps: self.current_fps,
            source: VisionSource::ApriltagCamera,
            image_width: w,
            image_height: h,
            dock_distance_meters: None,
            in_valid_distance_band: false,
            in_docking_cone: false,
        }
    }

    pub fn sync_with_telemetry(&mut self, telemetry: &RobotTelemetry, world_y: f64) -> VisionPoseEstimate {
        self.last_telemetry_pitch = telemetry.pitch_deg;
        self.last_telemetry_state = Some(telemetry.robot_state);
        if self.source == VisionSource::ApriltagCamera {
            return match &self.latest_pose {
                Some(p) if p.source == VisionSource::ApriltagCamera => p.clone(),
                _ => self.lost_camera_pose(telemetry.timestamp_ms, 640.0, 480.0),
            };
        }
        self.process_frame_from_world_state(
            telemetry.distance_traveled_m,
            world_y,
            // Telemetride pozitif yaw = SOL (firmware odometrisi); görüntü ekseninde pozitif = SAĞ.
            -telemetry.yaw_deg,
            telemetry.pitch_deg,
            Some(telemetry.robot_state),
            true,
            DEFAULT_MARKER_PIXEL_WIDTH,
            Some(telemetry.timestamp_ms),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn process_frame_from_world_state(
        &mut self,
        world_x: f64,
        world_y: f64,
        yaw_deg: f64,
        pitch_deg: f64,
        robot_state: Option<RobotState>,
        is_marker_detected: bool,
        marker_pixel_width: f64,
        timestamp_ms: Option<i64>,
    ) -> VisionPoseEstimate {
        self.is_camera_initialized = true;
        let now_ms = timestamp_ms.unwrap_or_else(|| Utc::now().timestamp_millis());
        let dt_sec = if self.prev_frame_ts_ms > 0 {
            ((now_ms - self.prev_frame_ts_ms) as f64 / 1000.0).max(0.016)
        } else {
            0.033
        };
        let instant_fps = (1.0 / dt_sec).clamp(15.0, 60.0);
        self.current_fps = self.current_fps * 0.8 + instant_fps * 0.2;

        let mpp = Self::calculate_meters_per_pixel(marker_pixel_width);
        let px = (150.0 + world_x / mpp).clamp(0.0, 1280.0);
        let py = (360.0 + world_y / mpp).clamp(0.0, 720.0);
        let center = Point2D { x: px, y: py };

        let dx_w = world_x - self.origin_world_x;
        let dy_w = world_y - self.origin_world_y;
        let disp = (dx_w * dx_w + dy_w * dy_w).sqrt();
        self.estimated_distance_meters = round_to(disp, 3);

        let step_dx = world_x - self.prev_world_x;
        let step_dy = world_y - self.prev_world_y;
        let yaw_rad = yaw_deg * PI / 180.0;
        let signed_dist = if self.odometry_along_track {
            step_dx
        } else {
            step_dx * yaw_rad.cos() + step_dy * yaw_rad.sin()
        };
        let signed_speed = signed_dist / dt_sec;

        let mut d_yaw = yaw_deg - self.prev_heading_deg;
        if d_yaw > 180.0 {
            d_yaw -= 360.0;
        }
        if d_yaw < -180.0 {
            d_yaw += 360.0;
        }
        let angular_vel = d_yaw / dt_sec;

        self.prev_world_x = world_x;
        self.prev_world_y = world_y;
        self.prev_heading_deg = yaw_deg;
        self.prev_frame_ts_ms = now_ms;

        self.current_motion = Self::classify_motion(
            is_marker_detected,
            pitch_deg,
            signed_speed,
            angular_vel,
            robot_state,
        );

        let dist_from_dock = (world_x * world_x + world_y * world_y).sqrt();
        let cone_angle_deg = world_y.abs().atan2(world_x.max(0.01)) * 180.0 / PI;
        let in_cone = dist_from_dock <= DOCK_RADIUS_METERS && cone_angle_deg <= DOCK_HALF_CONE_DEG;

        let half = marker_pixel_width / 2.0;
        let cos_a = yaw_rad.cos();
        let sin_a = yaw_rad.sin();
        let corners = [(-half, -half), (half, -half), (half, half), (-half, half)]
            .into_iter()
            .map(|(lx, ly)| Point2D {
                x: center.x + lx * cos_a - ly * sin_a,
                y: center.y + lx * sin_a + ly * cos_a,
            })
            .collect();

        let estimate = VisionPoseEstimate {
            timestamp_ms: now_ms,
            marker_id: self.target_tag_id,
            is_marker_detected,
            pixel_center: center,
            marker_corners_px: corners,
            marker_pixel_size: marker_pixel_width,
            meters_per_pixel: mpp,
            world_x,
            world_y,
            heading_deg: yaw_deg,
            displacement_meters: self.estimated_distance_meters,
            velocity_mps: signed_speed,
            angular_velocity_dps: angular_vel,
            motion_class: self.current_motion,
            fps: self.current_fps,
            source: VisionSource::TelemetryDerived,
            image_width: 1280.0,
            image_height: 720.0,
            dock_distance_meters: Some(dist_from_dock),
            in_valid_distance_band: self.estimated_distance_meters >= DISTANCE_MIN_METERS
                && self.estimated_distance_meters <= DISTANCE_MAX_METERS,
            in_docking_cone: in_cone,
        };

        self.record_frame(&estimate);
        self.latest_pose = Some(estimate.clone());
        estimate
    }

    fn record_frame(&mut self, estimate: &VisionPoseEstimate) {
        self.frame_counter += 1;
        if self.is_recording {
            self.recorded_frame_logs.push(VisionFrameLogEntry {
                frame_index: self.frame_counter,
                timestamp_ms: estimate.timestamp_ms,
                mission_code: self.active_mission_code.clone(),
                world_x_m: round_to(estimate.world_x, 3),
                world_y_m: round_to(estimate.world_y, 3),
                displacement_m: round_to(estimate.displacement_meters, 3),
                motion: estimate.motion_class.label().to_string(),
                fps: round_to(estimate.fps, 1),
                detected: estimate.is_marker_detected,
                source: estimate.source,
            });
            if self.recorded_frame_logs.len() > MAX_LOGGED_FRAMES {
                self.recorded_frame_logs.remove(0);
            }
        }
    }

    pub fn detection_rate(&self) -> f64 {
        if self.processed_frames == 0 {
            0.0
        } else {
            self.detected_frames as f64 / self.processed_frames as f64
        }
    }
}
