"""Verify the two ABI-specific preview APKs before exporting them."""
import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import tempfile
import zipfile
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument('--build-dir', type=Path, required=True)
sdk = Path(os.environ.get('ANDROID_SDK_ROOT') or os.environ.get('ANDROID_HOME') or str(Path(os.environ.get('LOCALAPPDATA', '')) / 'Android/Sdk'))
parser.add_argument('--build-tools', type=Path, default=sdk / 'build-tools/36.0.0')
parser.add_argument('--java', type=Path, default=shutil.which('java'))
parser.add_argument('--previous-apk', type=Path)
parser.add_argument('--flavor', choices=('arm64', 'arm32'), help='Verify and export one local preview while the other ABI builds')
parser.add_argument('--llvm-strip', type=Path, help='The build NDK llvm-strip executable, to reproduce Gradle native-library stripping')
args = parser.parse_args()
root = Path(__file__).resolve().parents[2]
output = root / 'dist-release'
output.mkdir(exist_ok=True)
artifacts = []
gradle = (root / 'preview-android/app/build.gradle.kts').read_text(encoding='utf-8')
version = re.search(r'versionName = "([^"]+)"', gradle).group(1)
version_code = int(re.search(r'versionCode = (\d+)', gradle).group(1))

def certificate(apk):
    output = subprocess.run([str(args.java), '-jar', str(args.build_tools / 'lib/apksigner.jar'), 'verify', '--verbose', '--print-certs', str(apk)], capture_output=True, check=True, text=True).stdout
    if 'Verified using v2 scheme (APK Signature Scheme v2): true' not in output:
        raise ValueError('APK v2 signature verification failed: ' + apk.name)
    return re.search(r'Signer #1 certificate SHA-256 digest: ([0-9a-fA-F]+)', output).group(1).lower()

expected_certificate = certificate(args.previous_apk) if args.previous_apk else None
for flavor, abi, machine in [('arm64', 'arm64-v8a', 183), ('arm32', 'armeabi-v7a', 40)]:
    if args.flavor and flavor != args.flavor:
        continue
    source = args.build_dir / f'app/build/outputs/apk/{flavor}/debug/app-{flavor}-debug.apk'
    badging = subprocess.run([str(args.build_tools / 'aapt2.exe'), 'dump', 'badging', str(source)], capture_output=True, check=True).stdout.decode('utf-8', 'replace')
    if not all(value in badging for value in ["name='com.richkobe.skywardpreview'", f"versionCode='{version_code}'", f"versionName='{version}'", "name='com.richkobe.skywardpreview.RecoveryActivity'"]):
        raise ValueError('Wrong application ID, version or launch activity: ' + source.name)
    signing_certificate = certificate(source)
    if expected_certificate is not None and signing_certificate != expected_certificate:
        raise ValueError('Signing certificate changed; this would break upgrades')
    expected_certificate = signing_certificate
    with zipfile.ZipFile(source) as apk:
        bad = apk.testzip()
        if bad:
            raise ValueError('Corrupt APK entry: ' + bad)
        names = apk.namelist()
        libraries = [name for name in names if name.startswith('lib/') and name.endswith('.so')]
        expected = f'lib/{abi}/libskyward_android_preview.so'
        if libraries != [expected]:
            raise ValueError(f'{flavor}: unexpected native libraries {libraries}')
        native = apk.read(expected)
        if native[:4] != b'\x7fELF' or struct.unpack_from('<H', native, 18)[0] != machine:
            raise ValueError('Native ELF architecture does not match filename')
        rust_target = 'aarch64-linux-android' if flavor == 'arm64' else 'armv7-linux-androideabi'
        fresh_library = args.build_dir.parent / 'skyward-android-native-target' / rust_target / 'release/libskyward_android_preview.so'
        if not fresh_library.is_file():
            raise ValueError('Missing build output for verification: ' + str(fresh_library))
        if native != fresh_library.read_bytes():
            if args.llvm_strip is None:
                raise ValueError('Native bytes differ; pass --llvm-strip from the build NDK to verify Gradle stripping: ' + abi)
            with tempfile.TemporaryDirectory(prefix='skyward-export-', dir=args.build_dir.parent) as folder:
                stripped = Path(folder) / fresh_library.name
                subprocess.run([str(args.llvm_strip), '--strip-unneeded', '-o', str(stripped), str(fresh_library)], check=True, capture_output=True)
                if native != stripped.read_bytes():
                    raise ValueError('APK contains a stale native library, including after reproduced stripping: ' + abi)
        for font in ('MiSansVF.ttf', 'KirkMono-Regular.ttf'):
            if len(apk.read('assets/fonts/' + font)) < 10000:
                raise ValueError('Recovery font missing: ' + font)
        if 'assets/connect.html' not in names or 'classes.dex' not in names:
            raise ValueError('MCP page or Android code missing')
        if any(name.startswith('assets/') and name.lower().endswith(('.png', '.jpg', '.webp')) for name in names):
            raise ValueError('Screenshot-gallery assets must not be packaged')
    target = output / f'Skyward-{version}-{abi}.apk'
    shutil.copy2(source, target)
    digest = hashlib.sha256(target.read_bytes()).hexdigest()
    artifacts.append({'file': target.name, 'abi': abi, 'size': target.stat().st_size, 'sha256': digest, 'signingCertificateSha256': signing_certificate})
    print(f'{target.name}: {target.stat().st_size} bytes; ELF and assets verified')
if not args.flavor:
    (output / f'Skyward-{version}-SHA256SUMS.txt').write_text(''.join(f'{item["sha256"]}  {item["file"]}\n' for item in artifacts), encoding='utf-8')
    (output / f'Skyward-{version}-artifacts.json').write_text(json.dumps({'version': version, 'versionCode': version_code, 'applicationId': 'com.richkobe.skywardpreview', 'artifacts': artifacts}, ensure_ascii=False, indent=2), encoding='utf-8')
