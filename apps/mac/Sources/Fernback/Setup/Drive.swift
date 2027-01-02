import Foundation

/// A place to keep the backup.
struct Drive: Identifiable, Equatable {
    var url: URL
    var name: String
    var free: Int64
    var total: Int64

    var id: URL { url }

    /// Drives that aren't built into this Mac.
    static func external() -> [Drive] {
        let keys: Set<URLResourceKey> = [
            .volumeNameKey, .volumeIsInternalKey, .volumeIsReadOnlyKey, .volumeIsLocalKey, .volumeIsBrowsableKey,
            .volumeAvailableCapacityKey, .volumeTotalCapacityKey,
        ]
        let volumes = FileManager.default.mountedVolumeURLs(
            includingResourceValuesForKeys: Array(keys), options: .skipHiddenVolumes
        ) ?? []
        return volumes.compactMap { url in
            guard let values = try? url.resourceValues(forKeys: keys),
                  values.volumeIsInternal != true, values.volumeIsReadOnly != true,
                  values.volumeIsLocal == true, values.volumeIsBrowsable == true, url.path != "/",
                  let free = values.volumeAvailableCapacity, let total = values.volumeTotalCapacity
            else { return nil }
            return Drive(url: url, name: values.volumeName ?? url.lastPathComponent, free: Int64(free), total: Int64(total))
        }
    }

    static let samples = [
        Drive(url: URL(filePath: "/Volumes/Backup"), name: "Backup", free: 1_212_000_000_000, total: 2_000_000_000_000),
        Drive(url: URL(filePath: "/Volumes/Travel SSD"), name: "Travel SSD", free: 96_000_000_000, total: 500_000_000_000),
    ]
}
