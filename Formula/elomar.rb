# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.31.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.31.0/elomar-1.31.0-aarch64-apple-darwin.tar.gz"
      sha256 "85a4a9c7bf2feaa657caa8b9b49efb0cd130d754df76748ab7cc225c1cc47e61"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.31.0/elomar-1.31.0-x86_64-apple-darwin.tar.gz"
      sha256 "05c2fa4e41b9726c61fe757e8907631579876c67c6992a6021aeab0fb14afa87"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.31.0/elomar-1.31.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "de2c47949a9701fab566ed6b3347bee92ceb6e4485f134df59d341e5ce843e3a"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.31.0/elomar-1.31.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "106ec1a439ecdf5a7994a6ff6327de1dde1b9586aea61185d586b0ace77a1882"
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
