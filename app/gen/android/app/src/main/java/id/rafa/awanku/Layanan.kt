package id.rafa.awanku

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat

class Layanan : Service() {
  private var cpu: PowerManager.WakeLock? = null
  private var wifi: WifiManager.WifiLock? = null

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (Build.VERSION.SDK_INT >= 26) {
      getSystemService(NotificationManager::class.java)
        .createNotificationChannel(NotificationChannel("awanku", "Awanku", NotificationManager.IMPORTANCE_LOW))
    }
    val notif = NotificationCompat.Builder(this, "awanku")
      .setSmallIcon(applicationInfo.icon)
      .setContentTitle("Awanku aktif")
      .setContentText("Sambungan tetap dijaga")
      .setOngoing(true)
      .build()
    val jenis = if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE else 0
    ServiceCompat.startForeground(this, 1, notif, jenis)

    if (cpu == null) {
      cpu = (getSystemService(Context.POWER_SERVICE) as PowerManager)
        .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "awanku:jaga").apply { setReferenceCounted(false); acquire() }
      wifi = (applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager)
        .createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "awanku").apply { setReferenceCounted(false); acquire() }
    }
    return START_NOT_STICKY
  }

  override fun onTaskRemoved(rootIntent: Intent?) { stopSelf() }

  override fun onDestroy() {
    cpu?.release()
    wifi?.release()
    super.onDestroy()
  }
}