# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.36.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.36.0/elomar-1.36.0-aarch64-apple-darwin.tar.gz"
      sha256 "144e8e2ee1b45b99095dfa6a4b1a72ce72c53d7985a600690713062a5ed6cbef"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.36.0/elomar-1.36.0-x86_64-apple-darwin.tar.gz"
      sha256 "f8cbcb8d7d81515e7c0bf18133fb71882f51d78f009481bd285d863000b0e854"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.36.0/elomar-1.36.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "ed2090242c591ca8d4128c5415df9888326342c1abe9b0c47633c8fd5efabaf3"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.36.0/elomar-1.36.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "6bab76610a0412de07e07adaa8c7ab0246bbd7f446ae5a83a137bea35a118f1a"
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
