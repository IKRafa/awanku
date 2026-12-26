package id.rafa.awanku

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Bundle
import android.view.View
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import android.content.pm.PackageManager
import android.os.Build
import android.webkit.WebView

class MainActivity : TauriActivity() {
  private var kunci: WifiManager.MulticastLock? = null
  private val berkas = Berkas(this)

  override fun onWebViewCreate(webView: WebView) { berkas.pasang(webView) }
  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    val izin = "android.permission.ACCESS_LOCAL_NETWORK"
    if (Build.VERSION.SDK_INT >= 37 && checkSelfPermission(izin) != PackageManager.PERMISSION_GRANTED) {
      requestPermissions(arrayOf(izin), 1)
    }
    // Tanpa kunci ini Android menyaring paket mDNS.
    val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
    kunci = wifi.createMulticastLock("awanku").apply { setReferenceCounted(false); acquire() }
    androidx.core.content.ContextCompat.startForegroundService(this, android.content.Intent(this, Layanan::class.java))
    // Jaga tampilan agar tidak tertutup bilah status, navigasi, dan keyboard.
    ViewCompat.setOnApplyWindowInsetsListener(findViewById<View>(android.R.id.content)) { v, ins ->
      val b = ins.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime())
      v.setPadding(b.left, b.top, b.right, b.bottom)
      v.setBackgroundColor(0xFFE8F0FE.toInt())
      androidx.core.view.WindowCompat.getInsetsController(window, window.decorView).apply {
        isAppearanceLightStatusBars = true
        isAppearanceLightNavigationBars = true
      }
      WindowInsetsCompat.CONSUMED
    }
  }

  override fun onDestroy() {
    kunci?.release()
    stopService(android.content.Intent(this, Layanan::class.java))
    super.onDestroy()
  }
}