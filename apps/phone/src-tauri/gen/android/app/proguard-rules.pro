# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# If your project uses WebView with JS, uncomment the following
# and specify the fully qualified class name to the JavaScript interface
# class:
#-keepclassmembers class fqcn.of.javascript.interface.for.webview {
#   public *;
#}

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile

# BE-93 (D-APK-6, Q54 = a): btleplug's Android Java part is reached over JNI by
# class and method name, and its vendored jni-utils classes are loaded the same
# way; the crate's README names both packages. Keep them so the `ble` build
# (BE-95) survives minification in the release APK.
-keep class com.nonpolynomial.** { *; }
-keep class io.github.gedgygedgy.** { *; }

# Issue #434: the phone's own Kotlin probe and its recording service are called
# from Rust over JNI by class and method name (`crates/sb-adapter-android/src/
# jni_bridge.rs`: apiLevel, permissionState, batteryExemption,
# backgroundActivity, notificationsEnabled, requestPermissions, openSettings,
# setScreenAwake, startRecording, setRecordingState, stopRecording). R8's
# default rule keeps only `native <methods>`, so the release APK of v0.1.20 lost
# every one of those names: the whole Android probe was dead (no permission
# dialog, no settings screen, apiLevel 0). Names must survive verbatim; the
# gate is `scripts/check-android-build.py` (`check_proguard`) plus T9 of
# `scripts/apk_launch_test.py` on the built APK's dex.
-keep class de.xy8000.statsbiker.Probe { *; }
-keep class de.xy8000.statsbiker.RideRecordingService { *; }
# Cluster-Sync-MVP (CLU-01, PLT-20): the Android NSD bridge is called from Rust
# over JNI by class and method name (`crates/sb-adapter-android/src/
# jni_bridge.rs`: startService, stopService, peers, transportWord, deviceName,
# and the ClusterDiscovery class lookup). Keep both verbatim for R8.
-keep class de.xy8000.statsbiker.ClusterDiscovery { *; }
