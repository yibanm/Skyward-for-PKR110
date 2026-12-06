"""Verify a built recovery without flashing it or starting a device."""
import argparse
import hashlib
import json
import struct
import subprocess
from pathlib import Path


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def header(data):
    require(data[:8] == b'ANDROID!', 'Android boot magic missing')
    kernel_size, ramdisk_size = struct.unpack_from('<II', data, 8)
    version = struct.unpack_from('<I', data, 40)[0]
    require(version in (3, 4), 'Expected Android boot header v3/v4')
    ramdisk_at = 4096 + (kernel_size + 4095) // 4096 * 4096
    require(ramdisk_at + ramdisk_size <= len(data), 'Ramdisk exceeds image')
    return version, data[4096:4096 + kernel_size], ramdisk_size


def verify_avb(data):
    footer = data[-64:]
    require(footer[:4] == b'AVBf', 'AVB footer missing')
    require(struct.unpack_from('>II', footer, 4) == (1, 0), 'Unexpected AVB footer version')
    image_size, offset, size = struct.unpack_from('>QQQ', footer, 12)
    require(image_size <= offset and offset + size <= len(data) - 64, 'Invalid AVB offsets')
    vbmeta = data[offset:offset + size]
    require(vbmeta[:4] == b'AVB0', 'vbmeta header missing')
    auth_size, aux_size, algorithm = struct.unpack_from('>QQI', vbmeta, 12)
    require(algorithm == 0 and auth_size == 0, 'Expected unsigned AVB metadata for unlocked bootloader')
    require(256 + auth_size + aux_size == size, 'vbmeta length mismatch')
    descriptor_offset, descriptor_size = struct.unpack_from('>QQ', vbmeta, 96)
    descriptors = vbmeta[256 + auth_size + descriptor_offset:256 + auth_size + descriptor_offset + descriptor_size]
    tag, length, hashed_size = struct.unpack_from('>QQQ', descriptors)
    require(tag == 2 and length + 16 == len(descriptors), 'Expected one AVB hash descriptor')
    require(hashed_size == image_size, 'AVB hashed image size mismatch')
    require(descriptors[24:56].rstrip(b'\0') == b'sha256', 'Expected SHA256 AVB hash')
    name_size, salt_size, digest_size = struct.unpack_from('>III', descriptors, 56)
    pos = 132
    name = descriptors[pos:pos + name_size].decode('ascii')
    salt = descriptors[pos + name_size:pos + name_size + salt_size]
    digest = descriptors[pos + name_size + salt_size:pos + name_size + salt_size + digest_size]
    require(name == 'recovery' and digest_size == 32, 'Incorrect AVB partition or digest length')
    require(hashlib.sha256(salt + data[:image_size]).digest() == digest, 'AVB digest mismatch')
    return {'partition': name, 'imageSize': image_size, 'vbmetaOffset': offset, 'digest': digest.hex(), 'signed': False}


def verify_static_arm64(data):
    require(data[:6] == b'\x7fELF\x02\x01', 'system-init must be little-endian ELF64')
    require(struct.unpack_from('<H', data, 18)[0] == 183, 'system-init must be ARM64')
    phoff = struct.unpack_from('<Q', data, 32)[0]
    entsize, count = struct.unpack_from('<HH', data, 54)
    for index in range(count):
        at = phoff + index * entsize
        kind = struct.unpack_from('<I', data, at)[0]
        require(kind != 3, 'system-init unexpectedly needs a dynamic interpreter')
        if kind == 2:
            offset = struct.unpack_from('<Q', data, at + 8)[0]
            size = struct.unpack_from('<Q', data, at + 32)[0]
            for item in range(offset, offset + size, 16):
                tag = struct.unpack_from('<q', data, item)[0]
                if tag == 0:
                    break
                require(tag != 1, 'system-init unexpectedly has a DT_NEEDED library')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('image', 'stock', 'binary', 'system-init', 'config', 'packer', 'report'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    image, stock = args.image.read_bytes(), args.stock.read_bytes()
    expected_stock = (root / 'stock/hummer/recovery.img.sha256').read_text(encoding='utf-8').split()[0]
    require(sha(stock) == expected_stock, 'Stock recovery does not match the pinned PKR110 base')
    require(len(image) == len(stock), 'Image does not fill the stock partition')
    version, kernel, ramdisk_size = header(image)
    stock_version, stock_kernel, _ = header(stock)
    require(version == stock_version and kernel == stock_kernel, 'Stock header version or kernel changed')
    require(image[44:1580] == stock[44:1580], 'Stock kernel command line changed')
    avb = verify_avb(image)
    expected = {
        'system/bin/recovery': args.binary,
        'skyward/system-init': args.system_init,
        'skyward/device.toml': args.config,
        'skyward/MiSansVF.ttf': root / 'resources/fonts/MiSansVF.ttf',
        'skyward/KirkMono-Regular.ttf': root / 'resources/fonts/KirkMono-Regular.ttf',
        'skyward/KirkMono-OFL.txt': root / 'resources/fonts/KirkMono-OFL.txt',
    }
    included = {}
    for name, source in expected.items():
        actual = subprocess.run([str(args.packer), 'cat', str(args.image), name], capture_output=True, check=True).stdout
        require(actual == source.read_bytes(), 'Embedded file mismatch: ' + name)
        included[name] = {'size': len(actual), 'sha256': sha(actual)}
        print('PASS: embedded ' + name)
    verify_static_arm64(args.system_init.read_bytes())
    report = {
        'image': args.image.name, 'size': len(image), 'sha256': sha(image),
        'stockSha256': sha(stock), 'headerVersion': version,
        'kernelSha256': sha(kernel), 'stockKernelPreserved': True,
        'ramdiskSize': ramdisk_size, 'avb': avb, 'embeddedFiles': included,
        'systemInitStaticArm64': True, 'flashed': False, 'recoveryBootTested': False,
    }
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print('PASS: stock kernel, partition size, AVB digest and static ARM64 system-init')
    print('Static verification only; the image has not been flashed or boot-tested.')


if __name__ == '__main__':
    main()
