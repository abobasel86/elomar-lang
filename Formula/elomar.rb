# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.30.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.30.0/elomar-1.30.0-aarch64-apple-darwin.tar.gz"
      sha256 "f839bb253bf7fa407cd2a526cac78c84e44b8420881315283c5fe63396186f9c"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.30.0/elomar-1.30.0-x86_64-apple-darwin.tar.gz"
      sha256 "79e22b9d0556619ba14540a4e2275f13d2237ce672359ef15c059a875be21e9f"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.30.0/elomar-1.30.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "a9374c90146ca3a53e48d2a7cfe7f67f39c83be539484abc91ea1d809444b0fc"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.30.0/elomar-1.30.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "95e2f3d92e4d565d88e2154d8765868963d2a3f920ff7e9c2d06b7f1849edac8"
    end
  end

  def install
    bin.install "elomar"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/elomar --version")
    (testpath/"main.elo").write("fn main() {\n    print(1 + 2)\n}\n")
    assert_equal "3\n", shell_output("#{bin}/elomar run #{testpath}/main.elo")
  end
end
