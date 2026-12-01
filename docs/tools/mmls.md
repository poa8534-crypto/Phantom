# mmls

**What it does:** Lists the partitions in a disk image (from The Sleuth Kit).

**Use it when:** you have a raw disk image and need to find where each partition starts before reading its files.

**Skip it when:** the image is already a single filesystem (use `fls` directly) or a plain archive.

**Commands:**
- `mmls IMAGE`
- `fls -o OFFSET IMAGE` (list files in the partition starting at sector OFFSET)
- `icat -o OFFSET IMAGE INODE > out` (extract a file by inode)

**Reading the output:** Each row gives a start sector, an end and a length. Use the start of the data partition as `-o OFFSET`. Rows marked `Unallocated` can hold deleted data. Large gaps between partitions are worth a look.

**Pitfalls:** Offsets are in sectors, not bytes. Forgetting `-o` makes later tools fail to find a filesystem. If `mmls` says it cannot determine the partition table, the image may be just one filesystem.

**Next:** `fls -r -o OFFSET IMAGE` for all files, `icat` to extract, then `file` and `strings` on what comes out. Deleted files: `fls -d`.
