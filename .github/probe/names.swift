// Temporary probe for DEV-345 planning. Prints how macOS names apps.
import Foundation

let fm = FileManager.default
var args = Array(CommandLine.arguments.dropFirst())
if let i = args.firstIndex(of: "-AppleLanguages") { args.removeSubrange(i...min(i + 1, args.count - 1)) }
for path in args {
    let url = URL(fileURLWithPath: path)
    let display = fm.displayName(atPath: path)
    let localized = (try? url.resourceValues(forKeys: [.localizedNameKey]))?.localizedName ?? "nil"
    let bundle = Bundle(url: url)
    let info = bundle?.infoDictionary ?? [:]
    let name = info["CFBundleName"] as? String ?? "nil"
    let dname = info["CFBundleDisplayName"] as? String ?? "nil"
    let lhas = info["LSHasLocalizedDisplayName"].map { "\($0)" } ?? "nil"
    let nfc = display == display.precomposedStringWithCanonicalMapping
    let file = url.deletingPathExtension().lastPathComponent
    let fileNfc = file == file.precomposedStringWithCanonicalMapping
    print("\(path)\n  display=\(display) nfc=\(nfc) | localizedName=\(localized) | file=\(file) fileNfc=\(fileNfc) | CFBundleName=\(name) | CFBundleDisplayName=\(dname) | LSHasLocalizedDisplayName=\(lhas)")
}
print("preferredLanguages=\(Locale.preferredLanguages) mainBundleLocalizations=\(Bundle.main.preferredLocalizations)")
