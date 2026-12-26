use awanku_core::Node;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{mpsc::{channel, Receiver}, Arc};
use std::time::{Duration, Instant};

type Rx = Receiver<Value>;
fn tunggu(r: &Rx, t: &str) -> Value {
    loop { let v = r.recv_timeout(Duration::from_secs(180)).unwrap_or_else(|_| panic!("menunggu {t}")); if v["t"] == t { return v; } }
}
fn pasang(tag: &str) -> (PathBuf, Arc<Node>, Rx, Arc<Node>, Rx) {
    let d = std::env::temp_dir().join(format!("awanku-{tag}-{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    let (ta, ra) = channel();
    let (tb, rb) = channel();
    let (a, _) = Node::new("A", d.join("a"), move |v| { let _ = ta.send(v); }).unwrap();
    let (b, port) = Node::new("B", d.join("b"), move |v| { let _ = tb.send(v); }).unwrap();
    a.sambung(format!("127.0.0.1:{port}"));
    let kode = tunggu(&rb, "kode")["kode"].as_str().unwrap().to_string();
    tunggu(&ra, "ketik");
    a.jawab(kode);
    tunggu(&rb, "konfirmasi");
    b.jawab("ya".into());
    tunggu(&ra, "tersambung");
    tunggu(&rb, "tersambung");
    (d, a, ra, b, rb)
}
fn tulis(p: &Path, ukuran: u64, mut seed: u64) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    let mut f = BufWriter::new(File::create(p).unwrap());
    let (mut buf, mut sisa) = (vec![0u8; 1 << 16], ukuran);
    while sisa > 0 {
        for c in buf.chunks_mut(8) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; let n = c.len(); c.copy_from_slice(&seed.to_le_bytes()[..n]); }
        let n = sisa.min(buf.len() as u64) as usize;
        f.write_all(&buf[..n]).unwrap();
        sisa -= n as u64;
    }
}
fn hash(p: &Path) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    io::copy(&mut File::open(p).unwrap(), &mut h).unwrap();
    *h.finalize().as_bytes()
}
fn memori() -> String {
    fs::read_to_string("/proc/self/status").unwrap_or_default().lines().filter(|l| l.starts_with("VmHWM")).collect()
}

#[test]
#[ignore]
fn lima_ratus_foto_dan_path_jahat() {
    let (d, a, ra, _b, rb) = pasang("banyak");
    let (src, mut daftar, mut seed) = (d.join("src/Liburan"), vec![], 7u64);
    for i in 0..500 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let p = src.join(format!("hari{}/IMG_{:04}.jpg", i % 5, i));
        tulis(&p, 50_000 + (seed >> 40) % 1_450_000, seed | 1);
        daftar.push((p, format!("Liburan/hari{}/IMG_{:04}.jpg", i % 5, i)));
    }
    let k = src.join("kosong.txt"); tulis(&k, 0, 1); daftar.push((k, "Liburan/kosong.txt".into()));
    let j = src.join("jahat.txt"); tulis(&j, 10, 3); daftar.push((j, "../../keluar.txt".into()));
    let n = daftar.len();
    let t = Instant::now();
    a.kirim_daftar(daftar.clone(), json!({"grup":"Kiriman uji","semua":0}));
    for _ in 0..n { tunggu(&rb, "diterima"); }
    for _ in 0..n { tunggu(&ra, "cocok"); }
    eprintln!("{n} file selesai dalam {:.1} detik", t.elapsed().as_secs_f32());
    for (p, rel) in &daftar {
        let tujuan = if rel.starts_with("..") { d.join("b/Kiriman uji/keluar.txt") } else { d.join("b/Kiriman uji").join(rel) };
        assert_eq!(hash(p), hash(&tujuan), "{rel}");
    }
    assert!(!d.join("keluar.txt").exists() && !d.join("b/keluar.txt").exists());
    fs::remove_dir_all(d).unwrap();
}

#[test]
#[ignore]
fn berkas_besar() {
    let gb: f64 = std::env::var("AWANKU_GB").ok().and_then(|v| v.parse().ok()).unwrap_or(2.0);
    let (d, a, ra, _b, rb) = pasang("besar");
    let p = d.join("src/besar.bin");
    tulis(&p, (gb * 1_073_741_824.0) as u64, 99);
    let t = Instant::now();
    a.kirim_daftar(vec![(p.clone(), "besar.bin".into())], json!({"grup":"G","semua":0}));
    tunggu(&rb, "diterima");
    tunggu(&ra, "cocok");
    eprintln!("{gb} GB selesai dalam {:.1} detik; {}", t.elapsed().as_secs_f32(), memori());
    assert_eq!(hash(&p), hash(&d.join("b/G/besar.bin")));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn ruang_tidak_cukup_ditolak() {
    let (d, a, ra, _b, _rb) = pasang("penuh");
    let p = d.join("src/x.bin");
    tulis(&p, 1000, 5);
    a.kirim_daftar(vec![(p, "x.bin".into())], json!({"grup":"G","semua":u64::MAX / 2}));
    tunggu(&ra, "penuh");
    assert!(!d.join("b/G/x.bin").exists());
    fs::remove_dir_all(d).unwrap();
}
