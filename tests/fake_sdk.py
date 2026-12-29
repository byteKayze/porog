#!/usr/bin/env python3
"""Only synthetic SDK subprocess for tests; validates exact argv."""
import os,pathlib,sys,time,subprocess
mode=os.environ.get('APKFIT_TEST_MODE','ok')
a=sys.argv[1:]
if a[:2]==['dump','badging'] and len(a)==3:
    tool='aapt'
elif a[:2]==['verify','--print-certs'] and len(a)==3:
    tool='signer'
else:
    raise SystemExit(90)
if not pathlib.Path(a[2]).is_absolute() or not pathlib.Path(a[2]).is_file():
    raise SystemExit(91)
if mode=='mutate' and tool=='aapt':
    target=pathlib.Path(a[2])
    st=target.stat()
    data=target.read_bytes()
    target.write_bytes(bytes([data[0]^1])+data[1:])
    os.utime(target,ns=(st.st_atime_ns,st.st_mtime_ns))
if mode=='timeout' and tool=='aapt':
    time.sleep(4)
elif mode=='inherited' and tool=='aapt':
    subprocess.Popen([sys.executable,'-c','import time; time.sleep(4)'])
elif mode=='huge' and tool=='aapt':
    print('X'*300000);raise SystemExit(0)
elif mode=='stderrhuge' and tool=='signer':
    sys.stderr.write('X'*70000);raise SystemExit(0)
elif mode=='error' and tool=='signer':
    sys.stderr.write('PRIVATE-FIXTURE-SENTINEL');raise SystemExit(1)
elif mode=='badutf8' and tool=='aapt':
    sys.stdout.buffer.write(b'\xff');raise SystemExit(0)
if tool=='aapt':
    label=pathlib.Path(a[2]).name
    new='new' in label
    package='com.synthetic.other' if 'other' in label else 'com.synthetic.apk'
    print(f"package: name='{package}' versionCode='{2 if new else 1}' versionName='1'")
    print("minSdkVersion:'35'" if new else "sdkVersion:'23'")
    print("targetSdkVersion:'36'")
    print("uses-permission: name='android.permission.INTERNET'")
    if new: print("uses-permission: name='android.permission.CAMERA'")
    print("native-code: 'arm64-v8a' 'x86_64'")
    if mode=='malformed':print("uses-permission: name='unsafe|control'")
    if mode=='dup':print("sdkVersion:'23'")
    if mode=='split': print("uses-split: name='feature.sample'")
else:
    d='b' if 'resign' in pathlib.Path(a[2]).name else 'a'
    if mode=='nodigest':print('success');raise SystemExit(0)
    print(f"Signer #1 certificate SHA-256 digest: {d*64}")
    if mode=='dupsign':print(f"Signer #1 certificate SHA-256 digest: {d*64}")
