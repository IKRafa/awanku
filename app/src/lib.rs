use awanku_core::{discover, Node, Siar};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

struct S { node: Arc<Node>, info: Value, port: u16, nama: String, jenis: String, siar: Mutex<Option<Siar>> }

#[tauri::command]
fn mulai(app: AppHandle, s: State<S>) -> Value {
    let a = app.clone();
    match discover(&s.nama, &s.jenis, s.port, move |v| { let _ = a.emit("ev", v); }) {
        Ok(x) => *s.siar.lock().unwrap() = Some(x),
        Err(e) => { let _ = app.emit("ev", json!({"t":"gagal","pesan":e.to_string()})); }
    }
    s.info.clone()
}
#[tauri::command] fn sambung(alamat: String, s: State<S>) { s.node.sambung(alamat) }
#[tauri::command] fn jawab(v: String, s: State<S>) { s.node.jawab(v) }
#[tauri::command] fn putus(s: State<S>) { s.node.putus() }
#[tauri::command] fn batal(s: State<S>) { s.node.batal() }
#[tauri::command] fn blokir(s: State<S>) { s.node.blokir() }
#[tauri::command]
fn tampil(tampil: bool, s: State<S>) { if let Some(x) = s.siar.lock().unwrap().as_ref() { x.atur(tampil) } }
#[tauri::command]
async fn pilih_folder(app: AppHandle) -> Option<String> {
    #[cfg(desktop)]
    { app.dialog().file().blocking_pick_folder().map(|p| p.to_string()) }
    #[cfg(mobile)]
    { let _ = app; None }
}
#[tauri::command]
async fn pilih(app: AppHandle) -> Vec<String> {
    app.dialog().file().blocking_pick_files().map(|v| v.into_iter().map(|p| p.to_string()).collect()).unwrap_or_default()
}
/// Semua file di bawah satu item: (path asli, path relatif, ukuran). Symlink dilewati.
fn jalan(p: &Path) -> Vec<(PathBuf, String, u64)> {
    let Some(nama) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else { return vec![] };
    let Ok(m) = std::fs::symlink_metadata(p) else { return vec![] };
    if m.is_file() { return vec![(p.to_path_buf(), nama, m.len())]; }
    let (mut hasil, mut tumpuk) = (vec![], vec![(p.to_path_buf(), nama)]);
    while let Some((d, rel)) = tumpuk.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            let r = format!("{rel}/{}", e.file_name().to_string_lossy());
            if t.is_dir() { tumpuk.push((e.path(), r)); }
            else if t.is_file() { if let Ok(m) = e.metadata() { hasil.push((e.path(), r, m.len())); } }
        }
    }
    hasil.sort_by(|a, b| a.1.cmp(&b.1));
    hasil
}
/// Nama, jumlah file, dan total ukuran tiap item (file atau folder).
#[tauri::command]
async fn info(paths: Vec<String>) -> Vec<Value> {
    tauri::async_runtime::spawn_blocking(move || paths.into_iter().filter_map(|p| {
        let isi = jalan(Path::new(&p));
        if isi.is_empty() { return None; }
        let folder = std::fs::metadata(&p).ok()?.is_dir();
        let nama = Path::new(&p).file_name()?.to_string_lossy().into_owned();
        Some(json!({"path":p,"nama":nama,"folder":folder,"jumlah":isi.len(),"ukuran":isi.iter().map(|x| x.2).sum::<u64>()}))
    }).collect()).await.unwrap_or_default()
}
#[tauri::command]
async fn kirim(paths: Vec<String>, grup: String, s: State<'_, S>) -> Result<(), String> {
    let daftar: Vec<_> = tauri::async_runtime::spawn_blocking(move || paths.iter().flat_map(|p| jalan(Path::new(p))).collect())
        .await.map_err(|e| e.to_string())?;
    let semua: u64 = daftar.iter().map(|x| x.2).sum();
    s.node.kirim_daftar(daftar.into_iter().map(|(p, r, _)| (p, r)).collect(), json!({"grup":grup,"semua":semua}));
    Ok(())
}
#[tauri::command]
fn buka(path: String) {
    #[cfg(windows)] let c = "explorer";
    #[cfg(target_os = "macos")] let c = "open";
    #[cfg(all(unix, not(target_os = "macos")))] let c = "xdg-open";
    let _ = std::process::Command::new(c).arg(path).spawn();
}

#[cfg(desktop)]
async fn cek_update(app: AppHandle) {
    use tauri_plugin_updater::UpdaterExt;
    if let Ok(updater) = app.updater() {
        if let Ok(Some(update)) = updater.check().await {
            if update.download_and_install(|_, _| {}, || {}).await.is_ok() {
                app.restart();
            }
        }
    }
}

#[cfg(target_os = "android")]
fn nama_android() -> String {
    let prop = |k: &str| {
        std::process::Command::new("getprop")
            .arg(k)
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    if let Some(m) = prop("ro.product.marketname").or_else(|| prop("ro.product.vendor.marketname")) {
        return m;
    }
    let brand = prop("ro.product.brand").or_else(|| prop("ro.product.manufacturer"));
    let model = prop("ro.product.model");
    match (brand, model) {
        (Some(b), Some(m)) => {
            if m.to_lowercase().starts_with(&b.to_lowercase()) {
                m
            } else {
                let mut c = b.chars();
                let b_cap = match c.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    None => b,
                };
                format!("{b_cap} {m}")
            }
        }
        (None, Some(m)) => m,
        (Some(b), None) => b,
        (None, None) => "HP Android".to_string(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let uji = cfg!(desktop) && args.len() > 1; // dua jendela: folder terima terpisah
    #[cfg(target_os = "android")]
    let (nama_awal, jenis_awal) = (nama_android(), "hp".to_string());
    #[cfg(not(target_os = "android"))]
    let (nama_awal, jenis_awal) = (
        std::env::var("COMPUTERNAME").unwrap_or("Laptop".into()),
        "laptop".to_string(),
    );
    let nama = args.get(1).cloned().filter(|_| cfg!(desktop)).unwrap_or(nama_awal);
    let jenis = args.get(2).cloned().filter(|_| cfg!(desktop)).unwrap_or(jenis_awal);
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init());
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    builder
        .setup(move |app| {
            let dl = app.path().download_dir().or_else(|_| app.path().app_data_dir())?;
            let folder = if uji { dl.join(format!("Awanku-{nama}")) } else { dl };
            let h = app.handle().clone();
            let (node, port) = Node::new(&nama, folder.clone(), move |v| { let _ = h.emit("ev", v); })?;
            let info = json!({"nama":nama,"jenis":jenis,"port":port,"folder":folder.to_string_lossy(),"ip":awanku_core::ip_lokal()});
            app.manage(S { node, info, port, nama: nama.clone(), jenis, siar: Default::default() });
            let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()));
            #[cfg(desktop)]
            let w = w.title(format!("Awanku - {nama}")).inner_size(780.0, 600.0).min_inner_size(340.0, 560.0);
            w.build()?;
            #[cfg(desktop)]
            if !uji {
                tauri::async_runtime::spawn(cek_update(app.handle().clone()));
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![mulai, sambung, jawab, putus, batal, blokir, kirim, tampil, pilih, pilih_folder, info, buka])
        .run(tauri::generate_context!())
        .expect("Awanku gagal dijalankan");
}
