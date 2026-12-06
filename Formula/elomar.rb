# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.29.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.29.0/elomar-1.29.0-aarch64-apple-darwin.tar.gz"
      sha256 "b9affcd93d88a50c2fbd79577c2153da1a66c5cbf2a9d9d7140ab1e534dcd530"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.29.0/elomar-1.29.0-x86_64-apple-darwin.tar.gz"
      sha256 "abb4f9319b0389c6a723a8c0ee47d44f03fe919c567397afa7b680fdabb1aec4"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.29.0/elomar-1.29.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "eab4b3782f74147c8c2773a9e82bb5118b53374fef627b6d57f8638a0910a3ba"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.29.0/elomar-1.29.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "15e986679f2372a5b1f7dad6770d2fcf224b2331932c28b5000956402ffbe9e1"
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
