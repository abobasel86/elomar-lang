# Homebrew formula, written by packaging/update.py for each release.
#   brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang
#   brew install elomar
class Elomar < Formula
  desc "Typed programming language with AI built in, in English and Arabic"
  homepage "https://abobasel86.github.io/elomar-lang/"
  version "2.1.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.1.0/elomar-2.1.0-aarch64-apple-darwin.tar.gz"
      sha256 "0447115f17cfc9381485a5c0e2a00158b5da73224f9783d60514dd8edc8327ec"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.1.0/elomar-2.1.0-x86_64-apple-darwin.tar.gz"
      sha256 "028ab56b6a33cd1eb69061dbc1f2bfa9a52c48ff0be07654f6fe6a57e5227a3a"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.1.0/elomar-2.1.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "b8ddfe4738182c19dc0995b0dd408b4c1efc324ea1493564631884e9906dfa93"
    end
    on_intel do
      url "https://github.com/abobasel86/elomar-lang/releases/download/v2.1.0/elomar-2.1.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "73e155023b773c466e5782a3a217f1e4590cfbe38ba8c3a98ff54dcbf0a925f1"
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
