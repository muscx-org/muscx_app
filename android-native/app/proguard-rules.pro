# Keep JNI entry points and event callbacks invoked from libmuscx_mpv.so
-keep class com.muscx.player.NativeMpv { *; }
-keep interface com.muscx.player.NativeMpv$Listener { *; }
-keep class * implements com.muscx.player.NativeMpv$Listener { *; }

# Keep UniFFI generated bindings and JNA runtime reflection targets
-keep class uniffi.muscx_ffi.** { *; }
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.Structure { *; }
-keep class * implements com.sun.jna.Callback { *; }
-keepclassmembers class * extends com.sun.jna.Structure {
    public *;
}
-dontwarn java.awt.**
-dontwarn javax.naming.**

# OkHttp optional platform warnings
-dontwarn okhttp3.internal.platform.**
-dontwarn org.conscrypt.**
-dontwarn org.openjsse.**
-dontwarn org.bouncycastle.**

# Preserve Media3 player callbacks
-keep class androidx.media3.** { *; }
