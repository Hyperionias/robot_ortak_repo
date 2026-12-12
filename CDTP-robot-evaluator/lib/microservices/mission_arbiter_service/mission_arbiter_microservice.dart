import 'dart:async';
import '../../models/mission_type.dart';
import '../../models/test_result.dart';
import '../../rust/robot_core_bridge.dart';
import '../../services/mission_evaluator_service.dart';

class MissionLiveProgress {
  final MissionType mission;
  final bool isEvaluating;
  final double elapsedSeconds;
  final String currentStepTitle;
  final String statusDetail;
  final double measuredDistanceMeters;
  final double maxPitchDeviationDeg;
  final double? commandReactionSeconds;
  final double? chargeDetectionSeconds;
  final double? chargeTurnoffSeconds;
  final int completedTrials;
  final int totalTrials;
  final int currentScore;
  final List<String> checklistItems;
  final List<bool> checklistStates;
  final bool hasFailedEarly;
  final String? failureReason;

  const MissionLiveProgress({
    required this.mission,
    required this.isEvaluating,
    required this.elapsedSeconds,
    required this.currentStepTitle,
    required this.statusDetail,
    this.measuredDistanceMeters = 0.0,
    this.maxPitchDeviationDeg = 0.0,
    this.commandReactionSeconds,
    this.chargeDetectionSeconds,
    this.chargeTurnoffSeconds,
    this.completedTrials = 0,
    this.totalTrials = 1,
    this.currentScore = 0,
    this.checklistItems = const [],
    this.checklistStates = const [],
    this.hasFailedEarly = false,
    this.failureReason,
  });

  factory MissionLiveProgress.fromJson(Map<String, dynamic> json) {
    final code = json['mission_code']?.toString() ?? 'GÖREV_1';
    final mission = MissionType.values.firstWhere(
      (m) => m.code == code,
      orElse: () => MissionType.staticBalance,
    );
    return MissionLiveProgress(
      mission: mission,
      isEvaluating: json['is_evaluating'] as bool? ?? false,
      elapsedSeconds: (json['elapsed_seconds'] as num?)?.toDouble() ?? 0.0,
      currentStepTitle: json['current_step_title']?.toString() ?? 'Hazır',
      statusDetail: json['status_detail']?.toString() ?? '',
      measuredDistanceMeters: (json['measured_distance_meters'] as num?)?.toDouble() ?? 0.0,
      maxPitchDeviationDeg: (json['max_pitch_deviation_deg'] as num?)?.toDouble() ?? 0.0,
      commandReactionSeconds: (json['command_reaction_seconds'] as num?)?.toDouble(),
      chargeDetectionSeconds: (json['charge_detection_seconds'] as num?)?.toDouble(),
      chargeTurnoffSeconds: (json['charge_turnoff_seconds'] as num?)?.toDouble(),
      completedTrials: (json['completed_trials'] as num?)?.toInt() ?? 0,
      totalTrials: (json['total_trials'] as num?)?.toInt() ?? 1,
      currentScore: (json['current_score'] as num?)?.toInt() ?? 0,
      checklistItems:
          (json['checklist_items'] as List<dynamic>?)?.map((e) => e.toString()).toList() ??
              const [],
      checklistStates:
          (json['checklist_states'] as List<dynamic>?)?.map((e) => e == true).toList() ??
              const [],
      hasFailedEarly: json['has_failed_early'] as bool? ?? false,
      failureReason: json['failure_reason']?.toString(),
    );
  }
}

/// Rust çekirdeğindeki `MissionArbiter` motorunun Dart köprüsü.
class MissionArbiterMicroservice implements IMissionEvaluatorService {
  static final MissionArbiterMicroservice _instance = MissionArbiterMicroservice._internal();
  factory MissionArbiterMicroservice() => _instance;
  MissionArbiterMicroservice._internal();

  final RobotCoreBridge _bridge = RobotCoreBridge();
  final StreamController<TestResult> _resultController =
      StreamController<TestResult>.broadcast();
  final StreamController<MissionLiveProgress> _progressController =
      StreamController<MissionLiveProgress>.broadcast();
  final StreamController<List<TestResult>> _resultsListController =
      StreamController<List<TestResult>>.broadcast();

  MissionType? _activeMission;
  MissionLiveProgress _currentProgress = const MissionLiveProgress(
    mission: MissionType.staticBalance,
    isEvaluating: false,
    elapsedSeconds: 0.0,
    currentStepTitle: 'Hazır',
    statusDetail: 'Görev seçiniz.',
  );
  List<TestResult> _completedResults = [];
  int _g4PassedTrialsCount = 0;
  List<bool> _g4TrialResults = [];

  @override
  MissionType? get activeMission => _activeMission;

  @override
  bool get isEvaluating => _currentProgress.isEvaluating;

  @override
  Stream<TestResult> get resultStream => _resultController.stream;

  Stream<MissionLiveProgress> get progressStream => _progressController.stream;
  Stream<List<TestResult>> get resultsListStream => _resultsListController.stream;
  MissionLiveProgress get currentProgress => _currentProgress;
  List<TestResult> get completedResults => List.unmodifiable(_completedResults);
  int get g4PassedTrialsCount => _g4PassedTrialsCount;
  List<bool> get g4TrialResults => List.unmodifiable(_g4TrialResults);

  List<TestResult> resultsForMode({required bool isSimulation}) =>
      _completedResults.where((r) => r.isSimulation == isSimulation).toList();

  int clearPendingResults({required bool isSimulation}) {
    final res = _bridge.arbiterClearResults(isSimulation: isSimulation);
    final removed = (res['removed'] as num?)?.toInt() ?? 0;
    if (res['snapshot'] is Map) {
      applySnapshot(Map<String, dynamic>.from(res['snapshot'] as Map));
    } else {
      applySnapshot(_bridge.getSnapshot());
    }
    return removed;
  }

  @override
  void startMission(MissionType mission, {bool resetG4Trials = false}) {
    _activeMission = mission;
    final p = _bridge.arbiterStart(mission.code, resetG4: resetG4Trials);
    _currentProgress = MissionLiveProgress.fromJson(p);
    if (!_progressController.isClosed) {
      _progressController.add(_currentProgress);
    }
  }

  @override
  Future<TestResult> stopMission() async {
    final json = _bridge.arbiterStop();
    final result = TestResult.fromJson(json);
    final snap = _bridge.getSnapshot();
    applySnapshot(snap);
    if (!_resultController.isClosed) {
      _resultController.add(result);
    }
    return result;
  }

  void applySnapshot(Map<String, dynamic> snap) {
    if (snap['arbiter_progress'] is Map) {
      _currentProgress = MissionLiveProgress.fromJson(
          Map<String, dynamic>.from(snap['arbiter_progress'] as Map));
      if (!_progressController.isClosed) {
        _progressController.add(_currentProgress);
      }
    }
    if (snap['arbiter_results'] is List) {
      _completedResults = (snap['arbiter_results'] as List<dynamic>)
          .map((e) => TestResult.fromJson(Map<String, dynamic>.from(e as Map)))
          .toList();
      if (!_resultsListController.isClosed) {
        _resultsListController.add(List.unmodifiable(_completedResults));
      }
    }
    _g4PassedTrialsCount = (snap['g4_passed_trials'] as num?)?.toInt() ?? 0;
    if (snap['g4_trial_results'] is List) {
      _g4TrialResults =
          (snap['g4_trial_results'] as List<dynamic>).map((e) => e == true).toList();
    }
  }

  void dispose() {
    _resultController.close();
    _progressController.close();
    _resultsListController.close();
  }
}
