# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.24.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.24.0/elomar-1.24.0-aarch64-apple-darwin.tar.gz"
      sha256 "8004db14a9c0b0ec7cc963e4a052c654d95da7bc5020c5c7da0887889d60288b"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.24.0/elomar-1.24.0-x86_64-apple-darwin.tar.gz"
      sha256 "8e812acfcbd4fe1bef2d8d2bc4c5e5a384cf4e6f574e8de34c7afef86f92b55c"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.24.0/elomar-1.24.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "3e8a058fa60744295015aa1ce8b17e2af2fc5d20cd621549542d357cb17b4d8f"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.24.0/elomar-1.24.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "9bed6f905e2e1f7e978e3cafa5ac14c547773b65440b35b6156f3e9ee24c3a4f"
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
