# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "2.0.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.0.0/elomar-2.0.0-aarch64-apple-darwin.tar.gz"
      sha256 "fee81ec0c4f2a79a8422ea9afddbb26161e94276d85fd792cdf315246c9a5293"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.0.0/elomar-2.0.0-x86_64-apple-darwin.tar.gz"
      sha256 "538b146d9f8b24c2bca5ba83608db586451a940b8ebeb6b36cf81b1554d2fc04"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.0.0/elomar-2.0.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "aa955ed82e12adf99eb764756f8eca5f5eb9d50508f04d0da6f437faa77014b9"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.0.0/elomar-2.0.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "80a5a277250ed50f601864462be447e91bb92373c4685db38e5c1115f2210a05"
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
