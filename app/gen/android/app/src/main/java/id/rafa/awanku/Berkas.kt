package id.rafa.awanku

import android.app.DownloadManager
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.webkit.JavascriptInterface
import android.webkit.MimeTypeMap
import android.webkit.WebView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.concurrent.thread

class Berkas(private val act: AppCompatActivity) {
  private var web: WebView? = null
  private val pemilih = act.registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { salin(it) }

  fun pasang(w: WebView) {
    web = w
    File(act.cacheDir, "kirim").deleteRecursively()
    w.addJavascriptInterface(this, "AwankuAndroid")
  }

  private fun js(kode: String) { web?.post { web?.evaluateJavascript(kode, null) } }
  private fun lapor(p: String) { js("E.pesan=${JSONObject.quote(p)};render()") }

  @JavascriptInterface
  fun pilih() { act.runOnUiThread { pemilih.launch(arrayOf("*/*")) } }

  @JavascriptInterface
  fun bukaDownload() { act.runOnUiThread { act.startActivity(Intent(DownloadManager.ACTION_VIEW_DOWNLOADS)) } }

  @JavascriptInterface
  fun bukaUrl(url: String) { act.runOnUiThread { act.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) } }

  // Salin file pilihan ke cache agar bisa dibaca sebagai path biasa.
  private fun salin(uris: List<Uri>) {
    if (uris.isEmpty()) return
    js("E.sibuk=true;render()")
    thread {
      val folder = File(act.cacheDir, "kirim/${System.currentTimeMillis()}")
      val hasil = JSONArray()
      var gagal = 0
      uris.forEachIndexed { i, u ->
        try {
          val f = File(folder, "$i/${namaDari(u)}")
          f.parentFile!!.mkdirs()
          act.contentResolver.openInputStream(u)!!.use { masuk -> f.outputStream().use { masuk.copyTo(it, 65536) } }
          hasil.put(f.absolutePath)
        } catch (e: Exception) { gagal++ }
      }
      val pesan = if (gagal > 0) "E.pesan='$gagal file gagal dibaca';" else ""
      js("E.sibuk=false;${pesan}render();tambah($hasil)")
    }
  }

  private fun namaDari(u: Uri): String {
    val nama = act.contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
      ?.use { if (it.moveToFirst()) it.getString(0) else null }
    return (nama ?: "file").replace('/', '_')
  }

  // Pindahkan kiriman yang diterima ke folder Download umum.
  @JavascriptInterface
  fun simpan(path: String) {
    if (Build.VERSION.SDK_INT < 29) { lapor("Android ini belum didukung"); return }
    thread {
      try {
        val asal = File(path)
        if (!asal.canonicalPath.contains(act.packageName)) { lapor("Folder di luar aplikasi: $path"); return@thread }
        val daftar = asal.walkTopDown().filter { it.isFile && !it.name.endsWith(".sebagian") }.toList()
        if (daftar.isEmpty()) { lapor("Tidak ada file di $path"); return@thread }
        var gagal = 0
        var sebab = ""
        daftar.forEach { f ->
          try {
            val sub = f.parentFile!!.relativeTo(asal).invariantSeparatorsPath
            val isi = ContentValues().apply {
              put(MediaStore.MediaColumns.DISPLAY_NAME, f.name)
              put(MediaStore.MediaColumns.MIME_TYPE,
                MimeTypeMap.getSingleton().getMimeTypeFromExtension(f.extension.lowercase()) ?: "application/octet-stream")
              put(MediaStore.MediaColumns.RELATIVE_PATH, "Download/${asal.name}" + if (sub.isEmpty()) "" else "/$sub")
            }
            val uri = act.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, isi)!!
            act.contentResolver.openOutputStream(uri)!!.use { keluar -> f.inputStream().use { it.copyTo(keluar, 65536) } }
            f.delete()
          } catch (e: Exception) { gagal++; sebab = e.message ?: e.toString() }
        }
        if (gagal == 0) js("E.sel&&(E.sel.folder=${JSONObject.quote("Download/${asal.name}")});render()")
        else lapor("$gagal file gagal dipindah: $sebab")
      } catch (e: Exception) { lapor("Gagal memindah: ${e.message}") }
    }
  }
}