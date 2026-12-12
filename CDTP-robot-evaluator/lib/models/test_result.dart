import 'mission_type.dart';

/// Bireysel alt test veya görev değerlendirme sonucu
class TestResult {
  final String testId;
  final MissionType missionType;
  final bool isPassed;
  final int score; // 0 veya 5 puan (Ö4 rubrik)
  final double elapsedSeconds;
  final double? measuredDistanceMeters;
  final double? maxPitchDeviationDeg;
  final String summaryNotes;
  final DateTime executedAt;
  final bool isSimulation;

  const TestResult({
    required this.testId,
    required this.missionType,
    required this.isPassed,
    required this.score,
    required this.elapsedSeconds,
    this.measuredDistanceMeters,
    this.maxPitchDeviationDeg,
    required this.summaryNotes,
    required this.executedAt,
    this.isSimulation = false,
  });

  Map<String, dynamic> toJson() {
    return {
      'test_id': testId,
      'mission_code': missionType.code,
      'mission_title': missionType.title,
      'is_passed': isPassed,
      'score': score,
      'elapsed_seconds': double.parse(elapsedSeconds.toStringAsFixed(2)),
      'measured_distance_m': measuredDistanceMeters != null
          ? double.parse(measuredDistanceMeters!.toStringAsFixed(3))
          : null,
      'max_pitch_deviation_deg': maxPitchDeviationDeg != null
          ? double.parse(maxPitchDeviationDeg!.toStringAsFixed(2))
          : null,
      'summary_notes': summaryNotes,
      'executed_at': executedAt.toIso8601String(),
      if (isSimulation) 'is_simulation': true,
    };
  }

  factory TestResult.fromJson(Map<String, dynamic> json) {
    MissionType parseMission(String? code) {
      for (final m in MissionType.values) {
        if (m.code == code) return m;
      }
      return MissionType.staticBalance;
    }

    return TestResult(
      testId: json['test_id'] as String? ?? 'TEST-000',
      missionType: parseMission(json['mission_code'] as String?),
      isPassed: json['is_passed'] as bool? ?? false,
      score: (json['score'] as num?)?.toInt() ?? 0,
      elapsedSeconds: (json['elapsed_seconds'] as num?)?.toDouble() ?? 0.0,
      measuredDistanceMeters: (json['measured_distance_m'] as num?)?.toDouble(),
      maxPitchDeviationDeg: (json['max_pitch_deviation_deg'] as num?)?.toDouble(),
      summaryNotes: json['summary_notes'] as String? ?? '',
      executedAt: json['executed_at'] != null
          ? DateTime.tryParse(json['executed_at'] as String) ?? DateTime.now()
          : DateTime.now(),
      isSimulation: json['is_simulation'] as bool? ?? false,
    );
  }
}
