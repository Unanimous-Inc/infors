# Maintainer: ArtificialXDev <shahzain@artificialx.dev>

_pkgauthor=Unanimous-Inc
_pkgname=infors

pkgname=${_pkgname}
pkgver=3.0.0
pkgrel=1
pkgdesc="Fast, minimal, customizable system info tool in Rust (Neofetch alternative)"
arch=('x86_64' 'aarch64')
url="https://github.com/${_pkgauthor}/${_pkgname}"
license=('MIT')
provides=("${_pkgname}")
conflicts=("${_pkgname}")
depends=('libx11' 'libxrandr' 'glibc' 'gcc-libs')
makedepends=('rust' 'cargo')
optdepends=(
  'pciutils: GPU detection'
  'xorg-xrandr: display resolution and refresh rate'
  'xorg-xprop: window manager detection'
  'gsettings-desktop-schemas: desktop theme, icons, font and wallpaper detection'
  'xfconf: Xfce theme, icons, font and wallpaper detection'
  'libpulse: audio server detection'
  'iw: Wi-Fi SSID detection'
  'networkmanager: Wi-Fi and VPN detection'
  'curl: public IP lookup (--public-ip)'
)
source=("$pkgname-$pkgver.tar.gz::$url/archive/refs/tags/v$pkgver.tar.gz")
sha256sums=('576c96da57e3573ede0361f9fcc47cdf2e0144123e7f6b73e855412543953e2f')

build() {
  cd "$srcdir/$pkgname-$pkgver"
  cargo build --release --locked
}

package() {
  cd "$srcdir/$pkgname-$pkgver"
  install -Dm755 "target/release/infors" "$pkgdir/usr/bin/infors"
  install -Dm644 "LICENSE" "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 "infors.1" "$pkgdir/usr/share/man/man1/infors.1"
  install -Dm644 "README.md" "$pkgdir/usr/share/doc/$pkgname/README.md"
}
