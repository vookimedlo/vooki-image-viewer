# macOS packages

The last two major macOS releases are supported. Once a new one is available, raise `CMAKE_OSX_DEPLOYMENT_TARGET`
in the main `CMakeLists.txt` and add the release name to `create-cask.sh`. The Homebrew cask takes the version
from there.

## GitHub Actions

The `MacOS Packages` workflow creates a universal (Intel and Apple Silicon) DMG, a ZIP for the Homebrew and a cask.

| Started by                                  | Result                                                          |
|---------------------------------------------|-----------------------------------------------------------------|
| a pull request changing the macOS packaging | unsigned packages                                               |
| a manual run                                | unsigned packages, signed and notarized if `sign` is checked    |
| a tag `v*`                                  | signed and notarized packages attached to the draft release     |

The signing needs an environment `macos-release` (Settings / Environments). Allow it just for the `master` branch and
`v*` tags, add yourself as a required reviewer and create these environment secrets:

| Secret                       | Content                                                                              |
|------------------------------|--------------------------------------------------------------------------------------|
| `MACOS_CERTIFICATE_P12`      | *Developer ID Application* certificate with its private key, exported from the Keychain Access and encoded by `base64 -i certificate.p12` |
| `MACOS_CERTIFICATE_PASSWORD` | password of the exported certificate                                                 |
| `NOTARY_KEY_P8`              | text of the App Store Connect API team key (`AuthKey_*.p8`)                          |
| `NOTARY_KEY_ID`              | ID of the key                                                                        |
| `NOTARY_ISSUER_ID`           | issuer ID displayed above the list of keys                                           |

The cask has to be copied to the `vookimedlo/homebrew-vookiimageviewer` repository manually once the release is published.

## Local build

Build, sign and submit an application in DMG and ZIP for a notarization.

```
./all.sh
```
