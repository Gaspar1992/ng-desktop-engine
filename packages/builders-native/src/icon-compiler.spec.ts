import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { buildMultiResolutionIcons } from './icon-compiler.mjs';

function buildTestIcoBuffer(): Buffer {
  // 6-byte ICONDIR + two 16-byte ICONDIRENTRY records:
  // entry 0: 4x4 32-bit DIB RGBA
  // entry 1: 4x4 8-bit DIB (must be skipped)
  const dirSize = 6 + 2 * 16;
  const dibHeaderSize = 40;
  const pixelBytes = 4 * 4 * 4;
  const totalSize = dirSize + dibHeaderSize + pixelBytes;
  const buf = Buffer.alloc(totalSize);

  // ICONDIR: reserved=0, type=1, count=2
  buf.writeUInt16LE(0, 0);
  buf.writeUInt16LE(1, 2);
  buf.writeUInt16LE(2, 4);

  // Entry 0: 4x4, 32bpp
  buf[6] = 4;
  buf[7] = 4;
  buf.writeUInt16LE(1, 10);
  buf.writeUInt16LE(32, 12);
  buf.writeUInt32LE(dibHeaderSize + pixelBytes, 14);
  buf.writeUInt32LE(dirSize, 18);

  // Entry 1: 4x4, 8bpp (skipped)
  const e1 = 22;
  buf[e1] = 4;
  buf[e1 + 1] = 4;
  buf.writeUInt16LE(1, e1 + 4);
  buf.writeUInt16LE(8, e1 + 6);
  buf.writeUInt32LE(0, e1 + 8);
  buf.writeUInt32LE(dirSize, e1 + 12);

  // BITMAPINFOHEADER at dirSize
  buf.writeUInt32LE(dibHeaderSize, dirSize);
  buf.writeInt32LE(4, dirSize + 4);
  buf.writeInt32LE(8, dirSize + 8); // double height in ICO DIB
  buf.writeUInt16LE(1, dirSize + 12);
  buf.writeUInt16LE(32, dirSize + 14);

  // Fill BGRA pixels
  const pxStart = dirSize + dibHeaderSize;
  for (let i = 0; i < 16; i += 1) {
    const off = pxStart + i * 4;
    buf[off] = 255; // B
    buf[off + 1] = 128; // G
    buf[off + 2] = 64; // R
    buf[off + 3] = 255; // A
  }
  return buf;
}

describe('icon-compiler', () => {
  it('decodes 32-bit DIB frames from .ico and emits multi-DPI hicolor PNGs', () => {
    const tempDir = mkdtempSync(join(tmpdir(), 'ng-icon-compiler-'));
    try {
      const icoPath = join(tempDir, 'favicon.ico');
      const outDir = join(tempDir, 'out');
      writeFileSync(icoPath, buildTestIcoBuffer());

      buildMultiResolutionIcons(icoPath, 'com.example.testapp', outDir, 'Test App');

      const sizes = [16, 24, 32, 48, 64, 128, 256];
      const pngMagic = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
      for (const size of sizes) {
        const pngPath = join(
          outDir,
          'icons/hicolor',
          `${size}x${size}`,
          'apps',
          'com.example.testapp.png',
        );
        expect(existsSync(pngPath)).toBe(true);
        const bytes = readFileSync(pngPath);
        expect(bytes.subarray(0, 8)).toEqual(pngMagic);
        expect(bytes.readUInt32BE(16)).toBe(size);
        expect(bytes.readUInt32BE(20)).toBe(size);
      }
    } finally {
      rmSync(tempDir, { recursive: true, force: true });
    }
  });

  it('returns early when .ico contains no 32-bit frames', () => {
    const tempDir = mkdtempSync(join(tmpdir(), 'ng-icon-empty-'));
    try {
      const icoPath = join(tempDir, 'empty.ico');
      const outDir = join(tempDir, 'out');
      const emptyIco = Buffer.alloc(6);
      emptyIco.writeUInt16LE(1, 2);
      emptyIco.writeUInt16LE(0, 4);
      writeFileSync(icoPath, emptyIco);

      buildMultiResolutionIcons(icoPath, 'com.example.empty', outDir);
      expect(existsSync(outDir)).toBe(false);
    } finally {
      rmSync(tempDir, { recursive: true, force: true });
    }
  });
});
