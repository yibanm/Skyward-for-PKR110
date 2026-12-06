"""Collect the verified recovery and both preview APKs as one delivery batch."""
import argparse
import hashlib
import json
import shutil
from pathlib import Path


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--image', type=Path, required=True)
    parser.add_argument('--verification', type=Path, required=True)
    parser.add_argument('--apk-manifest', type=Path, required=True)
    args = parser.parse_args()
    image = args.image.resolve(strict=True)
    verification = json.loads(args.verification.read_text(encoding='utf-8'))
    apks = json.loads(args.apk_manifest.read_text(encoding='utf-8'))
    expected_abis = {'arm64-v8a', 'armeabi-v7a'}
    if len(apks['artifacts']) != 2 or {item['abi'] for item in apks['artifacts']} != expected_abis:
        raise ValueError('A batch requires exactly the two ABI-specific APKs')
    if verification['image'] != image.name or verification['sha256'] != digest(image):
        raise ValueError('Recovery does not match its verification report')
    if not verification['stockKernelPreserved'] or not verification['systemInitStaticArm64']:
        raise ValueError('Recovery static verification is incomplete')
    # Validate every source before exporting anything into the batch.
    sources = []
    for item in apks['artifacts']:
        name = item['file']
        if Path(name).name != name:
            raise ValueError('APK manifest must contain filenames only')
        source = args.apk_manifest.parent / name
        if not source.is_file() or digest(source) != item['sha256']:
            raise ValueError('APK does not match its verified export: ' + name)
        sources.append((source, item))
    artifacts = [{'file': image.name, 'kind': 'recovery', 'size': image.stat().st_size, 'sha256': digest(image)}]
    for source, item in sources:
        target = image.parent / source.name
        if source.resolve() != target.resolve():
            shutil.copy2(source, target)
        if digest(target) != item['sha256']:
            raise ValueError('Copied APK failed verification: ' + target.name)
        artifacts.append(dict(item, kind='preview-apk'))
    report = {
        'previewVersion': apks['version'], 'applicationId': apks['applicationId'],
        'releasePolicy': 'Publish the IMG, both ABI-specific APKs and SHA256SUMS together; never publish a partial batch.',
        'published': False, 'recoveryBootTested': verification['recoveryBootTested'],
        'artifacts': artifacts,
    }
    (image.parent / 'SHA256SUMS').write_text(''.join(f'{item["sha256"]}  {item["file"]}\n' for item in artifacts), encoding='utf-8')
    (image.parent / 'bundle.json').write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print('Verified batch: one IMG, two APKs and a shared SHA256SUMS')
    for item in artifacts:
        print(item['file'])


if __name__ == '__main__':
    main()
