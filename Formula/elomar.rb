# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.21.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.21.0/elomar-1.21.0-aarch64-apple-darwin.tar.gz"
      sha256 "1b1b13354fe52eb97fce8f8cd50f90b9fc20b13c537be7cc60c357c12689f8f6"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.21.0/elomar-1.21.0-x86_64-apple-darwin.tar.gz"
      sha256 "a21be9f2d4641b98af244003f2c8d91811dc3fdea50994627045db4852753da7"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.21.0/elomar-1.21.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "dba73c72bad5fea37ce1467ad7db5deee2893a7aea9e544d8ab71f6d61d18eb5"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.21.0/elomar-1.21.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "a343a8c73fcb28315da2b969ed21308e7a4622f6e118d92c7b6934f1ff63e63e"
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
