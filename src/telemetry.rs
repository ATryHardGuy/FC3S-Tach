use std::collections::VecDeque;
use std::net::{SocketAddr, TcpStream};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::{Duration, Instant};
use sysinfo::{Networks, System};

#[derive(Clone, Debug)]
pub struct TelemetrySnapshot {
    pub rx_kbps: f32,
    pub tx_kbps: f32,
    pub total_session_bytes: u64,
    pub ping_ms: f32,
    pub jitter_ms: f32,
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub link_ok: bool,
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            rx_kbps: 0.0,
            tx_kbps: 0.0,
            total_session_bytes: 0,
            ping_ms: 0.0,
            jitter_ms: 0.0,
            cpu_pct: 0.0,
            ram_pct: 0.0,
            link_ok: true,
        }
    }
}

pub struct TelemetryHandle {
    pub data: Arc<Mutex<TelemetrySnapshot>>,
    running: Arc<AtomicBool>,
}

impl TelemetryHandle {
    pub fn spawn() -> Self {
        let data = Arc::new(Mutex::new(TelemetrySnapshot::default()));
        let running = Arc::new(AtomicBool::new(true));

        let data_net = Arc::clone(&data);
        let run_net = Arc::clone(&running);
        thread::spawn(move || {
            let mut sys = System::new_all();
            let mut networks = Networks::new_with_refreshed_list();
            let mut last_tick = Instant::now();
            let mut total_bytes: u64 = 0;

            while run_net.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(250));
                let now = Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f32().max(0.05);
                last_tick = now;

                sys.refresh_cpu_usage();
                sys.refresh_memory();
                networks.refresh();

                let mut rx_delta: u64 = 0;
                let mut tx_delta: u64 = 0;
                for (_name, net) in &networks {
                    rx_delta = rx_delta.saturating_add(net.received());
                    tx_delta = tx_delta.saturating_add(net.transmitted());
                }

                total_bytes = total_bytes.saturating_add(rx_delta + tx_delta);

                let rx_kbps = (rx_delta as f32 / 1024.0) / dt;
                let tx_kbps = (tx_delta as f32 / 1024.0) / dt;
                let cpu_pct = sys.global_cpu_usage();
                let ram_pct = if sys.total_memory() > 0 {
                    (sys.used_memory() as f32 / sys.total_memory() as f32) * 100.0
                } else {
                    0.0
                };

                if let Ok(mut snap) = data_net.lock() {
                    snap.rx_kbps = rx_kbps;
                    snap.tx_kbps = tx_kbps;
                    snap.total_session_bytes = total_bytes;
                    snap.cpu_pct = cpu_pct;
                    snap.ram_pct = ram_pct;
                }
            }
        });

        let data_ping = Arc::clone(&data);
        let run_ping = Arc::clone(&running);
        thread::spawn(move || {
            // Non-privileged TCP handshake probe to 1.1.1.1:443 (works identically on macOS & Windows)
            let target: SocketAddr = "1.1.1.1:443".parse().unwrap();
            let timeout = Duration::from_millis(800);
            let mut rtt_window: VecDeque<f32> = VecDeque::with_capacity(10);

            while run_ping.load(Ordering::Relaxed) {
                let start = Instant::now();
                let ok = TcpStream::connect_timeout(&target, timeout).is_ok();
                let rtt_ms = start.elapsed().as_secs_f32() * 1000.0;

                if ok {
                    if rtt_window.len() >= 10 {
                        rtt_window.pop_front();
                    }
                    rtt_window.push_back(rtt_ms);
                }

                let jitter = if rtt_window.len() >= 2 {
                    let mut diff_sum = 0.0;
                    for i in 1..rtt_window.len() {
                        diff_sum += (rtt_window[i] - rtt_window[i - 1]).abs();
                    }
                    diff_sum / (rtt_window.len() - 1) as f32
                } else {
                    0.0
                };

                if let Ok(mut snap) = data_ping.lock() {
                    snap.link_ok = ok;
                    snap.ping_ms = if ok { rtt_ms } else { 999.0 };
                    snap.jitter_ms = jitter;
                }

                thread::sleep(Duration::from_millis(1000));
            }
        });

        Self { data, running }
    }

    pub fn snapshot(&self) -> TelemetrySnapshot {
        self.data.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

impl Drop for TelemetryHandle {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}