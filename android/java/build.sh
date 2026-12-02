#!/bin/sh
# Compiles PeroxIDE's one Java class into classes.dex (committed: the device has no javac).
# Needs a JDK and the Android SDK (android.jar of API 35, d8 from build-tools).
set -eu
cd "$(dirname "$0")"
: "${ANDROID_HOME:=$HOME/Library/Android/sdk}"
: "${JAVA_HOME:=/Applications/Android Studio.app/Contents/jbr/Contents/Home}"
jar="$ANDROID_HOME/platforms/android-35/android.jar"
d8="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)/d8"
rm -rf classes && mkdir classes
"$JAVA_HOME/bin/javac" --release 8 -classpath "$jar" -d classes dev/perox/peroxide/*.java 2>&1 | grep -v "warning: \[options\]" || true
JAVA_HOME="$JAVA_HOME" "$d8" --release --min-api 30 --lib "$jar" --output . classes/dev/perox/peroxide/*.class
rm -rf classes
ls -la classes.dex
