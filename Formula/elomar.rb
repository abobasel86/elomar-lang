# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.26.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.26.0/elomar-1.26.0-aarch64-apple-darwin.tar.gz"
      sha256 "40687cfdaca9b4a384170e3ff468d6c94400d7e7400d37e06365eebf7249006a"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.26.0/elomar-1.26.0-x86_64-apple-darwin.tar.gz"
      sha256 "aecad735ad9f7070e07dcf0f7e45de9c5892cda4b0a69944e6248b5f5fb33e2f"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.26.0/elomar-1.26.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "a75fd3a65ce91018893c409a203e1a19f40b91b32ef3b5fed302da7c7d8c861d"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.26.0/elomar-1.26.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "503db50ace578126ef65935be7da8480cb76bcb0d196d694600a457042352050"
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
