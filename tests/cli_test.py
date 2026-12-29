#!/usr/bin/env python3
import pathlib,subprocess,tempfile,os,sys,hashlib,time
P=pathlib.Path(__file__).resolve().parent
bin=pathlib.Path(sys.argv[1]).resolve()
fake=P/'fake_sdk.py'
passed=0
def check(name, cond):
    global passed
    assert cond,name
    passed+=1
    print('PASS',name)
def run(args, mode=None, tool=True, t=30):
    env=os.environ.copy()
    if mode: env['APKFIT_TEST_MODE']=mode
    return subprocess.run([str(bin),*map(str,args),*(['--aapt2',str(fake),'--apksigner',str(fake)] if tool else [])],
        env=env,capture_output=True,text=True,timeout=t)
with tempfile.TemporaryDirectory() as td:
    d=pathlib.Path(td)
    old=d/'old APK пример &.apk';new=d/'new.apk';resign=d/'resign.apk';other=d/'other.apk'
    for p in (old,new,resign,other):p.write_bytes(b'synthetic fake APK')
    initial=hashlib.sha256(old.read_bytes()).digest()
    q=run(['--help','--lang','en'],tool=False); check('help EN',q.returncode==0 and 'Read-only' in q.stdout)
    q=run(['--help'],tool=False);check('help RU',q.returncode==0 and 'только чтение' in q.stdout)
    q=run(['demo','--strict'],tool=False);check('demo',q.returncode==3 and 'СИНТЕТИЧЕСКОЕ' in q.stdout)
    q=run(['inspect',old,'--api','35','--abi','arm64-v8a','--strict','--lang','en'])
    check('good inspect',q.returncode==0 and 'minSdk: 23' in q.stdout and 'NO KNOWN BLOCKS' in q.stdout)
    check('controlled argv path characters',str(old) not in q.stdout+q.stderr)
    check('exact input SHA-256',hashlib.sha256(old.read_bytes()).hexdigest() in q.stdout)
    q=run(['compare',old,new,'--api','33','--abi','arm64-v8a','--strict','--lang','en'])
    check('SDK block',q.returncode==3 and 'Device API is below' in q.stdout)
    check('permission diff', '+ android.permission.CAMERA' in q.stdout)
    check('verified signers match','Verified signer SHA-256 sets match' in q.stdout)
    q=run(['compare',old,new,'--api','35','--abi','arm64-v8a','--strict','--lang','en'])
    check('valid candidate no known blocks',q.returncode==0)
    q=run(['compare',old,resign,'--api','35','--abi','arm64-v8a','--strict','--lang','en'])
    check('signer mismatch review',q.returncode==4 and 'signing lineage' in q.stdout)
    q=run(['compare',old,other,'--api','35','--abi','arm64-v8a','--strict','--lang','en'])
    check('different package block',q.returncode==3 and 'Different package ID' in q.stdout)
    q=run(['inspect',old,'--api','35','--abi','x86','--strict','--lang','en'])
    check('ABI mismatch review',q.returncode==4 and 'No ABI overlap' in q.stdout)
    for mode,reason in [('malformed','permission-name'),('dup','duplicate-sdk'),('badutf8','non-utf8'),('huge','output-limit-or-io'),('error','nonzero'),('stderrhuge','output-limit-or-io'),('nodigest','no-signer-evidence'),('dupsign','duplicate-signer'),('split','Split evidence')]:
        q=run(['inspect',old,'--api','35','--abi','arm64-v8a','--strict','--lang','en'],mode)
        check('hostile '+mode,q.returncode==4 and reason in q.stdout and 'PRIVATE-FIXTURE-SENTINEL' not in q.stdout+q.stderr)
    for mode in ('timeout','inherited'):
        now=time.monotonic();q=run(['inspect',old,'--timeout-ms','1000','--api','35','--abi','arm64-v8a','--strict'],mode)
        check('bounded '+mode,q.returncode==4 and 'timeout' in q.stdout and time.monotonic()-now<3.8)
    q=run(['inspect',old,'--out',d/'report.md']);check('report written',q.returncode==0 and (d/'report.md').read_text().startswith('# POROG'))
    saved=(d/'report.md').read_bytes()
    q=run(['inspect',old,'--out',d/'report.md']);check('no overwrite',q.returncode==2 and (d/'report.md').read_bytes()==saved)
    link=d/'linked.apk';link.symlink_to(old)
    q=run(['inspect',link]);check('reject symlink',q.returncode==2)
    fifo=d/'fifo.apk';os.mkfifo(fifo)
    q=run(['inspect',fifo]);check('reject FIFO',q.returncode==2)
    q=run(['inspect',old,'--abi','invalid']);check('profile grammar',q.returncode==2)
    q=run(['inspect',old,'--timeout-ms','99']);check('timeout lower bound',q.returncode==2)
    q=run(['inspect',old,'--api','0']);check('API bounds',q.returncode==2)
    q=run(['inspect',old,'--api','35','--api','33']);check('duplicate option',q.returncode==2)
    check('input bytes unchanged',initial==hashlib.sha256(old.read_bytes()).digest())
    mutated=d/'mutate.ap k.apk';mutated.write_bytes(b'hostile fake SDK test only')
    q=run(['inspect',mutated,'--lang','en'],'mutate')
    check('hash catches same-size mutation with restored mtime',q.returncode==2 and 'apk-changed' in q.stderr)
print(f'{passed}/{passed} CLI checks passed')
