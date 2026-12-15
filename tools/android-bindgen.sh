#!/bin/sh
# Runs a command (cargo ndk ...) with bindgen given the versioned 32-bit ARM target, so crates that make their C
# bindings while building (whisper-rs-sys for plenty-transcribe's whisper.cpp) build for armeabi-v7a too.
#
# Why: cargo-ndk passes bindgen only the NDK's sysroot, and bindgen then asks clang for the unversioned target
# (armv7-linux-androideabi). The NDK's headers refuse that ("Unversioned target triples are not supported!"), and
# whisper-rs-sys falls back to its bundled bindings, made for 64-bit: on 32-bit ARM they don't compile. bindgen reads
# BINDGEN_EXTRA_CLANG_ARGS_<target> with the target's dashes before cargo-ndk's underscore one, so this one wins.
# (64-bit phones and the emulator are left as they are: the bundled bindings are right for them.)
#
# Usage: tools/android-bindgen.sh cargo ndk --platform 26 -t armeabi-v7a build --release
# Needs ANDROID_NDK_HOME. PLENTY_ANDROID_API is the lowest Android (26, Android 8, unless set).
set -eu
api="${PLENTY_ANDROID_API:-26}"
sysroot="${ANDROID_NDK_HOME:?ANDROID_NDK_HOME isn't set}/toolchains/llvm/prebuilt/linux-x86_64/sysroot"
exec env \
  "BINDGEN_EXTRA_CLANG_ARGS_armv7-linux-androideabi=--target=armv7a-linux-androideabi$api --sysroot=$sysroot -I$sysroot/usr/include/arm-linux-androideabi" \
  "$@"
