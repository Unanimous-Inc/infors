class Infors < Formula
  desc "Fast, minimal, customizable system info tool in Rust"
  homepage "https://github.com/Unanimous-Inc/infors"
  url "https://github.com/Unanimous-Inc/infors/archive/refs/tags/v2.1.0.tar.gz"
  sha256 "556c9886a23b4c6fc2a26dd28a6c14906dfe50448bf8871d87ada6efce7b539e"
  license "MIT"
  head "https://github.com/Unanimous-Inc/infors.git", branch: "main"

  depends_on "rust" => :build

  on_linux do
    depends_on "libx11"
    depends_on "libxrandr"
  end

  def install
    system "cargo", "install", *std_cargo_args
    man1.install "infors.1"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/infors --version")
    assert_match "infors", shell_output("#{bin}/infors --help")
  end
end
