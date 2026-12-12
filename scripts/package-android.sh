#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

mode="$1"
case "$mode" in
  release) targets=(aarch64); split=() ;;
  integration) targets=(aarch64 x86_64); split=(--split-per-abi) ;;
  *) echo "usage: $0 release|integration" >&2; exit 2 ;;
esac

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
ndk_bin="$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CC_aarch64_linux_android="$ndk_bin/aarch64-linux-android24-clang"
export AR_aarch64_linux_android="$ndk_bin/llvm-ar"
export CC_x86_64_linux_android="$ndk_bin/x86_64-linux-android24-clang"
export AR_x86_64_linux_android="$ndk_bin/llvm-ar"
for target in "${targets[@]}"; do
  rustup target add "$target-linux-android"
done

npm run build --prefix desktop/ui
cargo clippy --locked -p meltemi-mobile --target aarch64-linux-android -- -D warnings
cd mobile
cargo tauri android init
cargo tauri android build --apk --target "${targets[@]}" "${split[@]}" \
  --config '{"build":{"beforeBuildCommand":""}}' -- --locked

mapfile -d '' apks < <(find gen/android/app/build/outputs/apk -type f -name '*.apk' -print0)
if [ "${#apks[@]}" -ne "${#targets[@]}" ]; then
  printf 'Expected %s APKs, found %s\n' "${#targets[@]}" "${#apks[@]}" >&2
  printf '%s\n' "${apks[@]}" >&2
  exit 1
fi

tools="$ANDROID_HOME/build-tools/36.0.0"
mkdir -p "$root/dist-android"
if [ "$mode" = integration ]; then
  scratch="$(mktemp -d)"
  trap 'rm -f -- "$scratch/integration.p12" "$scratch/aligned.apk"; rmdir -- "$scratch"' EXIT
  export MELTEMI_APK_TEST_PASSWORD="$(openssl rand -hex 24)"
  keytool -genkeypair -keystore "$scratch/integration.p12" -storetype PKCS12 \
    -storepass:env MELTEMI_APK_TEST_PASSWORD -alias integration \
    -keyalg RSA -keysize 2048 -validity 1 -dname 'CN=Meltemi integration build'
fi

for apk in "${apks[@]}"; do
  if "$tools/apksigner" verify "$apk" >/dev/null 2>&1; then
    echo "::error::Android packaging must produce an unsigned APK"
    exit 1
  fi
  size="$(wc -c < "$apk")"
  echo "Unsigned $apk: $size bytes (budget ${MELTEMI_APK_BUDGET_BYTES})"
  unzip -l "$apk" "lib/*/*.so"
  if [ "$size" -gt "${MELTEMI_APK_BUDGET_BYTES}" ]; then
    echo "::error::APK exceeds its budget"
    exit 1
  fi

  if [ "$mode" = release ]; then
    cp "$apk" "$root/dist-android/android-unsigned.apk"
    continue
  fi

  mapfile -t abi < <(unzip -Z1 "$apk" | sed -n 's|^lib/\([^/]*\)/.*|\1|p' | sort -u)
  if [ "${#abi[@]}" -ne 1 ] || [[ "${abi[0]}" != arm64-v8a && "${abi[0]}" != x86_64 ]]; then
    echo "::error::Unexpected Android integration architecture"
    exit 1
  fi
  output="$root/dist-android/meltemi-companion-Android-${abi[0]}-test.apk"
  test ! -e "$output"
  "$tools/zipalign" -P 16 -f 4 "$apk" "$scratch/aligned.apk"
  "$tools/apksigner" sign --ks "$scratch/integration.p12" --ks-key-alias integration \
    --ks-pass env:MELTEMI_APK_TEST_PASSWORD --out "$output" "$scratch/aligned.apk"
  "$tools/apksigner" verify "$output"
done

if [ "$mode" = integration ]; then
  unset MELTEMI_APK_TEST_PASSWORD
  cp "$root/scripts/unsigned-build-notice.txt" "$root/dist-android/UNSIGNED-BUILD.txt"
  (cd "$root/dist-android" && sha256sum *.apk > SHA256SUMS)
fi
