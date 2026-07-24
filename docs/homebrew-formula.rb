class Smartdiff < Formula
  desc "Structure-aware Git diff that separates formatting, movement, refactoring, and meaningful edits"
  homepage "https://github.com/harivilasp/intentdiff"
  url "https://github.com/harivilasp/intentdiff/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "REPLACE_WITH_RELEASE_SHA256"
  license any_of: ["MIT", "Apache-2.0"]

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/intentdiff-cli")
  end

  test do
    system "#{bin}/intentdiff", "--version"
  end
end
