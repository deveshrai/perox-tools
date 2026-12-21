# Source from the repository root: NDK compilers and linker for aarch64-linux-android.
# ANDROID_HOME defaults to the Android Studio location on macOS; NDK to the newest installed.
: "${ANDROID_HOME:=$HOME/Library/Android/sdk}"
: "${ANDROID_NDK_HOME:=$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
case "$(uname -s)" in Darwin) host=darwin-x86_64 ;; *) host=linux-x86_64 ;; esac
B="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$host/bin"
export ANDROID_HOME ANDROID_NDK_HOME
export CC_aarch64_linux_android="$B/aarch64-linux-android30-clang"
export CXX_aarch64_linux_android="$B/aarch64-linux-android30-clang++"
export AR_aarch64_linux_android="$B/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$B/aarch64-linux-android30-clang"
export CARGO_TARGET_DIR="$PWD/target-android"
