import 'dart:io';
import 'package:flutter/services.dart';
import 'package:path_provider/path_provider.dart';

class PdfDownloadResult {
  final String fileName;
  final String displayPath;
  final String? contentUri;

  const PdfDownloadResult({
    required this.fileName,
    required this.displayPath,
    this.contentUri,
  });
}

/// Üretilen PDF raporunu telefonun İndirilenler (Downloads) klasörüne kaydeder ve açar.
class PdfDownloadService {
  static const MethodChannel _channel =
      MethodChannel('tr.edu.yildiz.eef.robot_evaluator/pdf_downloader');

  static Future<PdfDownloadResult> savePdfToDownloads({
    required String sourcePath,
    required String fileName,
  }) async {
    final src = File(sourcePath);
    if (!src.existsSync()) {
      throw StateError('PDF dosyası bulunamadı: $sourcePath');
    }

    if (Platform.isAndroid) {
      final res = await _channel.invokeMapMethod<String, dynamic>(
        'savePdfToDownloads',
        {
          'sourcePath': sourcePath,
          'fileName': fileName,
        },
      );
      if (res == null) {
        throw StateError('Android PDF kaydetme sonucu boş döndü.');
      }
      return PdfDownloadResult(
        fileName: res['fileName']?.toString() ?? fileName,
        displayPath: res['savedPath']?.toString() ?? 'İndirilenler/$fileName',
        contentUri: res['contentUri']?.toString(),
      );
    }

    if (Platform.isWindows || Platform.isLinux || Platform.isMacOS) {
      final dir = (await getDownloadsDirectory()) ?? await getApplicationDocumentsDirectory();
      if (!dir.existsSync()) {
        dir.createSync(recursive: true);
      }
      final dest = File('${dir.path}${Platform.pathSeparator}$fileName');
      await src.copy(dest.path);
      return PdfDownloadResult(
        fileName: fileName,
        displayPath: dest.path,
      );
    }

    return PdfDownloadResult(
      fileName: fileName,
      displayPath: sourcePath,
    );
  }

  static Future<bool> openPdf(PdfDownloadResult res) async {
    if (Platform.isAndroid && res.contentUri != null) {
      final ok = await _channel.invokeMethod<bool>('openContentUri', {
        'uri': res.contentUri,
        'mimeType': 'application/pdf',
      });
      return ok == true;
    }
    return false;
  }
}
