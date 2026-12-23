# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "2.2.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.2.0/elomar-2.2.0-aarch64-apple-darwin.tar.gz"
      sha256 "9f88e55a4381f3e271039532e0d16174362862afffb881c186aa06800391bc2d"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.2.0/elomar-2.2.0-x86_64-apple-darwin.tar.gz"
      sha256 "3a1017faf6f5e7e6ad2f97ce8e42b31f651f7df483ede9b5e2bd3366fdbb6f48"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.2.0/elomar-2.2.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "cd9ea4a5aee3bbf49186efdfef4783acda265785aef9fe3a3c322e9650bccc11"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.2.0/elomar-2.2.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "c89a9e84d7523bb5f60261f45bc1413529cfdc4789cf71a0f002682a4d52efa1"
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
