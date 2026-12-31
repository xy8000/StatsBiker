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

# Issue #434: the phone's own Kotlin probe and its background service are called
# from Rust over JNI by class and method name (`crates/sb-adapter-android/src/
# jni_bridge.rs`: apiLevel, permissionState, batteryExemption,
# backgroundActivity, notificationsEnabled, requestPermissions, openSettings,
# setScreenAwake, leaveApp, applyState). R8's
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
# Issue 671: the SAF export destination is written from Rust over JNI by class
# and method name (`crates/sb-adapter-android/src/jni_bridge.rs`: writeDocument,
# and the Documents class lookup). Keep both verbatim for R8.
-keep class de.xy8000.statsbiker.Documents { *; }

# Sonar kotlin:S7204 — the release build is R8-minified (`isMinifyEnabled =
# true` in app/build.gradle.kts). wry and the Tauri codegen compile their
# Android Kotlin into THIS app's package at build time (wry 0.55
# `src/android/kotlin`: WryActivity.kt, RustWebView.kt, RustWebViewClient.kt,
# RustWebChromeClient.kt, Ipc.kt, Rust.kt; tauri 2.11
# `mobile/android-codegen`: TauriActivity.kt) and the Rust side reaches them
# over JNI by class and method NAME — wry `src/android/mod.rs` and
# `main_pipe.rs` look up `{package}/RustWebView`, `{package}/RustWebViewClient`
# and `{package}/Ipc` with `find_class` + `new_object`, `{package}/
# RustWebChromeClient` in `mod.rs`, and call `setWebView`, `loadUrl`,
# `loadUrlMainThread`, `loadHTMLMainThread`, `reload`, `eval`,
# `setBackgroundColor` on the webview by name; `Rust`'s `external fun`s bind
# through the JNI symbols `Java_de_xy8000_statsbiker_Rust_*` (T4 of
# `scripts/apk_launch_test.py`). R8 cannot see those name-based lookups, so
# the framework classes keep their names and signatures. This is not
# `-dontshrink`/`-dontobfuscate`: the app's own Kotlin stays obfuscatable
# apart from the JNI/JS entry points named here and above. tauri's own
# `proguard-tauri.pro` (written into `app/` by tauri-build, picked up by the
# same `**/*.pro` fileTree) keeps `TauriActivity.getPluginManager()`, and the
# `app.tauri.**` classes carry the consumer rules of the tauri-android /
# tauri-plugin-dialog Android libraries.
-keep class de.xy8000.statsbiker.Rust { *; }
-keep class de.xy8000.statsbiker.RustWebView { *; }
-keep class de.xy8000.statsbiker.RustWebViewClient { *; }
-keep class de.xy8000.statsbiker.RustWebChromeClient { *; }
-keep class de.xy8000.statsbiker.Ipc { *; }
-keep class de.xy8000.statsbiker.WryActivity { *; }

# SafeArea.kt: `SafeArea.Bridge` is handed to the webview with
# `addJavascriptInterface` and the bundled frontend calls its `insets` /
# `report` methods through `window.__sbSafeArea`; the WebView reflects on the
# @JavascriptInterface methods, so R8 must keep their names.
-keepclassmembers class de.xy8000.statsbiker.SafeArea$Bridge {
    @android.webkit.JavascriptInterface <methods>;
}

# Issue #699: RideActionReceiver is the live notification's action target —
# its `nativeAction` is an `external fun` bound by the JNI symbol
# `Java_de_xy8000_statsbiker_RideActionReceiver_nativeAction`, and the
# manifest names the class.
-keep class de.xy8000.statsbiker.RideActionReceiver { *; }

# Issue #699: `RideOpen.Bridge` is handed to the webview with
# `addJavascriptInterface` and the bundled frontend reads
# `window.__sbRideOpen.pending()` (the notification tap's boot read).
-keepclassmembers class de.xy8000.statsbiker.RideOpen$Bridge {
    @android.webkit.JavascriptInterface <methods>;
}
