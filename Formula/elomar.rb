# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.22.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.22.0/elomar-1.22.0-aarch64-apple-darwin.tar.gz"
      sha256 "39e56c15b9042ef9937f7cf8757a5f348c496563b9beb9328c0319e0a58d813a"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.22.0/elomar-1.22.0-x86_64-apple-darwin.tar.gz"
      sha256 "6626ccdc958bade82c44b67fd22ea469c03f47b1ee4b6a01e29f2c6939720c70"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.22.0/elomar-1.22.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "c5d75c6625d7cf7efa3e03870052a2026e19969dd583b0c05fe6f3fea4208518"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.22.0/elomar-1.22.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "e3ff3e8b27205873520a3e0c941f358e9cfd20eb0850122679824390d335d83c"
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
