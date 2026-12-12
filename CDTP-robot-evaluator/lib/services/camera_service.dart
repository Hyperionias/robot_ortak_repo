import 'dart:async';

/// Kameradan tespit edilen hareket durumu (Ölçüt 4.2)
enum MotionClassification {
  staticBalance('STATİK DENGE'),
  movingForward('İLERİ HAREKET'),
  movingBackward('GERİ HAREKET'),
  turningRight('SAĞA DÖNÜŞ'),
  turningLeft('SOLA DÖNÜŞ'),
  recovering('TOPARLANMA'),
  lost('HEDEF KAYIP');

  final String label;
  const MotionClassification(this.label);
}

/// Kamera ve bilgisayarlı görü servisi arayüzü (Faz 3 için temel iskelet)
abstract class ICameraService {
  /// Kameranın çalışıp çalışmadığı
  bool get isCameraInitialized;

  /// Kamera anlık FPS değeri (asgari 15 FPS)
  double get currentFps;

  /// Kameradan hesaplanan anlık yer değiştirme mesafesi (metre)
  double get estimatedDistanceMeters;

  /// Bilgisayarlı görü ile sınıflandırılan anlık hareket
  MotionClassification get currentMotion;

  /// Kamera başlatma
  Future<void> initializeCamera();

  /// Kamera durdurma
  Future<void> stopCamera();

  /// ArUco marker veya renk kalibrasyonu sıfırlama
  void resetTrackingOrigin();
}
