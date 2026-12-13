# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.35.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.35.0/elomar-1.35.0-aarch64-apple-darwin.tar.gz"
      sha256 "beb3d62c3566059678350d86e1dc39a1d18a85ef869e3aec047fcfb4eeff4cfd"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.35.0/elomar-1.35.0-x86_64-apple-darwin.tar.gz"
      sha256 "32da605879ff77e7bdb68cadc1151bcebbd4a430ca3d476bbf90605e59e0b825"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.35.0/elomar-1.35.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "03ccf37c677c7d913a0d9a3953fb05281f6afef8c11e89a3a9f1ed6ce1880824"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.35.0/elomar-1.35.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "f47b5b94585da657fb1f8be1e366e32561554805d68b86eddcc3f0f20ed625fb"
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
