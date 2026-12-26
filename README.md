# Awanku

Aplikasi kirim file dan folder antar perangkat di jaringan lokal (Wi-Fi / hotspot yang sama) secara cepat dan terenkripsi tanpa internet atau kabel.

Dibuat oleh **Rafa**.

## Fitur Utama
- **Deteksi otomatis (mDNS):** Perangkat di jaringan Wi-Fi yang sama langsung muncul tanpa perlu mengetik alamat IP (opsi IP manual juga tersedia).
- **Aman dengan OTP & enkripsi:** Koneksi memakai kode OTP 6 digit (`SPAKE2`) dan seluruh transfer file dienkripsi (`ChaCha20-Poly1305`) serta diverifikasi keutuhannya (`BLAKE3`).
- **Kirim banyak file & folder:** Mendukung seret-dan-lepas (*drag & drop*) di desktop maupun pilih file/folder dari perangkat.
- **Auto-update (Windows):** Aplikasi desktop otomatis memeriksa pembaruan dari GitHub Releases saat dibuka.

## Cara Menggunakan
1. Pastikan kedua perangkat (Laptop/PC dan/atau HP Android) terhubung ke **jaringan Wi-Fi atau hotspot yang sama**.
2. Buka **Awanku** di kedua perangkat.
3. Pilih nama perangkat tujuan yang muncul di daftar, lalu masukkan **6 digit kode OTP** yang tampil di layar perangkat tujuan.
4. Konfirmasi sambungan, pilih file atau folder yang ingin dikirim, lalu tekan **Kirim**.
5. File yang diterima otomatis tersimpan di folder **Download** masing-masing perangkat.

## Unduh & Instalasi
Silakan unduh versi terbaru di halaman **[Releases](https://github.com/IKRafa/awanku/releases)**:
- **Windows (PC / Laptop):** Unduh file `Awanku_*_x64-setup.exe` lalu jalankan untuk memasang aplikasi beserta shortcut Desktop & Start Menu.
- **Android (HP):** Unduh file `.apk` lalu pasang di HP (izinkan pemasangan dari sumber tidak dikenal jika diminta).

> **Catatan Windows:** Karena aplikasi belum ditandatangani sertifikat komersial (*code signing*), Windows SmartScreen mungkin menampilkan peringatan *"Windows protected your PC"*. Klik **More info → Run anyway** untuk melanjutkan. Izinkan juga akses jaringan lokal jika muncul jendela Windows Firewall.

---

## Untuk Pengembang

### Struktur Proyek
- `core/` — Logika inti Rust: deteksi mDNS (`discovery.rs`), sesi & transfer file (`session.rs`), enkripsi paket (`wire.rs`).
- `app/` — Aplikasi Tauri v2 (desktop Windows & Android).
- `ui/` — Antarmuka web tunggal (`index.html`).

### Menjalankan & Build Lokal
- **Prasyarat:** Rust (`rustup.rs`), Visual Studio Build Tools (C++), dan WebView2.
- **Uji desktop dua jendela:** `jalankan-dua-jendela.bat`
- **Build installer Windows:** `buat-installer.bat`
- **Uji unit & integrasi:** `cargo test --workspace`
- **Android:** jalankan `siapkan-android.bat` (sekali), lalu `jalankan-hp.bat` saat HP tersambung USB.
