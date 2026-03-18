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

# ContentUriHelper 通过 JNI 被 Rust 侧静态调用，禁止 R8 混淆/移除
-keep class com.gulugulu.yuhaku.ContentUriHelper {
    public static java.lang.String copyContentUri(android.content.Context, java.lang.String, java.lang.String);
}
-keepclassmembers class com.gulugulu.yuhaku.ContentUriHelper {
    @JvmStatic <methods>;
}
