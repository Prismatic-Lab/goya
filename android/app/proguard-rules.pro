# Goya: shrink + optimize with R8; keep what Android or JNI reach by name.
-keep class com.sivr.goya.engine.Native { native <methods>; }
-keepclasseswithmembernames class * { native <methods>; }
-keep class com.sivr.goya.ime.LevelBars { <init>(android.content.Context, android.util.AttributeSet); }
-dontwarn **
-allowaccessmodification
-repackageclasses ''
