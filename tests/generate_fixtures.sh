#!/usr/bin/env bash
# Generates intentionally non-installable, synthetic APK comparisons only.
# Usage: generate_fixtures.sh AAPT2 APKSIGNER ANDROID_JAR NEW_OUTPUT_DIRECTORY
set -euo pipefail
AAPT=$1 SIGN=$2 JAR=$3 OUT=$4
mkdir -- "$OUT"
OUT=$(cd "$OUT" && pwd)
K=$(mktemp -d)
trap 'rm -rf -- "$K"' EXIT
PASSWORD=$(python3 -c 'import secrets; print(secrets.token_hex(18))')
export PASSWORD
for n in first second; do
  keytool -genkeypair -alias fixture -keyalg RSA -keysize 2048 -validity 3650 -dname "CN=POROG Synthetic Test $n, O=QA" -keystore "$K/$n.jks" -storepass:env PASSWORD -keypass:env PASSWORD -noprompt >/dev/null 2>&1
done
make() {
  local name=$1 pkg=$2 version=$3 sdk=$4 cert=$5 perm=$6
  cat > "$K/$name.xml" <<XML
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="$pkg" android:versionCode="$version" android:versionName="$version.0"><uses-sdk android:minSdkVersion="$sdk" android:targetSdkVersion="36"/><uses-permission android:name="android.permission.INTERNET"/>$perm<application android:hasCode="false" android:label="POROG synthetic fixture"/></manifest>
XML
  "$AAPT" link -I "$JAR" --manifest "$K/$name.xml" -o "$K/$name-unsigned.apk"
  "$SIGN" sign --ks "$K/$cert.jks" --ks-key-alias fixture --ks-pass env:PASSWORD --key-pass env:PASSWORD --v4-signing-enabled false --out "$OUT/$name.apk" "$K/$name-unsigned.apk"
  "$SIGN" verify --print-certs "$OUT/$name.apk"
}
make old example.apkfit.fixture 1 23 first ''
make new example.apkfit.fixture 2 35 first '<uses-permission android:name="android.permission.CAMERA"/>'
make re_signed example.apkfit.fixture 2 23 second ''
make other example.apkfit.other 2 23 first ''
cp "$OUT/old.apk" "$OUT/tampered.apk"
python3 - "$OUT/tampered.apk" <<'PY'
import sys,zipfile
with zipfile.ZipFile(sys.argv[1],'a') as z:
    z.writestr('tampered.txt','Synthetic tamper marker')
PY
if "$SIGN" verify "$OUT/tampered.apk"; then echo 'ERROR: tampered fixture unexpectedly verifies' >&2; exit 1; fi
(cd "$OUT" && sha256sum *.apk > SHA256SUMS)
unset PASSWORD
