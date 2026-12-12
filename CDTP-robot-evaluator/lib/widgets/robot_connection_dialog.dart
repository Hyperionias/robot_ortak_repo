import 'package:flutter/material.dart';
import '../core/app_theme.dart';
import '../services/robot_connection_service.dart';

/// Gerçek Robot Wi-Fi (WS / WSS / UDP / TCP) Bağlantı Diyaloğu
Future<bool?> showRobotConnectionDialog(BuildContext context) {
  return showDialog<bool>(
    context: context,
    builder: (ctx) => const RobotConnectionDialog(),
  );
}

class RobotConnectionDialog extends StatefulWidget {
  const RobotConnectionDialog({super.key});

  @override
  State<RobotConnectionDialog> createState() => _RobotConnectionDialogState();
}

class _RobotConnectionDialogState extends State<RobotConnectionDialog> {
  final RobotConnectionService _connectionService = RobotConnectionService();
  late final TextEditingController _hostController;
  late final TextEditingController _portController;
  late WifiTransportProtocol _selectedProtocol;

  bool _isConnecting = false;
  String? _errorMessage;

  @override
  void initState() {
    super.initState();
    _hostController = TextEditingController(text: _connectionService.host);
    _portController = TextEditingController(text: _connectionService.port.toString());
    _selectedProtocol = _connectionService.activeProtocol;
  }

  @override
  void dispose() {
    _hostController.dispose();
    _portController.dispose();
    super.dispose();
  }

  Future<void> _handleConnectRealRobot() async {
    final host = _hostController.text.trim();
    final port = int.tryParse(_portController.text.trim()) ?? 8080;

    if (host.isEmpty) {
      setState(() {
        _errorMessage = 'Lütfen geçerli bir Robot IP adresi girin.';
      });
      return;
    }

    setState(() {
      _isConnecting = true;
      _errorMessage = null;
    });

    final ok = await _connectionService.connectToRealRobot(
      host: host,
      port: port,
      protocol: _selectedProtocol,
    );

    if (!mounted) return;

    if (ok) {
      Navigator.of(context).pop(true);
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('Robota başarıyla bağlanıldı ($host:$port)'),
          backgroundColor: AppTheme.successGreen,
        ),
      );
    } else {
      setState(() {
        _isConnecting = false;
        _errorMessage =
            '$host:$port adresindeki robota ulaşılamadı.\nRobotun açık olduğundan ve aynı Wi-Fi ağında bulunduğunuzdan emin olun.';
      });
    }
  }

  Future<void> _handleDisconnect() async {
    await _connectionService.disconnect();
    if (!mounted) return;
    Navigator.of(context).pop(false);
    ScaffoldMessenger.of(context).showSnackBar(
      const SnackBar(
        content: Text('Robot bağlantısı sonlandırıldı.'),
        backgroundColor: AppTheme.accentOrange,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final isConnected = _connectionService.isRobotConnected;

    return AlertDialog(
      backgroundColor: AppTheme.darkCard,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: const BorderSide(color: Colors.white12),
      ),
      title: const Row(
        children: [
          Icon(Icons.wifi_tethering, color: AppTheme.primaryTeal, size: 22),
          SizedBox(width: 8),
          Expanded(
            child: Text(
              'Robota Bağlan (Wi-Fi)',
              style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
            ),
          ),
        ],
      ),
      content: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Mevcut Bağlantı Durumu Özeti
            Container(
              width: double.infinity,
              padding: const EdgeInsets.all(10),
              decoration: BoxDecoration(
                color: (isConnected ? AppTheme.successGreen : AppTheme.failRed)
                    .withValues(alpha: 0.12),
                borderRadius: BorderRadius.circular(8),
                border: Border.all(
                  color: (isConnected ? AppTheme.successGreen : AppTheme.failRed)
                      .withValues(alpha: 0.4),
                ),
              ),
              child: Row(
                children: [
                  Icon(
                    isConnected ? Icons.check_circle : Icons.link_off,
                    size: 16,
                    color: isConnected ? AppTheme.successGreen : AppTheme.failRed,
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      isConnected
                          ? (_connectionService.currentMode == ConnectionMode.mockSimulation
                              ? 'Durum: Sanal Robot Bağlı (Simülasyon)'
                              : 'Durum: Gerçek Robot Bağlı (${_connectionService.host}:${_connectionService.port})')
                          : 'Durum: Robota Bağlı Değil',
                      style: TextStyle(
                        fontSize: 11,
                        fontWeight: FontWeight.bold,
                        color: isConnected ? AppTheme.successGreen : AppTheme.failRed,
                      ),
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 14),

            const Text(
              'ROBOT AĞ ADRESİ (ESP32 / MİKROKONTROLCÜ)',
              style: TextStyle(
                fontSize: 10,
                fontWeight: FontWeight.bold,
                color: AppTheme.textMuted,
              ),
            ),
            const SizedBox(height: 8),
            Row(
              children: [
                Expanded(
                  flex: 7,
                  child: TextField(
                    controller: _hostController,
                    enabled: !_isConnecting,
                    style: const TextStyle(fontSize: 13),
                    decoration: InputDecoration(
                      labelText: 'Robot IP Adresi',
                      hintText: '192.168.4.1',
                      isDense: true,
                      filled: true,
                      fillColor: Colors.black26,
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(8),
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  flex: 4,
                  child: TextField(
                    controller: _portController,
                    enabled: !_isConnecting,
                    keyboardType: TextInputType.number,
                    style: const TextStyle(fontSize: 13),
                    decoration: InputDecoration(
                      labelText: 'Port',
                      hintText: '8080',
                      isDense: true,
                      filled: true,
                      fillColor: Colors.black26,
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(8),
                      ),
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 12),

            const Text(
              'İLETİŞİM PROTOKOLÜ (1 HZ TELEMETRİ)',
              style: TextStyle(
                fontSize: 10,
                fontWeight: FontWeight.bold,
                color: AppTheme.textMuted,
              ),
            ),
            const SizedBox(height: 6),
            Wrap(
              spacing: 6,
              runSpacing: 6,
              children: [
                WifiTransportProtocol.webSocket,
                WifiTransportProtocol.webSocketSecure,
                WifiTransportProtocol.udpDatagram,
                WifiTransportProtocol.tcpSocket,
              ].map((proto) {
                final selected = _selectedProtocol == proto;
                return ChoiceChip(
                  label: Text(
                    proto.name.toUpperCase(),
                    style: TextStyle(
                      fontSize: 10,
                      fontWeight: FontWeight.bold,
                      color: selected ? Colors.black : AppTheme.textLight,
                    ),
                  ),
                  selected: selected,
                  selectedColor: AppTheme.primaryTeal,
                  onSelected: _isConnecting
                      ? null
                      : (_) {
                          setState(() {
                            _selectedProtocol = proto;
                          });
                        },
                );
              }).toList(),
            ),

            const SizedBox(height: 10),
            SwitchListTile.adaptive(
              dense: true,
              contentPadding: EdgeInsets.zero,
              activeThumbColor: AppTheme.primaryTeal,
              title: const Text(
                'OWASP HMAC-SHA256 Doğrulama',
                style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600),
              ),
              subtitle: const Text(
                'Gelen telemetri ve kontrol çerçevelerinde HMAC imzası zorunlu',
                style: TextStyle(fontSize: 10, color: AppTheme.textMuted),
              ),
              value: _connectionService.requireHmac,
              onChanged: (_isConnecting || isConnected)
                  ? null
                  : (v) {
                      setState(() {
                        _connectionService.setRequireHmac(v);
                      });
                    },
            ),

            if (_errorMessage != null) ...[
              const SizedBox(height: 12),
              Container(
                width: double.infinity,
                padding: const EdgeInsets.all(10),
                decoration: BoxDecoration(
                  color: AppTheme.failRed.withValues(alpha: 0.15),
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: AppTheme.failRed.withValues(alpha: 0.6)),
                ),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Icon(Icons.error_outline, color: AppTheme.failRed, size: 16),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(
                        _errorMessage!,
                        style: const TextStyle(fontSize: 11, color: Colors.white),
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: _isConnecting ? null : () => Navigator.of(context).pop(null),
          child: const Text('Kapat', style: TextStyle(color: AppTheme.textMuted)),
        ),
        if (isConnected)
          OutlinedButton.icon(
            onPressed: _isConnecting ? null : _handleDisconnect,
            icon: const Icon(Icons.link_off, size: 15, color: AppTheme.failRed),
            label: const Text(
              'Bağlantıyı Kes',
              style: TextStyle(color: AppTheme.failRed, fontSize: 12),
            ),
          ),
        ElevatedButton.icon(
          style: ElevatedButton.styleFrom(
            backgroundColor: AppTheme.primaryTeal,
            foregroundColor: Colors.black,
          ),
          onPressed: _isConnecting ? null : _handleConnectRealRobot,
          icon: _isConnecting
              ? const SizedBox(
                  width: 14,
                  height: 14,
                  child: CircularProgressIndicator(strokeWidth: 2, color: Colors.black),
                )
              : const Icon(Icons.wifi, size: 16),
          label: Text(
            _isConnecting ? 'Bağlanıyor...' : 'Robota Bağlan',
            style: const TextStyle(fontWeight: FontWeight.bold, fontSize: 12),
          ),
        ),
      ],
    );
  }
}
