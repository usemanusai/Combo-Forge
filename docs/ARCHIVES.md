# Archive support

Sniffed by magic bytes first, extension fallback second:
- zip (PK..)
- gzip (1f 8b)
- bzip2 (BZh)
- xz (fd 37 7a 58 5a 00)
- zstd (28 b5 2f fd)
- 7z (37 7a bc af 27 1c)
- rar (Rar! 1a 07)
- tar (ustar at offset 257)
- text heuristic (cf-parse looks_textual)
- otherwise Other (binary skipped)

## Nested archives
Extracted files are sniffed again (dump.tar.gz -> tar -> files, zip-in-zip, rar-in-zip ...)
up to archive.max_depth.

## Limits (all enforced before/while extracting)
- max_depth
- max_entries
- max_expanded_bytes
- max_single_file_bytes

## Safety
- Zip: ZipArchive::extract (enclosed paths => no zip-slip); entry sizes pre-summed
  and compared against max_expanded_bytes before extracting.
- Tar: entry.unpack_in(dir) (no path traversal); only regular files are unpacked;
  size checked against max_single_file_bytes.
- 7z: sevenz-rust decompress_file.
- Rar: unrar x -o+ -p- -- with timeout; fallback 7zz/7z/7za.
- External tools run with stdin/stdout/stderr detached and a hard timeout.
- Binary files are skipped (binary_skipped) and never parsed as text.

## CLI
    combo-forge archive dump.rar --out expanded/
