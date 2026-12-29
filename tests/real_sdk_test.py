#!/usr/bin/env python3
"""Offline integration against official Android SDK build-tools + synthetic signed APKs."""
import subprocess,sys,pathlib,hashlib
P=pathlib.Path(__file__).resolve().parent/'fixtures'
binary=pathlib.Path(sys.argv[1]).resolve()
aapt=pathlib.Path(sys.argv[2]).resolve()
sign=pathlib.Path(sys.argv[3]).resolve()
tools=['--aapt2',str(aapt)]
if sign.suffix=='.jar':
    tools+=['--apksigner-jar',str(sign),'--java',str(pathlib.Path(sys.argv[4]).resolve())]
else:tools+=['--apksigner',str(sign)]
n=0
def check(name,cond):
    global n
    if not cond and 'q' in globals():
        # These are known synthetic fixtures, not user APKs. ASCII diagnostics
        # preserve the actual failing result on Windows CI consoles.
        print("fixture exit:", q.returncode, "stdout:", ascii(q.stdout), "stderr:", ascii(q.stderr), flush=True)
    assert cond,name
    n+=1
    print('PASS',name)
def run(args):
    q=subprocess.run([str(binary),*map(str,args),*tools,'--lang','en','--strict','--abi','arm64-v8a'],capture_output=True,encoding='utf-8',timeout=60)
    return q
hashes={l.split()[1]:l.split()[0] for l in (P/'SHA256SUMS').read_text().splitlines()}
check('input fixture hashes',all(hashlib.sha256((P/k).read_bytes()).hexdigest()==v for k,v in hashes.items()))
q=run(['compare',P/'old.apk',P/'new.apk','--api','33'])
check('old/new SDK 23 to 35 / API33 block',q.returncode==3 and 'minSdk: 23' in q.stdout and 'minSdk: 35' in q.stdout and 'Device API is below' in q.stdout)
check('same real signer set', 'Verified signer SHA-256 sets match' in q.stdout)
check('CAMERA permission added','+ android.permission.CAMERA' in q.stdout)
check('APK input SHA-256',hashes['old.apk'] in q.stdout and hashes['new.apk'] in q.stdout)
q=run(['compare',P/'old.apk',P/'new.apk','--api','36'])
check('API36 SDK passes; features/ABI remain review',q.returncode==4 and 'Device API meets' in q.stdout)
q=run(['compare',P/'old.apk',P/'re_signed.apk','--api','36'])
check('different verified signer review',q.returncode==4 and 'Signer sets differ' in q.stdout)
q=run(['compare',P/'old.apk',P/'other.apk','--api','36'])
check('different app ID block',q.returncode==3 and 'Different package ID' in q.stdout)
q=run(['inspect',P/'tampered.apk','--api','36'])
check('tampered APK signature not confirmed',q.returncode==4 and 'Signature verification unconfirmed' in q.stdout and 'verified by apksigner' not in q.stdout)
check('input fixture hashes unchanged',all(hashlib.sha256((P/k).read_bytes()).hexdigest()==v for k,v in hashes.items()))
print(f'{n}/{n} real SDK fixture checks passed')
