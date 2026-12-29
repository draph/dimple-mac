cask "dimple" do
  version "1.1.0"
  sha256 "f6b2479d17bc447fc495872fe0a805f9a681afef328d85f478954386a6dc7d67"

  url "https://github.com/draph/dimple-mac/releases/download/v#{version}/Dimple_#{version}_universal.dmg"
  name "Dimple"
  desc "Menu bar app for customizing folder icons"
  homepage "https://github.com/draph/dimple-mac"

  depends_on macos: :ventura

  app "Dimple.app"

  preflight_steps do
    run "/bin/sh", args: ["-c", <<~SH]
      version=$(/usr/bin/sw_vers -productVersion) || exit 1
      case "$version" in
        13.[012]|13.[012].*)
          echo "Dimple requires macOS 13.3 or later." >&2
          exit 1
          ;;
      esac
    SH
  end

  zap trash: "~/Library/Application Support/com.draph.dimple"
end
