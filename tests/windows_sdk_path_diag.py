#!/usr/bin/env python3
"""Bounded diagnostic of official apksigner on Windows synthetic fixtures only."""
import os
import pathlib
import re
import subprocess
import sys
import time

if os.name != 'nt' or len(sys.argv) != 4:
    raise SystemExit('Usage on Windows: windows_sdk_path_diag.py JAVA_EXE APKSIGNER_JAR FIXTURE_DIR')


def normal(path):
    p = str(pathlib.Path(path).resolve(strict=True))
    # Native CI paths must be local, absolute drive paths. Convert only a disk
    # verbatim prefix, never alter UNC/device paths or arbitrary filenames.
    if re.match(r'^\\\\\?\\[A-Za-z]:\\', p):
        p = p[4:]
    if not re.match(r'^[A-Za-z]:\\', p):
        raise ValueError('diagnostic expects local absolute Windows disk paths')
    return p


def verbatim(path):
    return '\\\\?\\' + path


java = normal(sys.argv[1])
jar = normal(sys.argv[2])
fixtures = pathlib.Path(sys.argv[3]).resolve(strict=True)
old, new = (normal(fixtures / name) for name in ('old.apk', 'new.apk'))
redactions = sorted({p for base in (java, jar, old, new) for p in (base, verbatim(base))}, key=len, reverse=True)


def text(data):
    if not data:
        return '', True
    try:
        s, valid = data.decode('utf-8'), True
    except UnicodeDecodeError:
        s, valid = data.decode('utf-8', errors='replace'), False
    for p in redactions:
        s = s.replace(p, '<fixture-or-tool-path>')
    return s[:4096], valid


def run(case, exe, signer_jar, apk):
    # Match src/main.rs exactly: Java executable and these literal arguments;
    # no shell, no apksigner batch wrapper, no changes to any fixture contents.
    started = time.monotonic()
    try:
        result = subprocess.run([exe, '-jar', signer_jar, 'verify', '--print-certs', apk],
                                stdin=subprocess.DEVNULL, capture_output=True, timeout=20)
    except (OSError, subprocess.TimeoutExpired) as e:
        print(f'{case}: {type(e).__name__}; elapsed={time.monotonic()-started:.2f}s', flush=True)
        return
    out, out_utf8 = text(result.stdout)
    err, err_utf8 = text(result.stderr)
    digests = re.findall(r'^Signer #\d+ certificate SHA-256 digest: ([0-9A-Fa-f]{64})$', out.replace('\r\n', '\n'), re.M)
    print(f'{case}: exit={result.returncode} elapsed={time.monotonic()-started:.2f}s UTF8={out_utf8}/{err_utf8} digests={digests}', flush=True)
    print(f'stdout:\n{out}\nstderr:\n{err}', flush=True)


# Isolate each extended-path argument rather than changing several at once.
run('old/normal-all', java, jar, old)
run('old/verbatim-java-only', verbatim(java), jar, old)
run('old/verbatim-jar-only', java, verbatim(jar), old)
run('old/verbatim-apk-only', java, jar, verbatim(old))
run('old/verbatim-all (Rust canonicalize)', verbatim(java), verbatim(jar), verbatim(old))
run('new/normal-all', java, jar, new)
run('new/verbatim-all (Rust canonicalize)', verbatim(java), verbatim(jar), verbatim(new))
