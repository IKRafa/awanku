use chacha20poly1305::{aead::Aead, ChaCha20Poly1305, KeyInit, Nonce};
use std::io::{self, Read, Write};
use std::net::TcpStream;

pub fn err(m: &str) -> io::Error { io::Error::new(io::ErrorKind::Other, m) }

pub fn kirim(s: &mut TcpStream, d: &[u8]) -> io::Result<()> {
    // Satu tulisan saja agar paket kecil tidak tertahan algoritma Nagle.
    let mut b = Vec::with_capacity(4 + d.len());
    b.extend_from_slice(&(d.len() as u32).to_be_bytes());
    b.extend_from_slice(d);
    s.write_all(&b)
}
pub fn baca(s: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut n = [0; 4];
    s.read_exact(&mut n)?;
    let n = u32::from_be_bytes(n) as usize;
    if n > 100_000 { return Err(err("paket terlalu besar")); }
    let mut d = vec![0; n];
    s.read_exact(&mut d)?;
    Ok(d)
}

/// Satu arah saluran terenkripsi. Kunci tiap arah berbeda, nonce naik terus.
pub struct Sandi { c: ChaCha20Poly1305, n: u64 }
impl Sandi {
    pub fn new(kunci: &[u8], arah: &str) -> Self {
        let k = blake3::derive_key(arah, kunci);
        Sandi { c: ChaCha20Poly1305::new(&k.into()), n: 0 }
    }
    fn nonce(&mut self) -> Nonce {
        let mut x = [0; 12];
        x[..8].copy_from_slice(&self.n.to_le_bytes());
        self.n += 1;
        x.into()
    }
    pub fn tutup(&mut self, d: &[u8]) -> io::Result<Vec<u8>> {
        let n = self.nonce();
        self.c.encrypt(&n, d).map_err(|_| err("gagal enkripsi"))
    }
    pub fn buka(&mut self, d: &[u8]) -> io::Result<Vec<u8>> {
        let n = self.nonce();
        self.c.decrypt(&n, d).map_err(|_| err("data rusak"))
    }
}
