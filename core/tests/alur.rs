use awanku_core::Node;
use std::sync::mpsc::channel;
use std::time::Duration;

#[test]
fn salah_lalu_benar_kirim_dua_arah() {
    let d = std::env::temp_dir().join(format!("awanku-uji-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let asal = d.join("foto.bin");
    std::fs::write(&asal, vec![7u8; 1_000_000]).unwrap();
    let (ta, ra) = channel();
    let (tb, rb) = channel();
    let (a, _) = Node::new("A", d.join("a"), move |v| { let _ = ta.send(v); }).unwrap();
    let (b, port) = Node::new("B", d.join("b"), move |v| { let _ = tb.send(v); }).unwrap();
    let cari = |r: &std::sync::mpsc::Receiver<serde_json::Value>, t: &str| loop {
        let v = r.recv_timeout(Duration::from_secs(10)).unwrap();
        if v["t"] == t { return v; }
    };
    a.sambung(format!("127.0.0.1:{port}"));
    let kode = cari(&rb, "kode")["kode"].as_str().unwrap().to_string();
    cari(&ra, "ketik");
    a.jawab(if kode == "000000" { "111111".into() } else { "000000".into() });
    assert_eq!(cari(&ra, "ketik")["sisa"], 2);
    a.jawab(kode);
    cari(&rb, "konfirmasi");
    b.jawab("ya".into());
    cari(&ra, "tersambung");
    cari(&rb, "tersambung");
    a.kirim_daftar(vec![(asal.clone(), "foto.bin".into())], serde_json::json!({"grup":"Kiriman uji"}));
    cari(&rb, "diterima");
    cari(&ra, "cocok");
    b.kirim_daftar(vec![(asal.clone(), "foto.bin".into())], serde_json::json!({}));
    cari(&ra, "diterima");
    assert_eq!(std::fs::read(d.join("b/Kiriman uji/foto.bin")).unwrap(), std::fs::read(&asal).unwrap());
    a.putus();
    cari(&rb, "putus");
    std::fs::remove_dir_all(d).unwrap();
}
