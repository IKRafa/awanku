$ErrorActionPreference = 'Stop'
$main = "$PSScriptRoot\app\gen\android\app\src\main"
$m = "$main\AndroidManifest.xml"
$x = Get-Content $m -Raw
foreach ($i in 'INTERNET','ACCESS_NETWORK_STATE','ACCESS_WIFI_STATE','CHANGE_WIFI_MULTICAST_STATE') {
  if ($x -notmatch "android\.permission\.$i`"") { $x = $x -replace '<application', "<uses-permission android:name=`"android.permission.$i`" />`r`n    <application" }
}
[IO.File]::WriteAllText($m, $x)

$f = Get-ChildItem "$main\java" -Recurse -Filter MainActivity.kt | Select-Object -First 1
$paket = (Get-Content $f.FullName | Select-String '^package').Line
$kode = @'
import android.content.Context
import android.net.wifi.WifiManager
import android.os.Bundle
import android.view.View
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  private var kunci: WifiManager.MulticastLock? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    // Tanpa kunci ini Android menyaring paket mDNS.
    val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
    kunci = wifi.createMulticastLock("awanku").apply { setReferenceCounted(false); acquire() }
    // Jaga tampilan agar tidak tertutup bilah status, navigasi, dan keyboard.
    ViewCompat.setOnApplyWindowInsetsListener(findViewById<View>(android.R.id.content)) { v, ins ->
      val b = ins.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime())
      v.setPadding(b.left, b.top, b.right, b.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  override fun onDestroy() {
    kunci?.release()
    super.onDestroy()
  }
}
'@
[IO.File]::WriteAllText($f.FullName, "$paket`r`n`r`n$kode")
Write-Host 'Manifest dan MainActivity sudah disiapkan.'
