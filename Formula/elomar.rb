# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.32.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.32.0/elomar-1.32.0-aarch64-apple-darwin.tar.gz"
      sha256 "523d2060362bcfa6b544d980e6d6db5f6d202d3d45ea32c8bdd45b8a25dccdda"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.32.0/elomar-1.32.0-x86_64-apple-darwin.tar.gz"
      sha256 "0ea20d662edb0ee15c2871660e951b640def760639d93b3336d8a98ce57d1431"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.32.0/elomar-1.32.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "3072941220d76d6667dc8ede5cbb92c9c19083a042b85e09fafb90ebfba09a13"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.32.0/elomar-1.32.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "9289c5c4944f7ba105f859e42566fbb460edaf3160403b0e2799b9b8cc69861e"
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
