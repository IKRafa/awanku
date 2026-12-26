use crate::wire::*;
use serde_json::{json, Value};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

// Jenis paket setelah tersambung: info file, potongan, hash penutup.
const INFO: u8 = 1;
const ISI: u8 = 2;
const SELESAI: u8 = 3;
const BATAL: u8 = 4;
const HASIL: u8 = 5;
const PENUH: u8 = 6;

pub struct Node {
    nama: String,
    folder: PathBuf,
    emit: Box<dyn Fn(Value) + Send + Sync>,
    soket: Mutex<Option<TcpStream>>,
    tulis: Mutex<Option<(TcpStream, Sandi)>>,
    jawab: Mutex<Option<mpsc::Sender<String>>>,
    blokir: Mutex<HashMap<IpAddr, Instant>>,
    kirim_stop: AtomicBool,
    terima_stop: AtomicBool,
    ip: Mutex<Option<IpAddr>>,
}

fn pake(kode: &str) -> (Spake2<Ed25519Group>, Vec<u8>) {
    Spake2::<Ed25519Group>::start_symmetric(&Password::new(kode.as_bytes()), &Identity::new(b"awanku"))
}
fn bukti(k: &[u8], sisi: &str) -> [u8; 32] { blake3::derive_key(sisi, k) }

impl Node {
    /// Membuka port acak dan menunggu permintaan sambungan.
    pub fn new(nama: &str, folder: PathBuf, emit: impl Fn(Value) + Send + Sync + 'static) -> io::Result<(Arc<Node>, u16)> {
        let l = TcpListener::bind("0.0.0.0:47800").or_else(|_| TcpListener::bind("0.0.0.0:0"))?;
        let port = l.local_addr()?.port();
        let node = Arc::new(Node { nama: nama.into(), folder, emit: Box::new(emit), soket: Default::default(), tulis: Default::default(), jawab: Default::default(), blokir: Default::default(), kirim_stop: Default::default(), terima_stop: Default::default(), ip: Default::default() });
        let n = node.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let _ = s.set_nodelay(true);
                let Ok(ip) = s.peer_addr().map(|a| a.ip()) else { continue };
                let diblokir = n.blokir.lock().unwrap().get(&ip).is_some_and(|t| t.elapsed() < Duration::from_secs(300));
                if diblokir || !n.pakai(&s) { continue; }
                let m = n.clone();
                std::thread::spawn(move || { let r = m.terima_sambungan(s, ip); m.tutup(r) });
            }
        });
        Ok((node, port))
    }

    fn pakai(&self, s: &TcpStream) -> bool {
        let mut g = self.soket.lock().unwrap();
        if g.is_some() { return false; }
        *g = s.try_clone().ok();
        g.is_some()
    }

    fn tunggu(&self, ev: Value, batas: Duration) -> io::Result<String> {
        let (tx, rx) = mpsc::channel();
        *self.jawab.lock().unwrap() = Some(tx);
        (self.emit)(ev);
        rx.recv_timeout(batas).map_err(|_| err("waktu habis atau dibatalkan"))
    }
    /// Jawaban dari UI: kode OTP, atau "ya" / "tidak".
    pub fn jawab(&self, v: String) {
        if let Some(tx) = self.jawab.lock().unwrap().take() { let _ = tx.send(v); }
    }

    /// Membatalkan transfer yang sedang jalan tanpa memutus sambungan.
    pub fn batal(&self) {
        self.kirim_stop.store(true, Ordering::SeqCst);
        self.terima_stop.store(true, Ordering::SeqCst);
        let _ = self.paket(BATAL, &[]);
    }
    /// Memutus dan menolak permintaan dari perangkat ini selama 5 menit.
    pub fn blokir(&self) {
        if let Some(ip) = *self.ip.lock().unwrap() { self.blokir.lock().unwrap().insert(ip, Instant::now()); }
        self.putus();
    }

    pub fn putus(&self) {
        self.jawab.lock().unwrap().take();
        if let Some(s) = self.soket.lock().unwrap().as_ref() { let _ = s.shutdown(Shutdown::Both); }
    }
    fn tutup(&self, r: io::Result<()>) {
        self.putus();
        *self.tulis.lock().unwrap() = None;
        *self.soket.lock().unwrap() = None;
        (self.emit)(json!({"t":"putus","pesan":r.err().map(|e| e.to_string())}));
    }

    pub fn sambung(self: &Arc<Self>, alamat: String) {
        let n = self.clone();
        std::thread::spawn(move || {
            let r = TcpStream::connect(&alamat).and_then(|s| {
                let _ = s.set_nodelay(true);
                if !n.pakai(&s) { return Ok(()); }
                let r = n.minta(s);
                n.tutup(r);
                Ok(())
            });
            if let Err(e) = r { (n.emit)(json!({"t":"putus","pesan":e.to_string()})) }
        });
    }

    // Sisi peminta: mengetik kode.
    fn minta(&self, mut s: TcpStream) -> io::Result<()> {
        kirim(&mut s, self.nama.as_bytes())?;
        let lawan = String::from_utf8_lossy(&baca(&mut s)?).into_owned();
        let mut sisa = 3;
        loop {
            let kode = self.tunggu(json!({"t":"ketik","nama":lawan,"sisa":sisa}), Duration::from_secs(60))?;
            let (st, pesan) = pake(&kode);
            kirim(&mut s, &pesan)?;
            let k = st.finish(&baca(&mut s)?).map_err(|_| err("jabat tangan gagal"))?;
            kirim(&mut s, &bukti(&k, "A"))?;
            if baca(&mut s)? == bukti(&k, "B") {
                (self.emit)(json!({"t":"menunggu"}));
                if baca(&mut s)? != b"ya" { return Err(err("ditolak")); }
                return self.tersambung(s, &k, "A", "B", lawan);
            }
            sisa -= 1;
            if sisa == 0 { return Err(err("kode salah 3 kali, tunggu 5 menit")); }
        }
    }

    // Sisi penerima permintaan: menampilkan kode.
    fn terima_sambungan(&self, mut s: TcpStream, ip: IpAddr) -> io::Result<()> {
        s.set_read_timeout(Some(Duration::from_secs(60)))?;
        *self.ip.lock().unwrap() = Some(ip);
        let lawan = String::from_utf8_lossy(&baca(&mut s)?).into_owned();
        kirim(&mut s, self.nama.as_bytes())?;
        let mut r = [0; 4];
        getrandom::getrandom(&mut r).map_err(|_| err("gagal membuat kode"))?;
        let kode = format!("{:06}", u32::from_le_bytes(r) % 1_000_000);
        (self.emit)(json!({"t":"kode","kode":kode,"nama":lawan}));
        let mulai = Instant::now();
        for _ in 0..3 {
            let masuk = baca(&mut s)?;
            if mulai.elapsed() > Duration::from_secs(60) { return Err(err("kode kedaluwarsa")); }
            let (st, pesan) = pake(&kode);
            kirim(&mut s, &pesan)?;
            let k = st.finish(&masuk).map_err(|_| err("jabat tangan gagal"))?;
            if baca(&mut s)? == bukti(&k, "A") {
                kirim(&mut s, &bukti(&k, "B"))?;
                let mut ya = self.tunggu(json!({"t":"konfirmasi","nama":lawan}), Duration::from_secs(60))?;
                if ya == "blokir" { self.blokir.lock().unwrap().insert(ip, Instant::now()); ya = "tidak".into(); }
                kirim(&mut s, ya.as_bytes())?;
                if ya != "ya" { return Err(err("ditolak")); }
                return self.tersambung(s, &k, "B", "A", lawan);
            }
            kirim(&mut s, b"salah")?;
        }
        self.blokir.lock().unwrap().insert(ip, Instant::now());
        Err(err("kode salah 3 kali"))
    }

    fn tersambung(&self, s: TcpStream, k: &[u8], saya: &str, lawan_sisi: &str, lawan: String) -> io::Result<()> {
        s.set_read_timeout(None)?;
        *self.tulis.lock().unwrap() = Some((s.try_clone()?, Sandi::new(k, saya)));
        (self.emit)(json!({"t":"tersambung","nama":lawan}));
        self.terima_file(s, Sandi::new(k, lawan_sisi))
    }

    fn paket(&self, jenis: u8, d: &[u8]) -> io::Result<()> {
        let mut g = self.tulis.lock().unwrap();
        let (s, sandi) = g.as_mut().ok_or_else(|| err("belum tersambung"))?;
        let mut p = vec![jenis];
        p.extend_from_slice(d);
        let c = sandi.tutup(&p)?;
        kirim(s, &c)
    }

    /// Mengirim banyak file berurutan lewat satu sambungan. Tiap item: (path asli, path relatif di penerima).
    pub fn kirim_daftar(self: &Arc<Self>, daftar: Vec<(PathBuf, String)>, extra: Value) {
        let n = self.clone();
        std::thread::spawn(move || {
            n.kirim_stop.store(false, Ordering::SeqCst);
            let dari = daftar.len();
            for (i, (path, rel)) in daftar.into_iter().enumerate() {
                if n.kirim_stop.swap(false, Ordering::SeqCst) { (n.emit)(json!({"t":"dibatalkan"})); break; }
                let mut info = extra.clone();
                info["rel"] = json!(rel);
                info["ke"] = json!(i + 1);
                info["dari"] = json!(dari);
                match n.alirkan(&path, info) {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(e) => { (n.emit)(json!({"t":"gagal","pesan":e.to_string()})); n.putus(); break; }
                }
            }
        });
    }
    /// Mengembalikan true bila transfer dibatalkan di tengah jalan.
    fn alirkan(&self, path: &Path, mut info: Value) -> io::Result<bool> {
        let mut f = File::open(path)?;
        let total = f.metadata()?.len();
        let nama = path.file_name().ok_or_else(|| err("bukan file"))?.to_string_lossy().into_owned();
        info["nama"] = json!(nama);
        info["ukuran"] = json!(total);
        self.paket(INFO, info.to_string().as_bytes())?;
        let (mut h, mut buf, mut jalan, mut lapor) = (blake3::Hasher::new(), vec![0; 64 * 1024], 0u64, Instant::now());
        loop {
            if self.kirim_stop.swap(false, Ordering::SeqCst) { (self.emit)(json!({"t":"dibatalkan"})); return Ok(true); }
            let n = f.read(&mut buf)?;
            if n == 0 { break; }
            h.update(&buf[..n]);
            self.paket(ISI, &buf[..n])?;
            jalan += n as u64;
            if lapor.elapsed() > Duration::from_millis(100) {
                lapor = Instant::now();
                (self.emit)(json!({"t":"progres","nama":nama,"jalan":jalan,"total":total,"arah":"kirim"}));
            }
        }
        self.paket(SELESAI, h.finalize().as_bytes())?;
        (self.emit)(json!({"t":"terkirim","nama":nama,"total":total}));
        Ok(false)
    }

    fn terima_file(&self, mut s: TcpStream, mut sandi: Sandi) -> io::Result<()> {
        let mut aktif: Option<Masuk> = None;
        loop {
            let p = sandi.buka(&baca(&mut s)?)?;
            let (&jenis, d) = p.split_first().ok_or_else(|| err("paket kosong"))?;
            match jenis {
                INFO => {
                    let v: Value = serde_json::from_slice(d)?;
                    self.terima_stop.store(false, Ordering::SeqCst);
                    let grup = aman(v["grup"].as_str().unwrap_or(""));
                    let akar = if grup.is_empty() { self.folder.clone() } else { self.folder.join(grup) };
                    // Susun path tujuan dari bagian yang sudah dibersihkan; ".." dan path absolut tidak lolos.
                    let rel = v["rel"].as_str().or(v["nama"].as_str()).unwrap_or("file");
                    let mut bagian: Vec<String> = rel.split(['/', '\\']).map(aman).filter(|b| !b.is_empty()).collect();
                    let nama = bagian.pop().unwrap_or_else(|| "file".into());
                    let folder = bagian.iter().fold(akar.clone(), |p, b| p.join(b));
                    if v["ke"].as_u64() == Some(1) {
                        fs::create_dir_all(&akar)?;
                        let perlu = v["semua"].as_u64().unwrap_or(0).saturating_add(20_000_000);
                        if fs2::available_space(&akar).unwrap_or(u64::MAX) < perlu {
                            if akar != self.folder { let _ = fs::remove_dir(&akar); }
                            self.terima_stop.store(true, Ordering::SeqCst);
                            aktif = None;
                            (self.emit)(json!({"t":"penuh"}));
                            self.paket(PENUH, &[])?;
                            continue;
                        }
                    }
                    let ukuran = v["ukuran"].as_u64().unwrap_or(0);
                    let mut m = Masuk::buat(&folder, &nama, ukuran, v)?;
                    m.akar = akar;
                    aktif = Some(m);
                }
                ISI => {
                    if self.terima_stop.load(Ordering::SeqCst) { aktif = None; continue; }
                    let Some(m) = aktif.as_mut() else { continue };
                    m.f.write_all(d)?;
                    m.h.update(d);
                    m.jalan += d.len() as u64;
                    if m.lapor.elapsed() > Duration::from_millis(100) {
                        m.lapor = Instant::now();
                        (self.emit)(json!({"t":"progres","nama":m.nama,"jalan":m.jalan,"total":m.total,"arah":"terima","info":m.info}));
                    }
                }
                SELESAI => {
                    let Some(m) = aktif.take() else { continue };
                    if m.h.finalize().as_bytes() != d { return Err(err("file rusak")); }
                    let tujuan = bebas(&m.folder, &m.nama);
                    fs::rename(&m.sementara, &tujuan)?;
                    (self.emit)(json!({"t":"diterima","total":m.total,"path":tujuan.to_string_lossy(),"folder":m.akar.to_string_lossy(),"info":m.info}));
                    self.paket(HASIL, &[])?;
                }
                BATAL => {
                    let ada = aktif.take().is_some();
                    self.kirim_stop.store(true, Ordering::SeqCst);
                    if ada { (self.emit)(json!({"t":"dibatalkan"})); }
                }
                PENUH => {
                    self.kirim_stop.store(true, Ordering::SeqCst);
                    (self.emit)(json!({"t":"penuh"}));
                }
                HASIL => (self.emit)(json!({"t":"cocok"})),
                _ => return Err(err("paket tidak dikenal")),
            }
        }
    }
}

/// File yang sedang diterima. Bila belum selesai, file sementaranya terhapus.
struct Masuk { f: File, sementara: PathBuf, folder: PathBuf, akar: PathBuf, info: Value, nama: String, total: u64, jalan: u64, h: blake3::Hasher, lapor: Instant }
impl Masuk {
    fn buat(folder: &Path, asli: &str, total: u64, info: Value) -> io::Result<Masuk> {
        // Buang path dan karakter terlarang agar tidak bisa menembus folder lain.
        let akhir = asli.rsplit(['/', '\\']).next().unwrap_or("");
        let bersih: String = akhir.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
        let nama = if bersih.trim_matches(['.', ' ']).is_empty() { "file".into() } else { bersih };
        fs::create_dir_all(folder)?;
        let sementara = bebas(folder, &format!("{nama}.sebagian"));
        let f = OpenOptions::new().write(true).create_new(true).open(&sementara)?;
        Ok(Masuk { f, sementara, folder: folder.to_path_buf(), akar: folder.to_path_buf(), info, nama, total, jalan: 0, h: blake3::Hasher::new(), lapor: Instant::now() })
    }
}
impl Drop for Masuk {
    fn drop(&mut self) { let _ = fs::remove_file(&self.sementara); }
}

fn bebas(folder: &Path, nama: &str) -> PathBuf {
    let p = Path::new(nama);
    let pokok = p.file_stem().unwrap_or_default().to_string_lossy();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let mut hasil = folder.join(nama);
    let mut i = 2;
    while hasil.exists() { hasil = folder.join(format!("{pokok} ({i}){ext}")); i += 1; }
    hasil
}

/// Nama folder kiriman: buang pemisah path dan karakter terlarang.
fn aman(s: &str) -> String {
    let r: String = s.chars().map(|c| if c.is_control() || "<>:\"|?*/\\".contains(c) { '_' } else { c }).collect();
    r.trim_matches(['.', ' ']).to_string()
}
