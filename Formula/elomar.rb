# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.23.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.23.0/elomar-1.23.0-aarch64-apple-darwin.tar.gz"
      sha256 "0458dea1dca9fe4d6961df157542880316b1994abb4cdf010529a0852d087e53"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.23.0/elomar-1.23.0-x86_64-apple-darwin.tar.gz"
      sha256 "001a31c0c4b30a581d2ecf6038db156d46d28674364cab5ccd4168f7602ddf58"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.23.0/elomar-1.23.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "a32d37217f3c32879947a7426c7d4211b679d15a2a6a23c4675a536bef52c805"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.23.0/elomar-1.23.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "d265eec6933944890ebcb27cf74440546e0359c4552d84eb400460f5f92e524e"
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
