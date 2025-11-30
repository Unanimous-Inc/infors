Name:           infors
Version:        1.0.4
Release:        1%{?dist}
Summary:        a modern, minimal, and the fastest system info tool, written in Rust.

License:        MIT
URL:            https://github.com/ArtificialXDev/infors
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz
BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  rust-packaging
BuildRequires:  libX11-devel
BuildRequires:  libXrandr-devel


%description
infors is a fast and modern Neofetch alternative written in Rust,
displaying minimal yet useful system information, fully customizable.

%prep
%autosetup -n infors-%{version}

%build
# Release build
cargo build --release

%install
# Install binary
install -Dm0755 target/release/infors %{buildroot}%{_bindir}/infors

# Install man page
install -Dm0644 infors.1 %{buildroot}%{_mandir}/man1/infors.1


%files
%license LICENSE
%doc README.md
%{_bindir}/infors
%{_mandir}/man1/infors.1.gz

%changelog
* Sat Oct 25 2025 ArtificialXDev <shahzain@ArtificialX.Dev> - 1.0.4-1
- Initial COPR release
