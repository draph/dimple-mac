cask "dimple" do
  version "1.0.3"
  sha256 "ed1ecac1f6694caecf19ea930708be9e6f9eb0a28b4db8fd07ffa59ced88a7a6"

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
