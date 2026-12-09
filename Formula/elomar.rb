# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.34.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.34.0/elomar-1.34.0-aarch64-apple-darwin.tar.gz"
      sha256 "93b3c193ada256ed46be1c26204ad214101bfe11ae26314b6febc5884c478543"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.34.0/elomar-1.34.0-x86_64-apple-darwin.tar.gz"
      sha256 "6066dba4ffd49babec55d06eb99bbd1279a7c2988932fe1bc6d502edb4516661"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.34.0/elomar-1.34.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "220005db5bb448bfe1bf8437f034c331cb91e4c3ba36badfa7d06a12251a80cf"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.34.0/elomar-1.34.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "31e6fba1e45e576c534d52e9295f636d1390fd285f8498e3e28e1d933eaf4b32"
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
