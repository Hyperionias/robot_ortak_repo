use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::Connector;

use crate::constants::{DEFAULT_WS_HOST, DEFAULT_WS_PORT};
use crate::models::{round_to, RobotTelemetry, WifiTransportProtocol};
use crate::security::OwaspSecurityGuard;

pub const EMPTY_SHA256_HEX: &str =
    "E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855";

#[derive(Debug, Clone, Copy)]
pub struct ReconnectConfig {
    pub initial_delay_ms: u64,
    pub max_delay_ms: u64,
    pub max_retries: usize,
}

impl Default for ReconnectConfig {
    fn default() -> Self {
        Self {
            initial_delay_ms: 500,
            max_delay_ms: 8000,
            max_retries: 10,
        }
    }
}

pub fn compute_backoff_ms(attempt: usize, initial_ms: u64, max_ms: u64) -> u64 {
    let shift = attempt.min(10) as u32;
    let base = initial_ms.saturating_mul(1u64 << shift).min(max_ms);
    let jitter_pct: f64 = rand::thread_rng().gen_range(-0.20..=0.20);
    let jittered = (base as f64) * (1.0 + jitter_pct);
    jittered.round().max(1.0) as u64
}

#[derive(Debug)]
struct PinnedSha256CertVerifier {
    expected_sha256_hex: String,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for PinnedSha256CertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let mut hasher = Sha256::new();
        hasher.update(end_entity.as_ref());
        let actual_hex = hex::encode(hasher.finalize());
        if OwaspSecurityGuard::constant_time_eq(&actual_hex, &self.expected_sha256_hex) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General(
                "OWASP TLS Pinning Hatası: Sunucu sertifikası SHA-256 parmak izi uyuşmuyor".into(),
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::PeerIncompatible(
            rustls::PeerIncompatible::Tls12NotOffered,
        ))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Yalnızca TLS 1.3 kabul eden ClientConfig oluşturur; opsiyonel SHA-256 sertifika pinning uygular.
pub fn build_tls13_client_config(pinned_cert_sha256: Option<&str>) -> Result<ClientConfig, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    if let Some(raw_pin) = pinned_cert_sha256 {
        let pin: String = raw_pin
            .trim()
            .chars()
            .filter(|c| *c != ':')
            .collect::<String>()
            .to_lowercase();
        if pin.len() != 64 || !pin.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("Geçersiz SHA-256 sertifika pin değeri (64 hex karakter bekleniyor).".into());
        }
        if pin.eq_ignore_ascii_case(EMPTY_SHA256_HEX) {
            return Err(
                "Boş string SHA-256 değeri (E3B0C442...) sertifika pinning için kabul edilmez."
                    .into(),
            );
        }
        let verifier = Arc::new(PinnedSha256CertVerifier {
            expected_sha256_hex: pin,
            provider: provider.clone(),
        });
        let cfg = ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| format!("TLS 1.3 yapılandırma hatası: {e}"))?
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_no_client_auth();
        return Ok(cfg);
    }

    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| format!("TLS 1.3 yapılandırma hatası: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth()
        .pipe(Ok)
}

trait PipeOk: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}
impl<T> PipeOk for T {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportLinkMetrics {
    pub active_protocol: WifiTransportProtocol,
    pub rtt_ms: i64,
    pub received_packets: usize,
    pub dropped_packets: usize,
    pub corrupted_packets: usize,
    pub reconnect_attempts: usize,
    pub sent_commands: usize,
    pub acked_commands: usize,
    pub is_circuit_breaker_open: bool,
}

impl Default for TransportLinkMetrics {
    fn default() -> Self {
        Self {
            active_protocol: WifiTransportProtocol::WebSocket,
            rtt_ms: 14,
            received_packets: 0,
            dropped_packets: 0,
            corrupted_packets: 0,
            reconnect_attempts: 0,
            sent_commands: 0,
            acked_commands: 0,
            is_circuit_breaker_open: false,
        }
    }
}

impl TransportLinkMetrics {
    pub fn packet_loss_rate(&self) -> f64 {
        let total = self.received_packets + self.dropped_packets;
        if total == 0 {
            0.0
        } else {
            round_to(self.dropped_packets as f64 / total as f64, 4)
        }
    }
}

#[derive(Debug, Clone)]
pub enum TransportEvent {
    Connected,
    Connecting,
    Disconnected,
    Unhealthy,
    Telemetry(RobotTelemetry),
}

struct TransportSharedState {
    host: String,
    port: u16,
    protocol: WifiTransportProtocol,
    pinned_cert_sha256: Option<String>,
    reconnect_config: ReconnectConfig,
    metrics: TransportLinkMetrics,
    last_packet_id: i64,
    last_ping_sent_ms: i64,
    missed_pings: usize,
    has_received_valid_frame: bool,
    pending_acks: HashMap<String, oneshot::Sender<bool>>,
    event_queue: Vec<TransportEvent>,
}

pub struct HardwareTransport {
    runtime: tokio::runtime::Runtime,
    state: Arc<Mutex<TransportSharedState>>,
    outbound_tx: Arc<Mutex<Option<mpsc::UnboundedSender<String>>>>,
    stop_tx: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    security: Arc<Mutex<OwaspSecurityGuard>>,
}

enum SessionOutcome {
    Stopped,
    Broken,
}

impl HardwareTransport {
    pub fn new(security: Arc<Mutex<OwaspSecurityGuard>>) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("Tokio runtime build failed");
        Self {
            runtime,
            state: Arc::new(Mutex::new(TransportSharedState {
                host: DEFAULT_WS_HOST.to_string(),
                port: DEFAULT_WS_PORT,
                protocol: WifiTransportProtocol::WebSocket,
                pinned_cert_sha256: None,
                reconnect_config: ReconnectConfig::default(),
                metrics: TransportLinkMetrics::default(),
                last_packet_id: -1,
                last_ping_sent_ms: 0,
                missed_pings: 0,
                has_received_valid_frame: false,
                pending_acks: HashMap::new(),
                event_queue: Vec::new(),
            })),
            outbound_tx: Arc::new(Mutex::new(None)),
            stop_tx: Arc::new(Mutex::new(None)),
            security,
        }
    }

    pub fn set_pinned_cert_sha256(&self, pin: Option<String>) -> Result<(), String> {
        if let Some(ref p) = pin {
            let _ = build_tls13_client_config(Some(p))?;
        }
        self.state.lock().unwrap().pinned_cert_sha256 = pin;
        Ok(())
    }

    pub fn set_reconnect_config(&self, cfg: ReconnectConfig) {
        self.state.lock().unwrap().reconnect_config = cfg;
    }

    pub fn metrics(&self) -> TransportLinkMetrics {
        self.state.lock().unwrap().metrics.clone()
    }

    pub fn drain_events(&self) -> Vec<TransportEvent> {
        let mut st = self.state.lock().unwrap();
        std::mem::take(&mut st.event_queue)
    }

    pub fn reset_packet_stats(&self) {
        let mut st = self.state.lock().unwrap();
        st.last_packet_id = -1;
        st.metrics.received_packets = 0;
        st.metrics.dropped_packets = 0;
        st.metrics.corrupted_packets = 0;
        st.metrics.sent_commands = 0;
        st.metrics.acked_commands = 0;
    }

    async fn open_ws_stream(
        url: &str,
        secure: bool,
        pin: Option<&str>,
    ) -> Result<
        tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>,
        String,
    > {
        let connector = if secure {
            let cfg = build_tls13_client_config(pin)?;
            Some(Connector::Rustls(Arc::new(cfg)))
        } else {
            None
        };
        let ws_future =
            tokio_tungstenite::connect_async_tls_with_config(url, None, false, connector);
        let (ws_stream, _) = tokio::time::timeout(Duration::from_millis(2500), ws_future)
            .await
            .map_err(|_| "WebSocket bağlantı zaman aşımı (2500 ms)".to_string())?
            .map_err(|e| format!("WebSocket bağlantı hatası: {e}"))?;
        Ok(ws_stream)
    }

    async fn run_ws_session(
        ws_stream: tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<TcpStream>,
        >,
        out_rx: &mut mpsc::UnboundedReceiver<String>,
        stop_rx: &mut oneshot::Receiver<()>,
        state: &Arc<Mutex<TransportSharedState>>,
        security: &Arc<Mutex<OwaspSecurityGuard>>,
    ) -> SessionOutcome {
        let (mut write, mut read) = ws_stream.split();
        let mut hb = tokio::time::interval(Duration::from_millis(500));
        loop {
            tokio::select! {
                _ = &mut *stop_rx => return SessionOutcome::Stopped,
                msg_opt = out_rx.recv() => {
                    let Some(msg_text) = msg_opt else {
                        return SessionOutcome::Stopped;
                    };
                    if write.send(Message::Text(msg_text.into())).await.is_err() {
                        return SessionOutcome::Broken;
                    }
                }
                _ = hb.tick() => {
                    let now = Utc::now().timestamp_millis();
                    let ping = serde_json::json!({"type":"PING","timestamp_ms":now}).to_string();
                    {
                        let mut st = state.lock().unwrap();
                        st.last_ping_sent_ms = now;
                        st.missed_pings += 1;
                        if st.missed_pings > 3 {
                            st.event_queue.push(TransportEvent::Connecting);
                        }
                    }
                    if write.send(Message::Text(ping.into())).await.is_err() {
                        return SessionOutcome::Broken;
                    }
                }
                incoming = read.next() => {
                    match incoming {
                        Some(Ok(Message::Text(txt))) => {
                            Self::process_raw_frame_shared(state, security, txt.as_str());
                        }
                        Some(Ok(Message::Binary(bin))) => {
                            if let Ok(txt) = std::str::from_utf8(&bin) {
                                Self::process_raw_frame_shared(state, security, txt);
                            }
                        }
                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => {
                            return SessionOutcome::Broken;
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    async fn run_tcp_session(
        stream: TcpStream,
        out_rx: &mut mpsc::UnboundedReceiver<String>,
        stop_rx: &mut oneshot::Receiver<()>,
        state: &Arc<Mutex<TransportSharedState>>,
        security: &Arc<Mutex<OwaspSecurityGuard>>,
    ) -> SessionOutcome {
        let (mut reader, mut writer) = stream.into_split();
        let mut read_buf = [0u8; 4096];
        let mut line_acc = String::new();
        let mut hb = tokio::time::interval(Duration::from_millis(500));
        loop {
            tokio::select! {
                _ = &mut *stop_rx => return SessionOutcome::Stopped,
                msg_opt = out_rx.recv() => {
                    let Some(msg_text) = msg_opt else {
                        return SessionOutcome::Stopped;
                    };
                    let framed = format!("{msg_text}\n");
                    if writer.write_all(framed.as_bytes()).await.is_err() {
                        return SessionOutcome::Broken;
                    }
                }
                _ = hb.tick() => {
                    let now = Utc::now().timestamp_millis();
                    let ping = format!("{{\"type\":\"PING\",\"timestamp_ms\":{now}}}\n");
                    {
                        let mut st = state.lock().unwrap();
                        st.last_ping_sent_ms = now;
                        st.missed_pings += 1;
                        if st.missed_pings > 3 {
                            st.event_queue.push(TransportEvent::Connecting);
                        }
                    }
                    if writer.write_all(ping.as_bytes()).await.is_err() {
                        return SessionOutcome::Broken;
                    }
                }
                res = reader.read(&mut read_buf) => {
                    match res {
                        Ok(0) | Err(_) => return SessionOutcome::Broken,
                        Ok(n) => {
                            line_acc.push_str(&String::from_utf8_lossy(&read_buf[..n]));
                            while let Some(pos) = line_acc.find('\n') {
                                let frame = line_acc[..pos].trim().to_string();
                                line_acc.drain(..=pos);
                                if !frame.is_empty() {
                                    Self::process_raw_frame_shared(state, security, &frame);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn connect(
        &self,
        protocol: WifiTransportProtocol,
        host: String,
        port: u16,
    ) -> Result<bool, String> {
        self.disconnect();
        self.security.lock().unwrap().reset_sequence_tracking();
        let (pin_opt, recon_cfg) = {
            let mut st = self.state.lock().unwrap();
            st.host = host.clone();
            st.port = port;
            st.protocol = protocol;
            st.metrics.active_protocol = protocol;
            st.metrics.reconnect_attempts = 0;
            st.metrics.is_circuit_breaker_open = false;
            st.missed_pings = 0;
            st.has_received_valid_frame = false;
            (st.pinned_cert_sha256.clone(), st.reconnect_config)
        };

        let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
        let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
        *self.outbound_tx.lock().unwrap() = Some(out_tx);
        *self.stop_tx.lock().unwrap() = Some(stop_tx);

        let state = self.state.clone();
        let security = self.security.clone();

        let connect_res: Result<bool, String> = self.runtime.block_on(async {
            match protocol {
                WifiTransportProtocol::WebSocket | WifiTransportProtocol::WebSocketSecure => {
                    let secure = protocol == WifiTransportProtocol::WebSocketSecure;
                    let scheme = if secure { "wss" } else { "ws" };
                    let url = format!("{scheme}://{host}:{port}/telemetry");
                    let ws_stream = Self::open_ws_stream(&url, secure, pin_opt.as_deref()).await?;

                    state.lock().unwrap().event_queue.push(TransportEvent::Connected);

                    tokio::spawn(async move {
                        let mut current_stream = Some(ws_stream);
                        loop {
                            if let Some(stream) = current_stream.take() {
                                match Self::run_ws_session(
                                    stream,
                                    &mut out_rx,
                                    &mut stop_rx,
                                    &state,
                                    &security,
                                )
                                .await
                                {
                                    SessionOutcome::Stopped => break,
                                    SessionOutcome::Broken => {
                                        state
                                            .lock()
                                            .unwrap()
                                            .event_queue
                                            .push(TransportEvent::Connecting);
                                    }
                                }
                            }

                            let mut reconnected = false;
                            for attempt in 0..recon_cfg.max_retries {
                                let delay = compute_backoff_ms(
                                    attempt,
                                    recon_cfg.initial_delay_ms,
                                    recon_cfg.max_delay_ms,
                                );
                                tokio::select! {
                                    _ = &mut stop_rx => return,
                                    _ = tokio::time::sleep(Duration::from_millis(delay)) => {}
                                }
                                state.lock().unwrap().metrics.reconnect_attempts += 1;
                                if let Ok(stream) =
                                    Self::open_ws_stream(&url, secure, pin_opt.as_deref()).await
                                {
                                    security.lock().unwrap().reset_sequence_tracking();
                                    let mut st = state.lock().unwrap();
                                    st.missed_pings = 0;
                                    st.last_packet_id = -1;
                                    st.event_queue.push(TransportEvent::Connected);
                                    current_stream = Some(stream);
                                    reconnected = true;
                                    break;
                                }
                            }
                            if !reconnected {
                                let mut st = state.lock().unwrap();
                                st.metrics.is_circuit_breaker_open = true;
                                st.event_queue.push(TransportEvent::Unhealthy);
                                st.event_queue.push(TransportEvent::Disconnected);
                                break;
                            }
                        }
                    });
                    Ok(true)
                }
                WifiTransportProtocol::TcpSocket => {
                    let addr = format!("{host}:{port}");
                    let tcp_future = TcpStream::connect(&addr);
                    let stream = tokio::time::timeout(Duration::from_millis(2500), tcp_future)
                        .await
                        .map_err(|_| "TCP bağlantı zaman aşımı (2500 ms)".to_string())?
                        .map_err(|e| format!("TCP bağlantı hatası: {e}"))?;

                    state.lock().unwrap().event_queue.push(TransportEvent::Connected);

                    tokio::spawn(async move {
                        let mut current_stream = Some(stream);
                        loop {
                            if let Some(s) = current_stream.take() {
                                match Self::run_tcp_session(
                                    s,
                                    &mut out_rx,
                                    &mut stop_rx,
                                    &state,
                                    &security,
                                )
                                .await
                                {
                                    SessionOutcome::Stopped => break,
                                    SessionOutcome::Broken => {
                                        state
                                            .lock()
                                            .unwrap()
                                            .event_queue
                                            .push(TransportEvent::Connecting);
                                    }
                                }
                            }

                            let mut reconnected = false;
                            for attempt in 0..recon_cfg.max_retries {
                                let delay = compute_backoff_ms(
                                    attempt,
                                    recon_cfg.initial_delay_ms,
                                    recon_cfg.max_delay_ms,
                                );
                                tokio::select! {
                                    _ = &mut stop_rx => return,
                                    _ = tokio::time::sleep(Duration::from_millis(delay)) => {}
                                }
                                state.lock().unwrap().metrics.reconnect_attempts += 1;
                                if let Ok(Ok(s)) = tokio::time::timeout(
                                    Duration::from_millis(2500),
                                    TcpStream::connect(&addr),
                                )
                                .await
                                {
                                    security.lock().unwrap().reset_sequence_tracking();
                                    let mut st = state.lock().unwrap();
                                    st.missed_pings = 0;
                                    st.last_packet_id = -1;
                                    st.event_queue.push(TransportEvent::Connected);
                                    current_stream = Some(s);
                                    reconnected = true;
                                    break;
                                }
                            }
                            if !reconnected {
                                let mut st = state.lock().unwrap();
                                st.metrics.is_circuit_breaker_open = true;
                                st.event_queue.push(TransportEvent::Unhealthy);
                                st.event_queue.push(TransportEvent::Disconnected);
                                break;
                            }
                        }
                    });
                    Ok(true)
                }
                WifiTransportProtocol::UdpDatagram => {
                    let target: SocketAddr = format!("{host}:{port}")
                        .parse()
                        .map_err(|e| format!("Geçersiz UDP adresi {host}:{port}: {e}"))?;
                    let sock = UdpSocket::bind("0.0.0.0:0")
                        .await
                        .map_err(|e| format!("UDP soketi açılamadı: {e}"))?;
                    sock.connect(target)
                        .await
                        .map_err(|e| format!("UDP hedefe bağlanamadı: {e}"))?;

                    let ping = serde_json::json!({"type":"PING","timestamp_ms":Utc::now().timestamp_millis()}).to_string();
                    let _ = sock.send(ping.as_bytes()).await;
                    state.lock().unwrap().event_queue.push(TransportEvent::Connecting);

                    let task_state = state.clone();
                    let task_security = security.clone();
                    tokio::spawn(async move {
                        let mut buf = [0u8; 4096];
                        let mut hb = tokio::time::interval(Duration::from_millis(500));
                        loop {
                            tokio::select! {
                                _ = &mut stop_rx => break,
                                Some(msg_text) = out_rx.recv() => {
                                    let _ = sock.send(msg_text.as_bytes()).await;
                                }
                                _ = hb.tick() => {
                                    let now = Utc::now().timestamp_millis();
                                    let ping = serde_json::json!({"type":"PING","timestamp_ms":now}).to_string();
                                    task_state.lock().unwrap().last_ping_sent_ms = now;
                                    let _ = sock.send(ping.as_bytes()).await;
                                }
                                res = sock.recv(&mut buf) => {
                                    match res {
                                        Ok(n) if n > 0 => {
                                            let text = String::from_utf8_lossy(&buf[..n]);
                                            Self::process_raw_frame_shared(&task_state, &task_security, &text);
                                        }
                                        Err(_) => break,
                                        _ => {}
                                    }
                                }
                            }
                        }
                    });
                    let deadline = tokio::time::Instant::now() + Duration::from_millis(1200);
                    while tokio::time::Instant::now() < deadline {
                        if state.lock().unwrap().has_received_valid_frame {
                            return Ok(true);
                        }
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                    Ok(false)
                }
                WifiTransportProtocol::RestHttp => {
                    Err("REST protokolü kalıcı telemetri akışı için desteklenmiyor; WS/TCP/UDP seçin.".into())
                }
            }
        });

        match connect_res {
            Ok(true) => Ok(true),
            Ok(false) => {
                self.disconnect();
                Ok(false)
            }
            Err(e) => {
                self.disconnect();
                Err(e)
            }
        }
    }

    pub fn disconnect(&self) {
        if let Some(tx) = self.stop_tx.lock().unwrap().take() {
            let _ = tx.send(());
        }
        *self.outbound_tx.lock().unwrap() = None;
    }

    pub fn send_command_with_ack(
        &self,
        envelope: &Map<String, Value>,
        max_retries: usize,
        ack_timeout_ms: u64,
    ) -> bool {
        let Some(out_tx) = self.outbound_tx.lock().unwrap().clone() else {
            return false;
        };
        let cmd_id = envelope
            .get("command_id")
            .and_then(|v| v.as_str())
            .unwrap_or("CMD-0")
            .to_string();
        let serialized = Value::Object(envelope.clone()).to_string();

        self.runtime.block_on(async {
            for _ in 0..=max_retries {
                let (ack_tx, ack_rx) = oneshot::channel();
                {
                    let mut st = self.state.lock().unwrap();
                    st.metrics.sent_commands += 1;
                    st.pending_acks.insert(cmd_id.clone(), ack_tx);
                }
                if out_tx.send(serialized.clone()).is_err() {
                    self.state.lock().unwrap().pending_acks.remove(&cmd_id);
                    return false;
                }
                match tokio::time::timeout(Duration::from_millis(ack_timeout_ms), ack_rx).await {
                    Ok(Ok(true)) => {
                        let mut st = self.state.lock().unwrap();
                        st.metrics.acked_commands += 1;
                        st.pending_acks.remove(&cmd_id);
                        return true;
                    }
                    _ => {
                        self.state.lock().unwrap().pending_acks.remove(&cmd_id);
                    }
                }
            }
            false
        })
    }

    pub fn process_raw_frame(&self, raw_frame: &str) -> Option<RobotTelemetry> {
        Self::process_raw_frame_shared(&self.state, &self.security, raw_frame)
    }

    fn process_raw_frame_shared(
        state: &Arc<Mutex<TransportSharedState>>,
        security: &Arc<Mutex<OwaspSecurityGuard>>,
        raw_frame: &str,
    ) -> Option<RobotTelemetry> {
        let trimmed = raw_frame.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed == "PONG" && !security.lock().unwrap().require_hmac {
            Self::handle_pong_shared(state);
            return None;
        }

        let map = {
            let mut sec = security.lock().unwrap();
            match sec.validate_and_parse_incoming_frame(trimmed, true, true) {
                Ok(m) => m,
                Err(_) => {
                    state.lock().unwrap().metrics.corrupted_packets += 1;
                    return None;
                }
            }
        };

        if let Some(frame_type) = map.get("type").and_then(|v| v.as_str()) {
            let upper = frame_type.to_uppercase();
            if upper == "PONG" {
                Self::handle_pong_shared(state);
                return None;
            }
            if upper == "ACK" || upper == "NACK" {
                if let Some(cmd_id) = map.get("command_id").and_then(|v| v.as_str()) {
                    if let Some(tx) = state.lock().unwrap().pending_acks.remove(cmd_id) {
                        let _ = tx.send(upper == "ACK");
                    }
                }
                return None;
            }
        }

        let telemetry = RobotTelemetry::from_json_map(&map);
        if !telemetry.validate().is_valid {
            state.lock().unwrap().metrics.corrupted_packets += 1;
            return None;
        }

        {
            let mut st = state.lock().unwrap();
            if st.last_packet_id >= 0 && telemetry.packet_id > st.last_packet_id + 1 {
                let gap = (telemetry.packet_id - st.last_packet_id - 1) as usize;
                st.metrics.dropped_packets += gap;
            }
            st.last_packet_id = telemetry.packet_id;
            st.metrics.received_packets += 1;
            st.missed_pings = 0;
            if !st.has_received_valid_frame {
                st.has_received_valid_frame = true;
                st.event_queue.push(TransportEvent::Connected);
            }
            st.event_queue.push(TransportEvent::Telemetry(telemetry.clone()));
        }
        Some(telemetry)
    }

    fn handle_pong_shared(state: &Arc<Mutex<TransportSharedState>>) {
        let now = Utc::now().timestamp_millis();
        let mut st = state.lock().unwrap();
        st.missed_pings = 0;
        if st.last_ping_sent_ms > 0 && now >= st.last_ping_sent_ms {
            st.metrics.rtt_ms = (now - st.last_ping_sent_ms).clamp(1, 2000);
        }
        if !st.has_received_valid_frame {
            st.has_received_valid_frame = true;
            st.event_queue.push(TransportEvent::Connected);
        }
    }
}

impl Drop for HardwareTransport {
    fn drop(&mut self) {
        self.disconnect();
    }
}
