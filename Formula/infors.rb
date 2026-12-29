class Infors < Formula
  desc "Fast, minimal, customizable system info tool in Rust"
  homepage "https://github.com/Unanimous-Inc/infors"
  url "https://github.com/Unanimous-Inc/infors/archive/refs/tags/v3.0.0.tar.gz"
  sha256 "576c96da57e3573ede0361f9fcc47cdf2e0144123e7f6b73e855412543953e2f"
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
