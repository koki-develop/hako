# Signing the app

- `Hako.provisionprofile` allows Hako its place in the keychain. It is in the repository as it is no secret: it is in every Hako. It names the certificate, so a new certificate needs a new profile: at developer.apple.com, under Profiles, edit "Hako Developer ID", choose the new certificate, generate and download it, and open a pull request that replaces the file. `sign` stops when the two do not match, as macOS would not start the app: replace the secrets only then, and merge it first.
