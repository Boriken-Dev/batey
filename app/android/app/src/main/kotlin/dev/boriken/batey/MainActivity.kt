package dev.boriken.batey

import android.content.Context
import android.os.Bundle
import io.flutter.embedding.android.FlutterActivity

class MainActivity : FlutterActivity() {
    /** Gives the native file what its Rust code needs of Android. */
    private external fun start(context: Context)

    override fun onCreate(savedInstanceState: Bundle?) {
        System.loadLibrary("batey")
        start(applicationContext)
        super.onCreate(savedInstanceState)
    }
}
