# Security policy

## Reporting a vulnerability
Please **do not** open a public issue for security problems. Use GitHub's
"Report a vulnerability" (Security tab → Advisories) on this repository, or contact the
maintainer privately. Include the version, steps to reproduce and, for archive problems, a
sample file.

## What FastExplorer protects against
- **Archive extraction** (`.zip`, `.tar`, `.tar.gz`, `.tgz`, `.7z`): entries with `..`, absolute
  paths, or that write through a symlink are refused; a zip entry that expands past its declared
  size aborts extraction (zip-bomb guard). Covered by automated tests with hostile archives.
- **Cloud-only files** (OneDrive placeholders) are never opened for thumbnails, preview or
  content search, so merely browsing does not download them.
- **Renaming** rejects path separators and, on Windows, reserved device names (`CON`, `NUL`, ...)
  and names ending in a dot or space.
- **Configuration** is written atomically; a corrupt file is kept as `config.json.bad`.
- **Registry integration** writes only under `HKEY_CURRENT_USER\Software\Classes` and needs no
  administrator rights; "Remove integration" deletes everything it added.
- Dependencies are scanned with `cargo audit` in CI every week.

## Trust model / known limits
- `user.json` can run **any program** you list in it (that is its purpose). Treat it like a
  shell script: only keep commands you trust there. `{name}` / `{stem}` can start with `-`, so
  prefer `{path}` (always absolute) when passing file names to programs.
- "Run as administrator" and "Open terminal (Admin)" use the normal Windows UAC prompt.
- Archive passwords are kept in memory only while the operation runs and are never written to
  the configuration. Classic zip AES keeps file names visible; use 7z to hide names too.
- Malformed images / PDFs are decoded on worker threads with size limits (80 MB / 60 MB) and
  panics are contained, but a pathological file can still make a worker slow.
- **Folder compare / sync** skips symlinks and junctions and refuses to read or write through a
  link in either tree. **Unzip** checks free disk space before starting. **PDF thumbnails** time out
  after a few seconds so one hostile file cannot stall the others. `re:` search uses a linear-time
  regex engine with a size limit.
- **NTFS index** (`FSCTL_ENUM_USN_DATA`) needs administrator rights, is read-only, is kept in memory
  only and every hit is re-checked on disk. **Media info** readers (MP4/MKV/FLAC) are bounds-checked
  and mutation-tested. OneDrive keep/free actions call `System32\attrib.exe` by full path.
- Windows-only code is type-checked and built in CI, but has had limited testing on real systems.
