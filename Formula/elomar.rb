# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.33.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.33.0/elomar-1.33.0-aarch64-apple-darwin.tar.gz"
      sha256 "94c01c79aa36e85178d4bd95c862dcd0bd01e2ba79d65bc9d27eaa6027cf7412"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.33.0/elomar-1.33.0-x86_64-apple-darwin.tar.gz"
      sha256 "897c3e17dbff27e875b3628b5a1f4b466bd00b0f8163ff01fc700946d131623d"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.33.0/elomar-1.33.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "1dc3e7d457383260ba9bfce9109b2026870df2b580d5bbdba396229bf71e486a"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.33.0/elomar-1.33.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "c797634d6e4475ce75af33ea5d050af08fc86df1ed2b04edba09fcc2cc684dd6"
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
