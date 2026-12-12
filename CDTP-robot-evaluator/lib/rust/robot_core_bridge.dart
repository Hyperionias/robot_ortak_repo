import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:typed_data';
import 'package:ffi/ffi.dart';

typedef _FreeStrNative = Void Function(Pointer<Utf8>);
typedef _FreeStrDart = void Function(Pointer<Utf8>);

typedef _CreateNative = Pointer<Void> Function(Pointer<Utf8>, Pointer<Utf8>, Bool);
typedef _CreateDart = Pointer<Void> Function(Pointer<Utf8>, Pointer<Utf8>, bool);

typedef _DestroyNative = Void Function(Pointer<Void>);
typedef _DestroyDart = void Function(Pointer<Void>);

typedef _OneArgNative = Pointer<Utf8> Function(Pointer<Void>);
typedef _OneArgDart = Pointer<Utf8> Function(Pointer<Void>);

typedef _ConnectRealNative = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Utf8>, Uint16, Pointer<Utf8>);
typedef _ConnectRealDart = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Utf8>, int, Pointer<Utf8>);

typedef _SimStepNative = Pointer<Utf8> Function(Pointer<Void>, Double, Bool);
typedef _SimStepDart = Pointer<Utf8> Function(Pointer<Void>, double, bool);

typedef _SimControlNative = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Utf8>, Double, Double, Bool, Double);
typedef _SimControlDart = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Utf8>, double, double, bool, double);

typedef _SendCmdNative = Pointer<Utf8> Function(Pointer<Void>, Pointer<Utf8>, Pointer<Utf8>);
typedef _SendCmdDart = Pointer<Utf8> Function(Pointer<Void>, Pointer<Utf8>, Pointer<Utf8>);

typedef _ProcessFrameNative = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Uint8>, IntPtr, IntPtr, IntPtr, IntPtr, Uint8);
typedef _ProcessFrameDart = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Uint8>, int, int, int, int, int);

typedef _VisionActionNative = Pointer<Utf8> Function(Pointer<Void>, Pointer<Utf8>, Int32);
typedef _VisionActionDart = Pointer<Utf8> Function(Pointer<Void>, Pointer<Utf8>, int);

typedef _ArbiterStartNative = Pointer<Utf8> Function(Pointer<Void>, Pointer<Utf8>, Bool);
typedef _ArbiterStartDart = Pointer<Utf8> Function(Pointer<Void>, Pointer<Utf8>, bool);

typedef _TwoStrNative = Pointer<Utf8> Function(Pointer<Void>, Pointer<Utf8>);
typedef _TwoStrDart = Pointer<Utf8> Function(Pointer<Void>, Pointer<Utf8>);

typedef _BoolArgNative = Pointer<Utf8> Function(Pointer<Void>, Bool);
typedef _BoolArgDart = Pointer<Utf8> Function(Pointer<Void>, bool);

/// Saf Rust çekirdeğine (`robot_core`) bağlanan `dart:ffi` köprüsü.
/// Tüm görüntü işleme (kornia-apriltag), ağ (Tokio WS/TCP/UDP), OWASP güvenlik,
/// hakem kuralları, simülasyon ve PDF/Ed25519 raporlama burada yürütülür.
class RobotCoreBridge {
  static RobotCoreBridge? _instance;
  factory RobotCoreBridge({
    String? vaultDir,
    String? sharedSecret,
    bool requireHmac = true,
  }) {
    return _instance ??= RobotCoreBridge._internal(
      vaultDir: vaultDir,
      sharedSecret: sharedSecret,
      requireHmac: requireHmac,
    );
  }

  final DynamicLibrary _lib;
  Pointer<Void> _engine = nullptr;

  late final _FreeStrDart _freeStr;
  late final _CreateDart _create;
  late final _DestroyDart _destroy;
  late final _OneArgDart _getSnapshot;
  late final _ConnectRealDart _connectReal;
  late final _OneArgDart _connectSim;
  late final _OneArgDart _disconnect;
  late final _SimStepDart _simStep;
  late final _SimControlDart _simControl;
  late final _SendCmdDart _sendCmd;
  late final _ProcessFrameDart _processFrame;
  late final _VisionActionDart _visionAction;
  late final _ArbiterStartDart _arbiterStart;
  late final _OneArgDart _arbiterStop;
  late final _BoolArgDart _arbiterClearResults;
  late final _OneArgDart _reportGen;
  late final _BoolArgDart _reportGenMode;
  late final _OneArgDart _reportList;
  late final _TwoStrDart _reportExport;
  late final _TwoStrDart _reportDelete;
  late final _BoolArgDart _reportClearVault;

  Pointer<Uint8>? _frameBuf;
  int _frameBufCap = 0;

  RobotCoreBridge._internal({
    String? vaultDir,
    String? sharedSecret,
    bool requireHmac = true,
  }) : _lib = _openLibrary() {
    _freeStr = _lib.lookupFunction<_FreeStrNative, _FreeStrDart>('robot_core_free_string');
    _create = _lib.lookupFunction<_CreateNative, _CreateDart>('robot_core_create');
    _destroy = _lib.lookupFunction<_DestroyNative, _DestroyDart>('robot_core_destroy');
    _getSnapshot = _lib.lookupFunction<_OneArgNative, _OneArgDart>('robot_core_get_snapshot');
    _connectReal =
        _lib.lookupFunction<_ConnectRealNative, _ConnectRealDart>('robot_core_connect_real');
    _connectSim =
        _lib.lookupFunction<_OneArgNative, _OneArgDart>('robot_core_connect_simulation');
    _disconnect = _lib.lookupFunction<_OneArgNative, _OneArgDart>('robot_core_disconnect');
    _simStep = _lib.lookupFunction<_SimStepNative, _SimStepDart>('robot_core_sim_step');
    _simControl =
        _lib.lookupFunction<_SimControlNative, _SimControlDart>('robot_core_sim_control');
    _sendCmd = _lib.lookupFunction<_SendCmdNative, _SendCmdDart>('robot_core_send_command');
    _processFrame = _lib.lookupFunction<_ProcessFrameNative, _ProcessFrameDart>(
        'robot_core_vision_process_frame');
    _visionAction =
        _lib.lookupFunction<_VisionActionNative, _VisionActionDart>('robot_core_vision_action');
    _arbiterStart =
        _lib.lookupFunction<_ArbiterStartNative, _ArbiterStartDart>('robot_core_arbiter_start');
    _arbiterStop = _lib.lookupFunction<_OneArgNative, _OneArgDart>('robot_core_arbiter_stop');
    _arbiterClearResults = _lib.lookupFunction<_BoolArgNative, _BoolArgDart>(
        'robot_core_arbiter_clear_results');
    _reportGen = _lib.lookupFunction<_OneArgNative, _OneArgDart>('robot_core_report_generate');
    _reportGenMode = _lib.lookupFunction<_BoolArgNative, _BoolArgDart>(
        'robot_core_report_generate_mode');
    _reportList = _lib.lookupFunction<_OneArgNative, _OneArgDart>('robot_core_report_list');
    _reportExport =
        _lib.lookupFunction<_TwoStrNative, _TwoStrDart>('robot_core_report_export');
    _reportDelete =
        _lib.lookupFunction<_TwoStrNative, _TwoStrDart>('robot_core_report_delete');
    _reportClearVault =
        _lib.lookupFunction<_BoolArgNative, _BoolArgDart>('robot_core_report_clear_vault');

    initEngine(
      vaultDir: vaultDir ?? '',
      sharedSecret: sharedSecret ?? '',
      requireHmac: requireHmac,
    );
  }

  static DynamicLibrary _openLibrary() {
    if (Platform.isAndroid) {
      return DynamicLibrary.open('librobot_core.so');
    }
    if (Platform.isIOS) {
      return DynamicLibrary.process();
    }
    if (Platform.isWindows) {
      final sep = Platform.pathSeparator;
      final cwd = Directory.current.path;
      final candidates = [
        '$cwd${sep}rust_core${sep}target${sep}release${sep}robot_core.dll',
        '$cwd${sep}rust_core${sep}target${sep}debug${sep}robot_core.dll',
        '$cwd${sep}robot_core.dll',
        'robot_core.dll',
      ];
      for (final p in candidates) {
        if (File(p).existsSync()) {
          return DynamicLibrary.open(p);
        }
      }
      return DynamicLibrary.open('robot_core.dll');
    }
    if (Platform.isLinux) {
      final sep = Platform.pathSeparator;
      final cwd = Directory.current.path;
      final candidates = [
        '$cwd${sep}rust_core${sep}target${sep}release${sep}librobot_core.so',
        '$cwd${sep}rust_core${sep}target${sep}debug${sep}librobot_core.so',
        '$cwd${sep}librobot_core.so',
        'librobot_core.so',
      ];
      for (final p in candidates) {
        if (File(p).existsSync()) {
          return DynamicLibrary.open(p);
        }
      }
      return DynamicLibrary.open('librobot_core.so');
    }
    if (Platform.isMacOS) {
      final sep = Platform.pathSeparator;
      final cwd = Directory.current.path;
      final candidates = [
        '$cwd${sep}rust_core${sep}target${sep}release${sep}librobot_core.dylib',
        '$cwd${sep}rust_core${sep}target${sep}debug${sep}librobot_core.dylib',
        '$cwd${sep}librobot_core.dylib',
        'librobot_core.dylib',
      ];
      for (final p in candidates) {
        if (File(p).existsSync()) {
          return DynamicLibrary.open(p);
        }
      }
      return DynamicLibrary.open('librobot_core.dylib');
    }
    throw UnsupportedError('Platform desteklenmiyor');
  }

  void initEngine({
    required String vaultDir,
    String sharedSecret = '',
    bool requireHmac = true,
  }) {
    if (_engine != nullptr) {
      _destroy(_engine);
      _engine = nullptr;
    }
    final vPtr = vaultDir.toNativeUtf8();
    final sPtr = sharedSecret.toNativeUtf8();
    try {
      _engine = _create(vPtr, sPtr, requireHmac);
      if (_engine == nullptr) {
        throw StateError('Rust robot_core_create başarısız oldu');
      }
    } finally {
      calloc.free(vPtr);
      calloc.free(sPtr);
    }
  }

  dynamic _unwrapJson(Pointer<Utf8> ptr) {
    try {
      final raw = ptr.toDartString();
      final decoded = jsonDecode(raw) as Map<String, dynamic>;
      if (decoded['ok'] == true) {
        return decoded['data'];
      }
      throw StateError(decoded['error']?.toString() ?? 'Rust core hatası');
    } finally {
      _freeStr(ptr);
    }
  }

  Map<String, dynamic> getSnapshot() =>
      Map<String, dynamic>.from(_unwrapJson(_getSnapshot(_engine)) as Map);

  bool connectReal(String host, int port, String protocol) {
    final hPtr = host.toNativeUtf8();
    final pPtr = protocol.toNativeUtf8();
    try {
      return _unwrapJson(_connectReal(_engine, hPtr, port, pPtr)) == true;
    } finally {
      calloc.free(hPtr);
      calloc.free(pPtr);
    }
  }

  Map<String, dynamic> connectSimulation() =>
      Map<String, dynamic>.from(_unwrapJson(_connectSim(_engine)) as Map);

  Map<String, dynamic> disconnect() =>
      Map<String, dynamic>.from(_unwrapJson(_disconnect(_engine)) as Map);

  Map<String, dynamic> simStep(double dtSeconds, {bool emitTelemetry = false}) =>
      Map<String, dynamic>.from(
          _unwrapJson(_simStep(_engine, dtSeconds, emitTelemetry)) as Map);

  Map<String, dynamic> simControl(
    String action, {
    double forward = 0.0,
    double turn = 0.0,
    bool brake = false,
    double impulseDeg = 0.0,
  }) {
    final aPtr = action.toNativeUtf8();
    try {
      return Map<String, dynamic>.from(
          _unwrapJson(_simControl(_engine, aPtr, forward, turn, brake, impulseDeg))
              as Map);
    } finally {
      calloc.free(aPtr);
    }
  }

  bool sendCommand(String command, {Map<String, dynamic>? params}) {
    final cPtr = command.toNativeUtf8();
    final pPtr = (params != null ? jsonEncode(params) : '').toNativeUtf8();
    try {
      return _unwrapJson(_sendCmd(_engine, cPtr, pPtr)) == true;
    } finally {
      calloc.free(cPtr);
      calloc.free(pPtr);
    }
  }

  Map<String, dynamic> processCameraFrame(
    Uint8List bytes,
    int width,
    int height,
    int bytesPerRow, {
    int format = 0, // 0: YUV420 Y-plane, 1: BGRA8888
  }) {
    if (_frameBuf == null || _frameBufCap < bytes.length) {
      if (_frameBuf != null) calloc.free(_frameBuf!);
      _frameBuf = calloc<Uint8>(bytes.length);
      _frameBufCap = bytes.length;
    }
    _frameBuf!.asTypedList(bytes.length).setAll(0, bytes);
    return Map<String, dynamic>.from(
      _unwrapJson(
        _processFrame(_engine, _frameBuf!, bytes.length, width, height, bytesPerRow, format),
      ) as Map,
    );
  }

  dynamic visionAction(String action, {int tagId = -1}) {
    final aPtr = action.toNativeUtf8();
    try {
      return _unwrapJson(_visionAction(_engine, aPtr, tagId));
    } finally {
      calloc.free(aPtr);
    }
  }

  Map<String, dynamic> arbiterStart(String missionCode, {bool resetG4 = false}) {
    final mPtr = missionCode.toNativeUtf8();
    try {
      return Map<String, dynamic>.from(
          _unwrapJson(_arbiterStart(_engine, mPtr, resetG4)) as Map);
    } finally {
      calloc.free(mPtr);
    }
  }

  Map<String, dynamic> arbiterStop() =>
      Map<String, dynamic>.from(_unwrapJson(_arbiterStop(_engine)) as Map);

  Map<String, dynamic> arbiterClearResults({required bool isSimulation}) =>
      Map<String, dynamic>.from(_unwrapJson(_arbiterClearResults(_engine, isSimulation)) as Map);

  Map<String, dynamic> reportGenerate() =>
      Map<String, dynamic>.from(_unwrapJson(_reportGen(_engine)) as Map);

  Map<String, dynamic> reportGenerateForMode({required bool isSimulation}) =>
      Map<String, dynamic>.from(_unwrapJson(_reportGenMode(_engine, isSimulation)) as Map);

  Map<String, dynamic> reportList() =>
      Map<String, dynamic>.from(_unwrapJson(_reportList(_engine)) as Map);

  Map<String, dynamic> reportExport(String reportId) {
    final rPtr = reportId.toNativeUtf8();
    try {
      return Map<String, dynamic>.from(_unwrapJson(_reportExport(_engine, rPtr)) as Map);
    } finally {
      calloc.free(rPtr);
    }
  }

  bool reportDelete(String reportId) {
    final rPtr = reportId.toNativeUtf8();
    try {
      return _unwrapJson(_reportDelete(_engine, rPtr)) == true;
    } finally {
      calloc.free(rPtr);
    }
  }

  int reportClearVault({required bool isSimulation}) {
    final data = Map<String, dynamic>.from(
        _unwrapJson(_reportClearVault(_engine, isSimulation)) as Map);
    return (data['deleted'] as num?)?.toInt() ?? 0;
  }

  void dispose() {
    if (_frameBuf != null) {
      calloc.free(_frameBuf!);
      _frameBuf = null;
      _frameBufCap = 0;
    }
    if (_engine != nullptr) {
      _destroy(_engine);
      _engine = nullptr;
    }
  }
}
