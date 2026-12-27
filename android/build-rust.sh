#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
ndk="${ANDROID_NDK_HOME:-${ANDROID_HOME:?Android SDK required}/ndk/28.2.13676358}"
tool="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_DIR="$root/android/app/build/rust-target"
for abi in arm64-v8a x86_64; do
  case "$abi" in
    arm64-v8a) target=aarch64-linux-android; compiler=aarch64-linux-android26-clang ;;
    x86_64) target=x86_64-linux-android; compiler=x86_64-linux-android26-clang ;;
  esac
  upper="$(echo "$target" | tr '[:lower:]-' '[:upper:]_')"
  lower="$(echo "$target" | tr '-' '_')"
  export "CARGO_TARGET_${upper}_LINKER=$tool/$compiler"
  export "CC_${lower}=$tool/$compiler"
  export "AR_${lower}=$tool/llvm-ar"
  rustup target add --toolchain 1.101.0 "$target"
  cargo +1.101.0 build --locked --release --target "$target" --manifest-path "$root/native/android-bridge/Cargo.toml"
  dest="$root/android/app/build/generated/omidJni/$abi"
  mkdir -p "$dest"
  "$tool/$compiler" -fPIC -shared -O2 -Wl,--no-undefined -Wl,--exclude-libs,ALL -Wl,-z,max-page-size=16384 \
    "$root/android/jni/bridge.c" "$CARGO_TARGET_DIR/$target/release/libomid_android_bridge.a" \
    -llog -ldl -lm -landroid -o "$dest/libomid_android.so"
  "$tool/llvm-readelf" -Ws "$dest/libomid_android.so" | grep 'Java_ch_sdev_omid_NativeBridge_callNative'
done
