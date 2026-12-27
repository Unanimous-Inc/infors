# Packaging files

These files are prepared in the repository and are **not published** yet.
Publishing them needs the maintainer's accounts (AUR, a Homebrew tap or
homebrew-core, and microsoft/winget-pkgs).

| Target | File | Status |
| --- | --- | --- |
| Arch Linux / AUR | [`PKGBUILD`](../PKGBUILD) | Ready to submit to the AUR; `sha256sums` is pinned to the `v2.1.0` tag tarball. |
| macOS / Linuxbrew | [`Formula/infors.rb`](../Formula/infors.rb) | Ready for a tap or `brew install --formula ./Formula/infors.rb`; builds from source on both Intel and Apple Silicon. |
| Windows / winget | [`packaging/winget/`](winget/) | Template only. infors does not publish Windows binaries and winget has no WSL installer type, so it cannot be submitted while Windows installs go through WSL. |
| Man page | [`infors.1`](../infors.1) | Generated from [`infors.1.md`](../infors.1.md) with Pandoc 3.4 (`pandoc -s -t man infors.1.md -o infors.1`); installed by the PKGBUILD, the Homebrew formula and the RPM spec. |

## Publishing checklist

1. Bump `pkgver` in `PKGBUILD` and the `url`/`sha256` in `Formula/infors.rb` to the
   release tag, and refresh the tarball hash:
   `curl -sL https://github.com/Unanimous-Inc/infors/archive/refs/tags/vX.Y.Z.tar.gz | sha256sum`.
2. AUR: clone `ssh://aur@aur.archlinux.org/infors.git`, copy `PKGBUILD`, run
   `makepkg --printsrcinfo > .SRCINFO`, and push.
3. Homebrew: create a tap (or open a homebrew-core PR) containing
   `Formula/infors.rb`, then `brew audit --strict --online Formula/infors.rb`.
4. winget: only after a Windows asset exists (which the project currently
   rules out in favour of WSL). Replace the placeholder URL and SHA-256 in
   `packaging/winget/Unanimous.Infors.installer.yaml`, then validate with
   `winget validate --manifest packaging/winget/` and submit to
   `microsoft/winget-pkgs`.
