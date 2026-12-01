# zsteg

**What it does:** Finds data hidden in the pixels of PNG and BMP files (LSB steganography and similar).

**Use it when:** a PNG or BMP looks normal but the challenge is a stego one, and `exiftool` and `binwalk` found nothing.

**Skip it when:** the file is a JPEG (use `steghide`).

**Commands:**
- `zsteg FILE`
- `zsteg -a FILE` (try every method)
- `zsteg -E 'b1,rgb,lsb,xy' FILE > out.bin` (extract one channel combination)

**Reading the output:** Lines showing readable text or a file type (`PNG image data`, `ASCII text`, `zlib`) are hits; the label on the left names the bit plane and channel to extract with `-E`. Plain noise lines are normal.

**Pitfalls:** `-a` is slow on big images and prints many false positives. It is a Ruby gem, so it may not be installed: it is not in apt.

**Next:** A hit: extract it with `-E`, then `file`. No hit: check colour channels visually, or try `steghide` if you can convert, or `binwalk`.
