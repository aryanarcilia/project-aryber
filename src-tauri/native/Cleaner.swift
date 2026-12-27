import AppKit

// Only called on a user-initiated scan. Ignore network mounts and read-only images.
@_cdecl("aryber_scan_volumes")
public func scanVolumes() -> UnsafeMutablePointer<CChar>? {
    autoreleasepool {
        let keys: Set<URLResourceKey> = [.volumeIsLocalKey, .volumeIsReadOnlyKey, .volumeNameKey]
        guard let urls = FileManager.default.mountedVolumeURLs(
            includingResourceValuesForKeys: Array(keys), options: .skipHiddenVolumes
        ) else { return nil }
        let paths = urls.filter { url in
            guard url.deletingLastPathComponent().path == "/Volumes",
                  let values = try? url.resourceValues(forKeys: keys) else { return false }
            return values.volumeIsLocal == true && values.volumeIsReadOnly == false
        }.map(\.path)
        guard let data = try? JSONEncoder().encode(paths) else { return nil }
        return strdup(String(decoding: data, as: UTF8.self))
    }
}

@_cdecl("aryber_trash")
public func moveToTrash(_ path: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    autoreleasepool {
        do {
            let url = URL(fileURLWithFileSystemRepresentation: path, isDirectory: false, relativeTo: nil)
            try FileManager.default.trashItem(at: url, resultingItemURL: nil)
            return nil
        } catch { return strdup(error.localizedDescription) }
    }
}

@_cdecl("aryber_disk_settings")
public func openDiskSettings() -> Bool {
    guard let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles") else { return false }
    return NSWorkspace.shared.open(url)
}
