# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "2.3.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.3.0/elomar-2.3.0-aarch64-apple-darwin.tar.gz"
      sha256 "3cf09e121ab6179ba3edc47b2c1b69ec3202782b684cb868ae17672f206202ce"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.3.0/elomar-2.3.0-x86_64-apple-darwin.tar.gz"
      sha256 "6e5f89e342c5278662076df66255a15cf15f8210806cb2cbe36066bcf99b1a41"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.3.0/elomar-2.3.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "f28462db64200cbcd324f905180de483c513b6d66a2f1bd99df1c03ce989bf47"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.3.0/elomar-2.3.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "10d1c133fd8b9ee18acc6198b732c34a7eb44bd85b1935a0882e4b2be6cbfd4e"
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
