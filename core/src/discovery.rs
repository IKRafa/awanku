use serde_json::{json, Value};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};
use std::time::{Duration, Instant};

const PORT_CARI: u16 = 47801;

pub struct Siar { tampil: Arc<AtomicBool> }
impl Siar {
    pub fn atur(&self, tampil: bool) { self.tampil.store(tampil, Ordering::SeqCst); }
}

pub fn ip_lokal() -> Vec<String> {
    if_addrs::get_if_addrs().unwrap_or_default().into_iter()
        .filter(|i| !i.name.starts_with("rmnet") && !i.name.starts_with("ccmni"))
        .filter_map(|i| match i.ip() { IpAddr::V4(a) if a.is_private() => Some(a.to_string()), _ => None })
        .collect()
}

fn tujuan() -> Vec<Ipv4Addr> {
    let mut t = vec![Ipv4Addr::BROADCAST];
    for i in if_addrs::get_if_addrs().unwrap_or_default() {
        if let if_addrs::IfAddr::V4(a) = i.addr { if let Some(b) = a.broadcast { t.push(b); } }
    }
    t
}

fn soket() -> io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    s.set_broadcast(true)?;
    s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT_CARI)).into())?;
    Ok(s.into())
}

pub fn start(nama: &str, jenis: &str, port: u16, emit: impl Fn(Value) + Send + 'static) -> io::Result<Siar> {
    let s = soket()?;
    s.set_read_timeout(Some(Duration::from_millis(500)))?;
    let mut r = [0; 8];
    getrandom::getrandom(&mut r).map_err(|_| io::Error::new(io::ErrorKind::Other, "gagal membuat id"))?;
    let saya = u64::from_le_bytes(r).to_string();
    let pesan = json!({"app":"awanku","id":saya,"nama":nama,"jenis":jenis,"port":port}).to_string();
    let tampil = Arc::new(AtomicBool::new(true));
    let t = tampil.clone();
    std::thread::spawn(move || {
        let mut terlihat: HashMap<String, (Instant, Value)> = HashMap::new();
        let mut terakhir: Option<Instant> = None;
        let mut buf = [0; 1024];
        loop {
            if t.load(Ordering::SeqCst) && terakhir.map_or(true, |w| w.elapsed() >= Duration::from_secs(2)) {
                for ip in tujuan() { let _ = s.send_to(pesan.as_bytes(), (ip, PORT_CARI)); }
                terakhir = Some(Instant::now());
            }
            if let Ok((n, dari)) = s.recv_from(&mut buf) {
                if let Ok(v) = serde_json::from_slice::<Value>(&buf[..n]) {
                    let id = v["id"].as_str().unwrap_or("").to_string();
                    if v["app"] == "awanku" && !id.is_empty() && id != saya {
                        let data = json!({"t":"ada","id":id,"nama":v["nama"],"jenis":v["jenis"],"alamat":format!("{}:{}", dari.ip(), v["port"])});
                        if !terlihat.contains_key(&id) { emit(data.clone()); }
                        terlihat.insert(id, (Instant::now(), data));
                    }
                }
            }
            terlihat.retain(|id, (w, _)| {
                let ada = w.elapsed() < Duration::from_secs(10);
                if !ada { emit(json!({"t":"hilang","id":id})); }
                ada
            });
        }
    });
    Ok(Siar { tampil })
}