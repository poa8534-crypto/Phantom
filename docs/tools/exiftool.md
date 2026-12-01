# exiftool

**What it does:** Reads (and can write) metadata in images, documents, audio, video and many other formats.

**Use it when:** an image, PDF, Office file or media file may hide clues: author, GPS, comments, software, timestamps.

**Skip it when:** the file has no metadata of interest. For pixel-level hiding use `zsteg` or `steghide` instead.

**Commands:**
- `exiftool FILE`
- `exiftool -a -u -g1 FILE` (also show duplicate and unknown tags, grouped)
- `exiftool -b -ThumbnailImage FILE > thumb.jpg` (extract an embedded thumbnail)

**Reading the output:** Check `Comment`, `Description`, `Artist`, `Software`, GPS fields, and odd long or base64-looking values. A thumbnail that differs from the main image can matter. A `Warning:` line (e.g. trailing data after the end of the image) is a strong hint to run `binwalk`.

**Pitfalls:** Metadata can be faked or empty on purpose. Large unknown tags can hold encoded data; decode them separately.

**Next:** Trailing-data warning: `binwalk`. GPS coordinates: `osint` tools. Base64-looking field: decode it, then run `file` on the result.
