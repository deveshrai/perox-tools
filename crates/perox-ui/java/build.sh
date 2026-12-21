#!/bin/sh
# Compiles perox-ui's Java side (message boxes, toasts, notifications on Android) into
# the dex PeroxIDE's packager adds to every app's APK:
# crates/perox-package/src/apk/perox-ui.dex (committed: the device has no javac).
# Needs a JDK and the Android SDK (android.jar of API 35, d8 from build-tools).
set -eu
cd "$(dirname "$0")"
: "${ANDROID_HOME:=$HOME/Library/Android/sdk}"
: "${JAVA_HOME:=/Applications/Android Studio.app/Contents/jbr/Contents/Home}"
jar="$ANDROID_HOME/platforms/android-35/android.jar"
d8="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)/d8"
out=../../perox-package/src/apk
rm -rf classes dex && mkdir classes dex
"$JAVA_HOME/bin/javac" --release 8 -Xlint:-options -classpath "$jar" -d classes dev/perox/ui/*.java
JAVA_HOME="$JAVA_HOME" "$d8" --release --min-api 30 --lib "$jar" --output dex $(find classes -name '*.class')
mv dex/classes.dex "$out/perox-ui.dex"
rm -rf classes dex
ls -la "$out/perox-ui.dex"
