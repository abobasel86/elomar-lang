# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "1.27.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.27.0/elomar-1.27.0-aarch64-apple-darwin.tar.gz"
      sha256 "9859f2189e09fa7192b982c348d11adcd47a55fac5c9e074c8d93e3461a561b4"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.27.0/elomar-1.27.0-x86_64-apple-darwin.tar.gz"
      sha256 "7359c4328b6b966879c9ead6e720817a0a63dc49376906eaceb9673ee4bd72c3"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.27.0/elomar-1.27.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "53bde1b9fb523600b3372eb572763e968421431095246f216dfcfda62341cccd"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v1.27.0/elomar-1.27.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "9c6cdea9f8db23e57c9288232dc350a68dc83d802663405b9ace98d0b748575a"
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
