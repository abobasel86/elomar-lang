# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.25.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.25.0/elomar-1.25.0-aarch64-apple-darwin.tar.gz"
      sha256 "5f01473023828b9eb4b426869e54c22559112213851eb55cb85304c705f8e1f9"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.25.0/elomar-1.25.0-x86_64-apple-darwin.tar.gz"
      sha256 "2c2327ae64a0a7d2b29c0e1e3601cf5844673d113109e827ecc73936fdfda163"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.25.0/elomar-1.25.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "c87eca41d01a94464377ee24c36a05043d5a846cee692b7d8fdcda64a05e95ea"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.25.0/elomar-1.25.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "ec9ecd5166ac06174598d6ff710b9a9b1bfa82ec5a0306b5a663f43970dc53cf"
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
