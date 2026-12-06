# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.28.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.28.0/elomar-1.28.0-aarch64-apple-darwin.tar.gz"
      sha256 "da37697f58fd00c37d201acdc02a8ce1d58ae94d3cc5b2ae4933d5876fc8605f"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.28.0/elomar-1.28.0-x86_64-apple-darwin.tar.gz"
      sha256 "b272e703cfbc5dd9335138be83fa4ca067ef001f4450f24b2b7284b13bdfb247"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.28.0/elomar-1.28.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "4d4ce98ca3aa5f386d7fa9f470437e3076be4e0728b194eae4f304b13ebb745c"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.28.0/elomar-1.28.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "6366926a0189354c0a43025aacd733a219ba4c42ee6c05f54270a6982048033f"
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
